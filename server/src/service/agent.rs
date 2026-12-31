//! 智能体管理：容器化智能体应用（OpenClaw / Hermes Agent）
//!
//! - 项目落在编排目录 data_dir/compose/agent-<name>，由编排服务统一管理生命周期
//! - 本模块负责：智能体元数据、模型配置生成与同步、ufw 访问白名单
//! - 允许访问地址通过 ufw 源地址规则强制（ufw 未激活时跳过并警告）

use std::path::{Path, PathBuf};

use rand::Rng;
use serde_json::json;
use sqlx::SqlitePool;

use crate::dto::{Agent, AgentCreateRequest};
use crate::error::{AppError, AppResult};
use crate::service::{compose, model_account, process, tasks::TaskStore};

/// 编排项目名（与 agents.name 对应）
pub fn project_name(agent: &str) -> String {
    format!("agent-{agent}")
}

fn agent_dir(data_dir: &Path, name: &str) -> PathBuf {
    data_dir.join("compose").join(project_name(name))
}

fn legacy_dir(data_dir: &Path, name: &str) -> PathBuf {
    data_dir.join("agents").join(name)
}

/// 旧目录懒迁移：data_dir/agents/<name> → compose/agent-<name>
async fn migrate_legacy(data_dir: &Path, name: &str) {
    let old = legacy_dir(data_dir, name);
    let new = agent_dir(data_dir, name);
    if old.is_dir() && !new.exists() {
        if let Some(parent) = new.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        if tokio::fs::rename(&old, &new).await.is_ok() {
            let _ = tokio::fs::rename(new.join("compose.yaml"), new.join("docker-compose.yml"))
                .await;
            // .env 中的挂载路径同步改写为新目录
            if let Ok(env) = tokio::fs::read_to_string(new.join(".env")).await {
                let old_s = old.to_string_lossy().to_string();
                let new_s = new.to_string_lossy().to_string();
                let updated = env.replace(&old_s, &new_s);
                if updated != env {
                    let _ = tokio::fs::write(new.join(".env"), updated).await;
                }
            }
        }
    }
}

fn slug(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                c
            } else {
                '-'
            }
        })
        .collect();
    out.trim_matches('-').to_string()
}

fn compose_yaml(template: &str) -> String {
    match template {
        "hermes" => r#"services:
  hermes-agent:
    image: ${IMAGE}
    restart: unless-stopped
    environment:
      HERMES_HOME: /opt/data
      HERMES_UID: "1000"
      HERMES_GID: "1000"
      HERMES_DASHBOARD: "1"
      HERMES_DASHBOARD_HOST: "0.0.0.0"
      HERMES_DASHBOARD_PORT: "9119"
      HERMES_DASHBOARD_BASIC_AUTH_USERNAME: ${AUTH_USER}
      HERMES_DASHBOARD_BASIC_AUTH_PASSWORD: ${AUTH_PASSWORD}
      TERM: xterm-256color
    volumes:
      - ${DATA_DIR}:/opt/data
      - /etc/localtime:/etc/localtime
    ports:
      - "${WEBUI_PORT}:9119"
"#
.to_string(),
        _ => r#"services:
  openclaw-gateway:
    image: ${IMAGE}
    environment:
      HOME: /home/node
      OPENCLAW_HOME: /home/node
      OPENCLAW_STATE_DIR: /home/node/.openclaw
      OPENCLAW_CONFIG_PATH: /home/node/.openclaw/openclaw.json
      OPENCLAW_CONFIG_DIR: /home/node/.openclaw
      OPENCLAW_WORKSPACE_DIR: /home/node/.openclaw/workspace
      OPENCLAW_GATEWAY_PORT: "18789"
      OPENCLAW_CONTAINER_PUBLISHED_GATEWAY_PORT: ${WEBUI_PORT}
      OPENCLAW_GATEWAY_TOKEN: ${GATEWAY_TOKEN}
      OPENCLAW_DISABLE_BONJOUR: "1"
      TZ: ${TZ}
    volumes:
      - ${CONFIG_DIR}:/home/node/.openclaw
      - ${WORKSPACE_DIR}:/home/node/.openclaw/workspace
    ports:
      - "${WEBUI_PORT}:18789"
    restart: unless-stopped
    extra_hosts:
      - "host.docker.internal:host-gateway"
"#
.to_string(),
    }
}

