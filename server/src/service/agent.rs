//! 智能体管理：容器化智能体应用（首批模板 OpenClaw）
//!
//! - 每个智能体一个目录（data_dir/agents/<name>）：compose.yaml + .env + openclaw.json
//! - 安装/升级走 docker compose CLI（任务流式日志）
//! - 允许访问地址通过 ufw 源地址规则强制（ufw 未激活时跳过并警告）

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::json;
use sqlx::SqlitePool;
use rand::Rng;

use crate::dto::{Agent, AgentCreateRequest};
use crate::error::{AppError, AppResult};
use crate::service::{model_account, process, tasks::TaskStore};

const AGENT_DIR: &str = "agents";

fn agents_root(data_dir: &Path) -> PathBuf {
    data_dir.join(AGENT_DIR)
}

fn agent_dir(data_dir: &Path, name: &str) -> PathBuf {
    agents_root(data_dir).join(name)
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

fn compose_yaml(version: &str) -> String {
    let _ = version;
    r#"services:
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
"#.to_string()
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
    let _ = crate::service::system::run(
        "ufw",
        &["deny", &format!("{port}/tcp")],
    )
    .await;
    Ok(())
}

async fn clear_allowlist(port: u16, addrs: &[String]) {
    for a in addrs {
        let _ = crate::service::system::run(
            "ufw",
            &["delete", "allow", "from", a.as_str(), "to", "any", "port", &port.to_string(), "proto", "tcp"],
        )
        .await;
    }
    let _ = crate::service::system::run("ufw", &["delete", "deny", &format!("{port}/tcp")]).await;
}

// ---------------------------------------------------------------------------
// 列表与状态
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

/// OpenClaw 镜像地址：配置了 ghcr 镜像加速时用镜像前缀
async fn agent_image(pool: &SqlitePool, version: &str) -> AppResult<String> {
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
    let _ = pool;
    Ok(format!("{prefix}:{version}"))
}

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<Agent>> {
    let rows = sqlx::query_as::<_, Row>(
        "SELECT id, name, template, version, webui_port, gateway_token, allow_addresses, model_account_id, model, backup_model, created_at FROM agents ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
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
            let state = status_map.get(&r.name).cloned();
            let status = match state.as_deref() {
                Some("running") => "running".to_string(),
                Some(_) => "stopped".to_string(),
                None => "missing".to_string(),
            };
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
                container: format!("{name}-openclaw-gateway-1", name = r.name),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// 创建 / 生命周期
// ---------------------------------------------------------------------------

pub fn spawn_create(
    pool: SqlitePool,
    data_dir: PathBuf,
    tasks: Arc<TaskStore>,
    req: AgentCreateRequest,
) -> AppResult<String> {
    let name = req.name.trim().to_lowercase();
    if name.is_empty() || name.len() > 63 || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(AppError::BadRequest(
            "名称仅支持小写字母、数字与 -（不超过 63 位）".into(),
        ));
    }
    if req.template != "openclaw" {
        return Err(AppError::BadRequest(format!(
            "暂不支持的模板: {}",
            req.template
        )));
    }
    if req.webui_port == 0 || req.webui_port > 65535 {
        return Err(AppError::BadRequest("端口不合法".into()));
    }
    let task_id = tasks.create("agent");
    let tid = task_id.clone();
    tokio::spawn(async move {
        let result = do_create(&pool, &data_dir, &tasks, &tid, &name, &req).await;
        match result {
            Ok(()) => tasks.set_status(&tid, "success"),
            Err(e) => {
                tasks.push(&tid, format!("创建失败: {}", e.detail()));
                tasks.set_status(&tid, "failed");
            }
        }
    });
    Ok(task_id)
}

async fn do_create(
    pool: &SqlitePool,
    data_dir: &Path,
    tasks: &Arc<TaskStore>,
    task_id: &str,
    name: &str,
    req: &AgentCreateRequest,
) -> AppResult<()> {
    if process::port_conflict(req.webui_port, "0.0.0.0").is_some() {
        return Err(AppError::BadRequest(format!(
            "端口 {} 已被占用",
            req.webui_port
        )));
    }
    let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM agents WHERE name = ?")
        .bind(name)
        .fetch_one(pool)
        .await?;
    if exists.0 > 0 {
        return Err(AppError::BadRequest("智能体名称已存在".into()));
    }
    // 模型账号与主模型
    let mut provider_slug = String::new();
    let mut primary: Option<String> = None;
    if let Some(mid) = req.model_account_id {
        let acct = model_account::get(pool, mid).await?;
        provider_slug = slug(&acct.name);
        let models: Vec<String> = serde_json::from_str(&acct.models).unwrap_or_default();
        let pick = if !req.model.trim().is_empty() {
            req.model.trim().to_string()
        } else if models.is_empty() {
            return Err(AppError::BadRequest("模型账号没有模型列表且未指定模型".into()));
        } else {
            models[0].clone()
        };
        primary = Some(format!("{provider_slug}/{pick}"));
        let dir = agent_dir(data_dir, name);
        tokio::fs::create_dir_all(dir.join("config")).await?;
        tokio::fs::create_dir_all(dir.join("workspace")).await?;
        write_openclaw_config(
            &dir,
            &provider_slug,
            &acct.base_url,
            &acct.api_key,
            &models,
            primary.as_deref(),
        )
        .await?;
    }
    const HEX: &[u8] = b"0123456789abcdef";
    let mut rb = [0u8; 32];
    rand::rng().fill_bytes(&mut rb);
    let token: String = rb.iter().map(|x| HEX[(*x % 16) as usize] as char).collect();
    let dir = agent_dir(data_dir, name);
    tokio::fs::create_dir_all(&dir).await?;
    let addrs_json = serde_json::to_string(&req.allow_addresses).unwrap_or_else(|_| "[]".into());
    // .env
    let image = agent_image(pool, &req.version).await?;
    let env_content = format!(
        "VERSION={version}\nIMAGE={image}\nWEBUI_PORT={port}\nGATEWAY_TOKEN={token}\nCONFIG_DIR={config}\nWORKSPACE_DIR={workspace}\nTZ=Asia/Shanghai\n",
        version = req.version,
        image = image,
        port = req.webui_port,
        config = dir.join("config").display(),
        workspace = dir.join("workspace").display(),
    );
    tokio::fs::write(dir.join(".env"), env_content).await?;
    tokio::fs::write(dir.join("compose.yaml"), compose_yaml(&req.version)).await?;
    // OpenClaw 容器以 uid 1000(node) 运行，宿主目录需属主匹配
    let _ = tokio::process::Command::new("chown")
        .args(["-R", "1000:1000"])
        .arg(&dir)
        .status()
        .await;
    sqlx::query(
        "INSERT INTO agents (name, template, version, webui_port, gateway_token, allow_addresses, model_account_id, model, backup_model, applied_allowlist)
         VALUES (?, 'openclaw', ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(name)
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
    // 拉起容器
    tasks.push(task_id, "docker compose up -d ...".to_string());
    let out = tokio::process::Command::new("docker")
        .args(["compose", "up", "-d"])
        .current_dir(&dir)
        .output()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("docker compose 启动失败: {e}")))?;
    for line in String::from_utf8_lossy(&out.stderr).lines().chain(String::from_utf8_lossy(&out.stdout).lines()) {
        let t = line.trim();
        if !t.is_empty() {
            tasks.push(task_id, t.to_string());
        }
    }
    if !out.status.success() {
        return Err(AppError::BadRequest("容器启动失败（见日志）".into()));
    }
    // 允许访问地址（ufw）
    if !req.allow_addresses.is_empty() {
        if ufw_active().await {
            apply_allowlist(req.webui_port, &req.allow_addresses).await?;
            sqlx::query("UPDATE agents SET applied_allowlist = ? WHERE name = ?")
                .bind(&addrs_json)
                .bind(name)
                .execute(pool)
                .await?;
            tasks.push(
                task_id,
                format!("已按允许访问地址配置防火墙: {}", req.allow_addresses.join(", ")),
            );
        } else {
            tasks.push(
                task_id,
                "ufw 未激活，允许访问地址未生效（端口已对外暴露，请注意风险）".to_string(),
            );
        }
    }
    tracing::info!("智能体已创建: {name}");
    Ok(())
}

pub async fn action(pool: &SqlitePool, data_dir: &Path, id: i64, action: &str) -> AppResult<()> {
    let row = load_row(pool, id).await?;
    let dir = agent_dir(data_dir, &row.name);
    if !dir.exists() {
        return Err(AppError::BadRequest("智能体目录不存在".into()));
    }
    // 启动/重启/升级前同步模型账号配置（key 轮转等变更自动跟进）
    if matches!(action, "start" | "restart" | "upgrade") {
        sync_model_config(pool, data_dir, &row).await?;
    }
    match action {
        "start" | "stop" | "restart" => {
            let out = tokio::process::Command::new("docker")
                .args(["compose", action])
                .current_dir(&dir)
                .output()
                .await
                .map_err(|e| AppError::Internal(anyhow::anyhow!("执行失败: {e}")))?;
            if !out.status.success() {
                return Err(AppError::BadRequest(format!(
                    "执行失败: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )));
            }
        }
        "upgrade" => {
            let pull = tokio::process::Command::new("docker")
                .args(["compose", "pull"])
                .current_dir(&dir)
                .output()
                .await
                .map_err(|e| AppError::Internal(anyhow::anyhow!("拉取失败: {e}")))?;
            if !pull.status.success() {
                return Err(AppError::BadRequest(format!(
                    "拉取镜像失败: {}",
                    String::from_utf8_lossy(&pull.stderr).trim()
                )));
            }
            let up = tokio::process::Command::new("docker")
                .args(["compose", "up", "-d"])
                .current_dir(&dir)
                .output()
                .await
                .map_err(|e| AppError::Internal(anyhow::anyhow!("重建失败: {e}")))?;
            if !up.status.success() {
                return Err(AppError::BadRequest(format!(
                    "重建失败: {}",
                    String::from_utf8_lossy(&up.stderr).trim()
                )));
            }
        }
        "remove" => {
            let _ = tokio::process::Command::new("docker")
                .args(["compose", "down"])
                .current_dir(&dir)
                .output()
                .await;
            let addrs: Vec<String> =
                serde_json::from_str(&row.allow_addresses).unwrap_or_default();
            clear_allowlist(row.webui_port as u16, &addrs).await;
            let _ = tokio::fs::remove_dir_all(&dir).await;
            sqlx::query("DELETE FROM agents WHERE id = ?").bind(id).execute(pool).await?;
            tracing::info!("智能体已删除: {}", row.name);
        }
        other => return Err(AppError::BadRequest(format!("不支持的操作: {other}"))),
    }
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
pub async fn sync_model_config(
    pool: &SqlitePool,
    data_dir: &Path,
    row: &Row,
) -> AppResult<()> {
    let Some(acct_id) = row.model_account_id else {
        return Ok(());
    };
    let acct = model_account::get(pool, acct_id).await?;
    let provider_slug = slug(&acct.name);
    let models: Vec<String> = serde_json::from_str(&acct.models).unwrap_or_default();
    let dir = agent_dir(data_dir, &row.name);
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
    let pick = if !row.model.trim().is_empty() {
        row.model.trim().to_string()
    } else {
        models.first().cloned().unwrap_or_default()
    };
    if !pick.is_empty() {
        let mut model_cfg = json!({ "primary": format!("{provider_slug}/{pick}") });
        if !row.backup_model.trim().is_empty() {
            model_cfg["fallbacks"] =
                json!([format!("{provider_slug}/{}", row.backup_model.trim())]);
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
    id: i64,
    account_id: Option<i64>,
    model: &str,
    backup_model: &str,
) -> AppResult<()> {
    let row = load_row(pool, id).await?;
    if let Some(aid) = account_id {
        // 校验账号存在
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
    let dir = agent_dir(data_dir, &row.name);
    if dir.exists() {
        let _ = tokio::process::Command::new("docker")
            .args(["compose", "restart"])
            .current_dir(&dir)
            .output()
            .await;
    }
    tracing::info!("智能体 {} 模型配置已更新", row.name);
    Ok(())
}