/// Hermes 配置（model + providers）。直接写入 HERMES_HOME，避免单文件 bind mount
/// 阻断容器内的配置迁移与原子替换。
async fn write_hermes_config(dir: &Path, account: Option<(&str, &str, &str, &str)>) -> AppResult<()> {
    let mut text = String::from("model:\n  provider: auto\n");
    if let Some((slug, base_url, api_key, model)) = account {
        let provider = yaml_scalar(slug);
        text.push_str(&format!("model:\n  provider: {provider}\n"));
        text.push_str(&format!("  default: {}\n", yaml_scalar(model)));
        text.push_str(&format!("  base_url: {}\n", yaml_scalar(base_url)));
        text.push_str(&format!("providers:\n  {provider}:\n"));
        text.push_str(&format!("    base_url: {}\n", yaml_scalar(base_url)));
        text.push_str(&format!("    api_key: {}\n", yaml_scalar(api_key)));
        text.push_str("    api_mode: chat_completions\n");
    }
    let path = dir.join("data").join("config.yaml");
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&path, text).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).await?;
    }
    Ok(())
}

fn yaml_scalar(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    })
}

/// 智能体镜像地址：OpenClaw 走 ghcr（可配镜像加速），Hermes 走 Docker Hub
async fn agent_image(template: &str, version: &str) -> AppResult<String> {
    if template == "hermes" {
        return Ok(format!("1panel/hermes-agent:{version}"));
    }
    let mirror = crate::config::Config::load()
        .ok()
        .and_then(|c| c.ghcr_mirror.clone())
        .unwrap_or_default();
    let prefix = if mirror.is_empty() {
        "ghcr.io/openclaw/openclaw".to_string()
    } else {
        let host = mirror
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/');
        format!("{host}/openclaw/openclaw")
    };
    Ok(format!("{prefix}:{version}"))
}

/// 写入 OpenClaw 配置（模型供应商 + 主模型）
async fn write_openclaw_config(
    dir: &Path,
    provider_slug: &str,
    base_url: &str,
    api_key: &str,
    models: &[String],
    primary_model: Option<&str>,
) -> AppResult<()> {
    let model_entries: Vec<serde_json::Value> = models
        .iter()
        .map(|m| json!({ "id": m, "name": m }))
        .collect();
    let mut cfg = json!({
        "gateway": { "mode": "local", "bind": "lan" },
        "models": {
            "mode": "merge",
            "providers": {
                provider_slug: {
                    "baseUrl": base_url,
                    "apiKey": api_key,
                    "api": "openai-completions",
                    "models": model_entries,
                }
            }
        }
    });
    if let Some(m) = primary_model {
        cfg["agents"] = json!({ "defaults": { "model": { "primary": m } } });
    }
    let path = dir.join("config").join("openclaw.json");
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(
        &path,
        serde_json::to_string_pretty(&cfg).unwrap_or_else(|_| "{}".into()),
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// ufw 允许访问地址
// ---------------------------------------------------------------------------

async fn ufw_active() -> bool {
    crate::service::system::run("ufw", &["status"])
        .await
        .map(|s| s.to_lowercase().contains("active"))
        .unwrap_or(false)
}

async fn apply_allowlist(port: u16, addrs: &[String]) -> AppResult<()> {
    if addrs.is_empty() || !ufw_active().await {
        return Ok(());
    }
    for a in addrs {
        crate::service::system::run(
            "ufw",
            &[
                "allow",
                "from",
                a.as_str(),
                "to",
                "any",
                "port",
                &port.to_string(),
                "proto",
                "tcp",
            ],
        )
        .await?;
    }
    // 先允许白名单，再拒绝其余来源
    let _ = crate::service::system::run("ufw", &["deny", &format!("{port}/tcp")]).await;
    Ok(())
}

async fn clear_allowlist(port: u16, addrs: &[String]) {
    for a in addrs {
        let _ = crate::service::system::run(
            "ufw",
            &[
                "delete",
                "allow",
                "from",
                a.as_str(),
                "to",
                "any",
                "port",
                &port.to_string(),
                "proto",
                "tcp",
            ],
        )
        .await;
    }
    let _ = crate::service::system::run("ufw", &["delete", "deny", &format!("{port}/tcp")]).await;
}

// ---------------------------------------------------------------------------
// 列表
// ---------------------------------------------------------------------------

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    template: String,
    version: String,
    webui_port: i64,
    gateway_token: String,
    allow_addresses: String,
    model_account_id: Option<i64>,
    model: String,
    backup_model: String,
    created_at: String,
}

pub async fn list(pool: &SqlitePool, data_dir: &Path) -> AppResult<Vec<Agent>> {
    let rows = sqlx::query_as::<_, Row>(
        "SELECT id, name, template, version, webui_port, gateway_token, allow_addresses, model_account_id, model, backup_model, created_at FROM agents ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    // 旧目录懒迁移
    for r in &rows {
        migrate_legacy(data_dir, &r.name).await;
    }
    // 一次 docker 调用拿全部 compose 容器状态
    let mut status_map: std::collections::HashMap<String, String> = Default::default();
    if let Ok(out) = crate::service::system::run(
        "docker",
        &[
            "ps",
            "-a",
            "--format",
            "{{.Label \"com.docker.compose.project\"}}|{{.State}}",
        ],
    )
    .await
    {
        for line in out.lines() {
            if let Some((proj, state)) = line.split_once('|') {
                status_map.insert(proj.to_string(), state.to_string());
            }
        }
    }
    Ok(rows
        .into_iter()
        .map(|r| {
            let state = status_map.get(&project_name(&r.name)).cloned();
            let status = match state.as_deref() {
                Some("running") => "running".to_string(),
                Some(_) => "stopped".to_string(),
                None => "missing".to_string(),
            };
            let container = container_name_for(&r.name, &r.template);
            Agent {
                id: r.id,
                name: r.name.clone(),
                template: r.template,
                version: r.version.clone(),
                webui_port: r.webui_port as u16,
                gateway_token: r.gateway_token,
                allow_addresses: serde_json::from_str(&r.allow_addresses).unwrap_or_default(),
                model_account_id: r.model_account_id,
                model: r.model,
                backup_model: r.backup_model,
                created_at: r.created_at,
                status,
                container,
            }
        })
        .collect())
}

fn container_name_for(name: &str, template: &str) -> String {
    format!(
        "{}-{}-1",
        project_name(name),
        if template == "hermes" { "hermes-agent" } else { "openclaw-gateway" }
    )
}

// ---------------------------------------------------------------------------
// 创建 / 生命周期（委托编排服务）
// ---------------------------------------------------------------------------

pub async fn create(
    pool: &SqlitePool,
    data_dir: &Path,
    tasks: &std::sync::Arc<TaskStore>,
    req: &AgentCreateRequest,
) -> AppResult<String> {
    let name = req.name.trim().to_lowercase();
    if name.is_empty()
        || name.len() > 63
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(AppError::BadRequest(
            "名称仅支持小写字母、数字与 -（不超过 63 位）".into(),
        ));
    }
    if req.template != "openclaw" && req.template != "hermes" {
        return Err(AppError::BadRequest(format!("暂不支持的模板: {}", req.template)));
    }
    if req.webui_port == 0 || req.webui_port > 65535 {
        return Err(AppError::BadRequest("端口不合法".into()));
    }
    if req.webui_port == 80 || req.webui_port == 443 {
        return Err(AppError::BadRequest(
            "端口 80/443 为网站功能保留端口，智能体不可占用".into(),
        ));
    }
    if process::port_conflict(req.webui_port, "0.0.0.0").is_some() {
        return Err(AppError::BadRequest(format!("端口 {} 已被占用", req.webui_port)));
    }
    let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM agents WHERE name = ?")
        .bind(&name)
        .fetch_one(pool)
        .await?;
    if exists.0 > 0 {
        return Err(AppError::BadRequest("智能体名称已存在".into()));
    }
    let image = agent_image(&req.template, &req.version).await?;
    let token: String = {
        const HEX: &[u8] = b"0123456789abcdef";
        let mut rb = [0u8; 32];
        rand::rng().fill_bytes(&mut rb);
        rb.iter().map(|x| HEX[(*x % 16) as usize] as char).collect()
    };
    // 模型账号 → 模板配置文件
    let account_info: Option<(String, String, String, String)> =
        if let Some(mid) = req.model_account_id {
            let acct = model_account::get(pool, mid).await?;
            let provider_slug = slug(&acct.name);
            let models: Vec<String> = serde_json::from_str(&acct.models).unwrap_or_default();
            let pick = if !req.model.trim().is_empty() {
                req.model.trim().to_string()
            } else if models.is_empty() {
                return Err(AppError::BadRequest(
                    "模型账号没有模型列表且未指定模型".into(),
                ));
            } else {
                models[0].clone()
            };
            Some((provider_slug, acct.base_url.clone(), acct.api_key.clone(), pick))
        } else {
            None
        };
    if req.template == "hermes" && account_info.is_none() {
        return Err(AppError::BadRequest(
            "Hermes Agent 创建时需要选择模型账号".into(),
        ));
    }
    let dir = agent_dir(data_dir, &name);
    if req.template != "hermes" {
        tokio::fs::create_dir_all(dir.join("config")).await?;
    }
    match req.template.as_str() {
        "hermes" => {
            let account_ref = account_info.as_ref().map(|(slug, base, key, model)| {
                (slug.as_str(), base.as_str(), key.as_str(), model.as_str())
            });
            write_hermes_config(&dir, account_ref).await?;
        }
        _ => {
            if let (Some(mid), Some((provider_slug, base, key, pick))) =
                (req.model_account_id, &account_info)
            {
                let acct = model_account::get(pool, mid).await?;
                let models: Vec<String> = serde_json::from_str(&acct.models).unwrap_or_default();
                write_openclaw_config(
                    &dir,
                    provider_slug,
                    base,
                    key,
                    &models,
                    Some(&format!("{provider_slug}/{pick}")),
                )
                .await?;
            }
        }
    }
    if req.template == "hermes" {
        // 1Panel Hermes 镜像的 gateway 启动脚本固定进入 HERMES_HOME/workspace。
        let _ = tokio::fs::create_dir_all(dir.join("data").join("workspace")).await;
    } else {
        let _ = tokio::fs::create_dir_all(dir.join("workspace")).await;
    }
    let addrs_json = serde_json::to_string(&req.allow_addresses).unwrap_or_else(|_| "[]".into());
    let env_content = if req.template == "hermes" {
        format!(
            "VERSION={version}\nIMAGE={image}\nWEBUI_PORT={port}\nAUTH_USER=admin\nAUTH_PASSWORD={token}\nDATA_DIR={data}\nTZ=Asia/Shanghai\n",
            version = req.version,
            image = image,
            port = req.webui_port,
            token = token,
            data = dir.join("data").display(),
        )
    } else {
        format!(
            "VERSION={version}\nIMAGE={image}\nWEBUI_PORT={port}\nGATEWAY_TOKEN={token}\nCONFIG_DIR={config}\nWORKSPACE_DIR={workspace}\nTZ=Asia/Shanghai\n",
            version = req.version,
            image = image,
            port = req.webui_port,
            config = dir.join("config").display(),
            workspace = dir.join("workspace").display(),
        )
    };
    tokio::fs::write(dir.join(".env"), env_content).await?;
    tokio::fs::write(dir.join("docker-compose.yml"), compose_yaml(&req.template)).await?;
    // OpenClaw 容器以 uid 1000(node) 运行，宿主目录需属主匹配
    let _ = tokio::process::Command::new("chown")
        .args(["-R", "1000:1000"])
        .arg(&dir)
        .status()
        .await;
    sqlx::query(
        "INSERT INTO agents (name, template, version, webui_port, gateway_token, allow_addresses, model_account_id, model, backup_model, applied_allowlist)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&name)
    .bind(&req.template)
    .bind(&req.version)
    .bind(req.webui_port as i64)
    .bind(&token)
    .bind(&addrs_json)
    .bind(req.model_account_id)
    .bind(req.model.trim())
    .bind(req.backup_model.trim())
    .bind("[]")
    .execute(pool)
    .await?;
    if !req.allow_addresses.is_empty() && ufw_active().await {
        apply_allowlist(req.webui_port, &req.allow_addresses).await?;
        sqlx::query("UPDATE agents SET applied_allowlist = ? WHERE name = ?")
            .bind(&addrs_json)
            .bind(&name)
            .execute(pool)
            .await?;
    }
    tracing::info!("智能体已创建: {name}");
    compose::action(
        data_dir,
        tasks,
        &project_name(&name),
        "up",
        compose::ActionOpts {
            pull: false,
            cpu_limit: 0,
            mem_limit_mb: 0,
        },
    )
}

pub async fn action(
    pool: &SqlitePool,
    data_dir: &Path,
    tasks: &std::sync::Arc<TaskStore>,
    id: i64,
    action: &str,
) -> AppResult<String> {
    let row = load_row(pool, id).await?;
    migrate_legacy(data_dir, &row.name).await;
    let dir = agent_dir(data_dir, &row.name);
    if !dir.exists() {
        return Err(AppError::BadRequest("智能体目录不存在".into()));
    }
    // 启动/重启/升级前同步模型账号配置（key 轮转等变更自动跟进）
    if matches!(action, "start" | "restart" | "upgrade") {
        sync_model_config(pool, data_dir, &row).await?;
    }
    let (sub, pull) = match action {
        "start" => ("up", false),
        "stop" => ("down", false),
        "restart" => ("restart", false),
        "upgrade" => ("up", true),
        other => return Err(AppError::BadRequest(format!("不支持的操作: {other}"))),
    };
    compose::action(
        data_dir,
        tasks,
        &project_name(&row.name),
        sub,
        compose::ActionOpts {
            pull,
            cpu_limit: 0,
            mem_limit_mb: 0,
        },
    )
}

pub async fn remove(pool: &SqlitePool, data_dir: &Path, id: i64) -> AppResult<()> {
    let row = load_row(pool, id).await?;
    let addrs: Vec<String> = serde_json::from_str(&row.allow_addresses).unwrap_or_default();
    clear_allowlist(row.webui_port as u16, &addrs).await;
    compose::remove(data_dir, &project_name(&row.name)).await?;
    let legacy = legacy_dir(data_dir, &row.name);
    if legacy.exists() {
        let _ = tokio::fs::remove_dir_all(&legacy).await;
    }
    sqlx::query("DELETE FROM agents WHERE id = ?").bind(id).execute(pool).await?;
    tracing::info!("智能体已删除: {}", row.name);
    Ok(())
}

async fn load_row(pool: &SqlitePool, id: i64) -> AppResult<Row> {
    sqlx::query_as::<_, Row>(
        "SELECT id, name, template, version, webui_port, gateway_token, allow_addresses, model_account_id, model, backup_model, created_at FROM agents WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("智能体不存在".into()))
}

/// 将智能体引用的模型账号配置同步进 openclaw.json（保留其余配置键）
pub async fn sync_model_config(pool: &SqlitePool, data_dir: &Path, row: &Row) -> AppResult<()> {
    let Some(acct_id) = row.model_account_id else {
        return Ok(());
    };
    let acct = model_account::get(pool, acct_id).await?;
    let provider_slug = slug(&acct.name);
    let models: Vec<String> = serde_json::from_str(&acct.models).unwrap_or_default();
    let pick = if !row.model.trim().is_empty() {
        row.model.trim().to_string()
    } else {
        models.first().cloned().unwrap_or_default()
    };
    let dir = agent_dir(data_dir, &row.name);
    if row.template == "hermes" {
        let account_ref = if pick.is_empty() {
            None
        } else {
            Some((
                provider_slug.as_str(),
                acct.base_url.as_str(),
                acct.api_key.as_str(),
                pick.as_str(),
            ))
        };
        write_hermes_config(&dir, account_ref).await?;
        let _ = tokio::process::Command::new("chown")
            .args(["-R", "1000:1000"])
            .arg(dir.join("config"))
            .status()
            .await;
        return Ok(());
    }
    let cfg_path = dir.join("config").join("openclaw.json");
    let mut cfg: serde_json::Value = tokio::fs::read_to_string(&cfg_path)
        .await
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}));
    cfg["models"]["mode"] = json!("merge");
    cfg["models"]["providers"][&provider_slug] = json!({
        "baseUrl": acct.base_url,
        "apiKey": acct.api_key,
        "api": "openai-completions",
        "models": models.iter().map(|m| json!({ "id": m, "name": m })).collect::<Vec<_>>(),
    });
    if !pick.is_empty() {
        let mut model_cfg = json!({ "primary": format!("{provider_slug}/{pick}") });
        if !row.backup_model.trim().is_empty() {
            model_cfg["fallbacks"] = json!([format!("{provider_slug}/{}", row.backup_model.trim())]);
        }
        cfg["agents"]["defaults"]["model"] = model_cfg;
    }
    if let Some(parent) = cfg_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&cfg_path, serde_json::to_string_pretty(&cfg)?).await?;
    let _ = tokio::process::Command::new("chown")
        .args(["1000:1000"])
        .arg(&cfg_path)
        .status()
        .await;
    Ok(())
}

/// 修改智能体引用的模型账号/主模型/备用模型，重写配置并重启容器
pub async fn update_model(
    pool: &SqlitePool,
    data_dir: &Path,
    tasks: &std::sync::Arc<TaskStore>,
    id: i64,
    account_id: Option<i64>,
    model: &str,
    backup_model: &str,
) -> AppResult<()> {
    let row = load_row(pool, id).await?;
    if let Some(aid) = account_id {
        model_account::get(pool, aid).await?;
    }
    sqlx::query(
        "UPDATE agents SET model_account_id = ?, model = ?, backup_model = ? WHERE id = ?",
    )
    .bind(account_id)
    .bind(model.trim())
    .bind(backup_model.trim())
    .bind(id)
    .execute(pool)
    .await?;
    let row = load_row(pool, id).await?;
    sync_model_config(pool, data_dir, &row).await?;
    let _ = compose::action(
        data_dir,
        tasks,
        &project_name(&row.name),
        "restart",
        compose::ActionOpts {
            pull: false,
            cpu_limit: 0,
            mem_limit_mb: 0,
        },
    );
    tracing::info!("智能体 {} 模型配置已更新", row.name);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hermes_compose_enables_dashboard_and_uses_data_volume() {
        let yaml = compose_yaml("hermes");
        assert!(yaml.contains("HERMES_DASHBOARD: \"1\""));
        assert!(yaml.contains("${DATA_DIR}:/opt/data"));
        assert!(!yaml.contains("/etc/hermes/config.yaml"));
    }

    #[tokio::test]
    async fn hermes_config_writes_model_and_provider_schema() {
        let dir = std::env::temp_dir().join(format!(
            "openpanel-agent-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        write_hermes_config(
            &dir,
            Some(("test-provider", "https://example.com/v1", "sk-test", "test-model")),
        )
        .await
        .unwrap();
        let text = tokio::fs::read_to_string(dir.join("data").join("config.yaml"))
            .await
            .unwrap();
        assert!(text.contains("provider: \"test-provider\""));
        assert!(text.contains("default: \"test-model\""));
        assert!(text.contains("base_url: \"https://example.com/v1\""));
        assert!(text.contains("api_key: \"sk-test\""));
        tokio::fs::remove_dir_all(dir).await.unwrap();
    }
}
