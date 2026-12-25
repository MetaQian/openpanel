use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use sqlx::SqlitePool;

use crate::dto::{
    AddRuleRequest, AppInstall, AppInstallRequest, AppMeta, AppParam, DeleteRuleRequest,
};
use crate::error::{AppError, AppResult};
use crate::service::{compose, firewall, tasks};

fn param(
    key: &str,
    label: &str,
    kind: &str,
    default: Option<&str>,
    required: bool,
) -> AppParam {
    AppParam {
        key: key.to_string(),
        label: label.to_string(),
        kind: kind.to_string(),
        default: default.map(Into::into),
        options: Vec::new(),
        hint: None,
        readonly: false,
        required,
    }
}

fn version_param(options: &[&str], default: &str) -> AppParam {
    AppParam {
        kind: "select".to_string(),
        options: options.iter().map(|s| s.to_string()).collect(),
        ..param("IMAGE_VERSION", "版本", "select", Some(default), true)
    }
}

fn restart_param() -> AppParam {
    AppParam {
        kind: "select".to_string(),
        options: vec![
            "unless-stopped".into(),
            "always".into(),
            "on-failure".into(),
            "no".into(),
        ],
        ..param("RESTART", "重启规则", "select", Some("unless-stopped"), true)
    }
}

fn readonly_port(port: &'static str) -> AppParam {
    AppParam {
        kind: "readonly".to_string(),
        readonly: true,
        ..param("CONTAINER_PORT", "容器端口", "readonly", Some(port), false)
    }
}

/// 内置应用模板（YAML 中 ${PARAM} 占位，值写入项目 .env）
fn all_apps() -> Vec<(AppMeta, &'static str)> {
    vec![
        (
            AppMeta {
                key: "nginx".into(),
                name: "Nginx".into(),
                description: "轻量 Web 服务器 / 静态站点".into(),
                category: "Web".into(),
                params: vec![
                    version_param(
                        &["stable-alpine", "mainline-alpine", "alpine"],
                        "stable-alpine",
                    ),
                    param("HOST_PORT", "主机端口", "text", Some("8080"), true),
                    param(
                        "MOUNT_DIR",
                        "静态目录",
                        "text",
                        Some("/opt/openpanel-data/apps/nginx"),
                        true,
                    ),
                    readonly_port("80"),
                    restart_param(),
                ],
            },
            include_str!("../../apps/nginx.yml"),
        ),
        (
            AppMeta {
                key: "redis".into(),
                name: "Redis".into(),
                description: "内存缓存 / 键值数据库".into(),
                category: "数据库".into(),
                params: vec![
                    version_param(&["7-alpine", "7", "6-alpine"], "7-alpine"),
                    param("HOST_PORT", "主机端口", "text", Some("6379"), true),
                    param("PASSWORD", "访问密码", "password", None, true),
                    param(
                        "MOUNT_DIR",
                        "数据目录",
                        "text",
                        Some("/opt/openpanel-data/apps/redis"),
                        true,
                    ),
                    readonly_port("6379"),
                    restart_param(),
                ],
            },
            include_str!("../../apps/redis.yml"),
        ),
        (
            AppMeta {
                key: "mysql".into(),
                name: "MySQL".into(),
                description: "关系型数据库 8.0".into(),
                category: "数据库".into(),
                params: vec![
                    version_param(&["8.0", "8.4"], "8.0"),
                    param("HOST_PORT", "主机端口", "text", Some("3306"), true),
                    param("ROOT_PASSWORD", "root 密码", "password", None, true),
                    param(
                        "MOUNT_DIR",
                        "数据目录",
                        "text",
                        Some("/opt/openpanel-data/apps/mysql"),
                        true,
                    ),
                    readonly_port("3306"),
                    restart_param(),
                ],
            },
            include_str!("../../apps/mysql.yml"),
        ),
        (
            AppMeta {
                key: "postgres".into(),
                name: "PostgreSQL".into(),
                description: "关系型数据库 16".into(),
                category: "数据库".into(),
                params: vec![
                    version_param(&["16-alpine", "17-alpine"], "16-alpine"),
                    param("HOST_PORT", "主机端口", "text", Some("5432"), true),
                    param("POSTGRES_PASSWORD", "密码", "password", None, true),
                    param(
                        "MOUNT_DIR",
                        "数据目录",
                        "text",
                        Some("/opt/openpanel-data/apps/postgres"),
                        true,
                    ),
                    readonly_port("5432"),
                    restart_param(),
                ],
            },
            include_str!("../../apps/postgres.yml"),
        ),
        (
            AppMeta {
                key: "portainer".into(),
                name: "Portainer".into(),
                description: "容器管理 Web UI".into(),
                category: "工具".into(),
                params: vec![
                    version_param(&["stable", "lts"], "stable"),
                    param("HOST_PORT", "主机端口", "text", Some("9443"), true),
                    readonly_port("9443"),
                    restart_param(),
                ],
            },
            include_str!("../../apps/portainer.yml"),
        ),
        (
            AppMeta {
                key: "uptime-kuma".into(),
                name: "Uptime Kuma".into(),
                description: "服务可用性监控".into(),
                category: "工具".into(),
                params: vec![
                    version_param(&["1", "latest"], "1"),
                    param("HOST_PORT", "主机端口", "text", Some("3001"), true),
                    param(
                        "MOUNT_DIR",
                        "数据目录",
                        "text",
                        Some("/opt/openpanel-data/apps/uptime-kuma"),
                        true,
                    ),
                    readonly_port("3001"),
                    restart_param(),
                ],
            },
            include_str!("../../apps/uptime-kuma.yml"),
        ),
    ]
}

// ---------------------------------------------------------------------------
// 线上仓库（Cloudflare Worker）：远程目录 + 缓存
// ---------------------------------------------------------------------------

/// 远程应用（字段与 app.json 对齐）
#[derive(Debug, Clone, serde::Deserialize)]
struct RemoteApp {
    key: String,
    name: String,
    description: String,
    category: String,
    #[serde(default)]
    params: Vec<AppParam>,
    compose: String,
}

#[derive(Debug, serde::Deserialize)]
struct RemoteCatalog {
    #[serde(default)]
    apps: Vec<RemoteApp>,
}

struct RemoteCache {
    fetched_at: std::time::Instant,
    apps: Vec<RemoteApp>,
}

static REMOTE: OnceLock<Mutex<Option<RemoteCache>>> = OnceLock::new();
const CACHE_TTL: Duration = Duration::from_secs(300);

fn cache_slot() -> &'static Mutex<Option<RemoteCache>> {
    REMOTE.get_or_init(Default::default)
}

/// 拉取远程目录（5 分钟缓存）；任何失败返回 None 由调用方回落内置模板
pub async fn remote_apps(url: &str) -> Option<Vec<RemoteApp>> {
    if let Some(cache) = cache_slot().lock().unwrap().as_ref() {
        if cache.fetched_at.elapsed() < CACHE_TTL {
            return Some(cache.apps.clone());
        }
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;
    let resp = client
        .get(format!("{}/api/apps", url.trim_end_matches('/')))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let catalog: RemoteCatalog = resp.json().await.ok()?;
    if catalog.apps.is_empty() {
        return None;
    }
    *cache_slot().lock().unwrap() = Some(RemoteCache {
        fetched_at: std::time::Instant::now(),
        apps: catalog.apps.clone(),
    });
    Some(catalog.apps)
}

fn remote_to_meta(app: &RemoteApp) -> AppMeta {
    AppMeta {
        key: app.key.clone(),
        name: app.name.clone(),
        description: app.description.clone(),
        category: app.category.clone(),
        params: app.params.clone(),
    }
}

/// 应用目录：配置了线上仓库时优先远程，失败回落内置
pub async fn catalog(registry_url: Option<&str>) -> Vec<AppMeta> {
    if let Some(url) = registry_url {
        if let Some(apps) = remote_apps(url).await {
            tracing::info!("应用目录来自线上仓库: {} 个应用", apps.len());
            return apps.iter().map(remote_to_meta).collect();
        }
        tracing::warn!("线上应用仓库不可用，回落内置模板");
    }
    all_apps().into_iter().map(|(m, _)| m).collect()
}

/// 解析应用模板：远程优先，回落内置
async fn resolve_app(
    key: &str,
    registry_url: Option<&str>,
) -> AppResult<(AppMeta, String)> {
    if let Some(url) = registry_url {
        if let Some(apps) = remote_apps(url).await {
            if let Some(app) = apps.iter().find(|a| a.key == key) {
                return Ok((remote_to_meta(app), app.compose.clone()));
            }
        }
    }
    all_apps()
        .into_iter()
        .find(|(m, _)| m.key == key)
        .map(|(m, y)| (m, y.to_string()))
        .ok_or_else(|| AppError::BadRequest(format!("未知应用: {key}")))
}

/// 构建 .env 键值：模板参数 + 派生 PORT_BIND；校验模板占位符全部有值
fn build_env(
    yaml: &str,
    req: &AppInstallRequest,
    meta: &AppMeta,
) -> AppResult<HashMap<String, String>> {
    let mut env = HashMap::new();
    for p in &meta.params {
        if p.readonly {
            continue;
        }
        let value = req
            .params
            .get(p.key.as_str())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .or_else(|| p.default.clone())
            .ok_or_else(|| AppError::BadRequest(format!("缺少必填参数: {}", p.label)))?;
        env.insert(p.key.to_string(), value.replace('\n', " "));
    }
    let host_port = env.get("HOST_PORT").cloned().unwrap_or_default();
    let bind_host = if req.external_access {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    };
    env.insert("PORT_BIND".into(), format!("{bind_host}:{host_port}"));

    // 校验 YAML 中所有 ${NAME} 占位符都有值
    let mut rest = yaml;
    while let Some(pos) = rest.find("${") {
        rest = &rest[pos + 2..];
        let Some(end) = rest.find('}') else {
            return Err(AppError::BadRequest("模板占位符不完整".into()));
        };
        let name = &rest[..end];
        rest = &rest[end + 1..];
        if !env.contains_key(name) {
            return Err(AppError::BadRequest(format!("模板参数缺失: {name}")));
        }
    }
    Ok(env)
}

fn env_content(meta: &AppMeta, env: &HashMap<String, String>, external: bool) -> String {
    let mut lines = Vec::new();
    for p in &meta.params {
        if p.readonly {
            continue;
        }
        if let Some(v) = env.get(p.key.as_str()) {
            lines.push(format!("{}={}", p.key, v));
        }
    }
    if let Some(v) = env.get("PORT_BIND") {
        lines.push(format!("PORT_BIND={v}"));
    }
    lines.push(format!("EXTERNAL_ACCESS={external}"));
    lines.join("\n") + "\n"
}

pub async fn installed(pool: &SqlitePool) -> AppResult<Vec<AppInstall>> {
    let rows = sqlx::query_as::<_, AppInstall>(
        "SELECT id, app_key, name, created_at FROM app_installs ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// 内部行（含 params，不对外暴露密码等参数）
#[derive(sqlx::FromRow)]
struct AppInstallRow {
    id: i64,
    app_key: String,
    name: String,
    created_at: String,
    params: String,
}

/// 安装应用：compose 模板保留占位符，参数写入 .env；异步 up
pub async fn install(
    pool: &SqlitePool,
    data_dir: &Path,
    tasks: &Arc<tasks::TaskStore>,
    req: &AppInstallRequest,
    registry_url: Option<&str>,
) -> AppResult<String> {
    let (meta, yaml) = resolve_app(&req.key, registry_url).await?;
    let name = req.name.trim();
    let name_ok = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !name_ok {
        return Err(AppError::BadRequest(
            "实例名称仅支持小写字母、数字与 -（不超过 64 位）".into(),
        ));
    }
    let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM app_installs WHERE name = ?")
        .bind(name)
        .fetch_one(pool)
        .await?;
    if exists.0 > 0 {
        return Err(AppError::BadRequest("实例名称已存在".into()));
    }

    let env = build_env(&yaml, req, &meta)?;
    // 先写 .env 再写 compose 文件：save_file 的 config 校验需要 .env 提供变量值
    compose::write_env(data_dir, name, &env_content(&meta, &env, req.external_access)).await?;
    compose::save_file(data_dir, name, &yaml).await?;

    // 允许外部访问时放行防火墙端口
    if req.external_access {
        if let Ok(port) = env.get("HOST_PORT").map(|s| s.as_str()).unwrap_or("").parse::<u32>() {
            if firewall::detect().await != firewall::Manager::None {
                let _ = firewall::add_rule(&AddRuleRequest {
                    port,
                    proto: "tcp".into(),
                    comment: Some(format!("openpanel-app-{name}")),
                })
                .await;
            }
        }
    }

    sqlx::query("INSERT INTO app_installs (app_key, name, params) VALUES (?, ?, ?)")
        .bind(&req.key)
        .bind(name)
        .bind({
            let mut stored = req.params.clone();
            stored.insert(
                "EXTERNAL_ACCESS".to_string(),
                req.external_access.to_string(),
            );
            serde_json::to_string(&stored).unwrap_or_default()
        })
        .execute(pool)
        .await?;

    let task_id = compose::action(data_dir, tasks, name, "up")?;
    tracing::info!("安装应用: {} ({})", meta.name, name);
    Ok(task_id)
}

/// 卸载应用：down + 删除编排目录（含 .env）+ 删除记录
pub async fn uninstall(pool: &SqlitePool, data_dir: &Path, id: i64) -> AppResult<()> {
    let row = sqlx::query_as::<_, AppInstallRow>(
        "SELECT id, app_key, name, created_at, params FROM app_installs WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("应用记录不存在".into()))?;
    compose::remove(data_dir, &row.name).await?;
    // 卸载时清理安装时放行的防火墙端口
    if let Ok(stored) = serde_json::from_str::<HashMap<String, String>>(&row.params) {
        if stored.get("EXTERNAL_ACCESS").map(|s| s == "true").unwrap_or(false) {
            if let Ok(port) = stored.get("HOST_PORT").map(|s| s.as_str()).unwrap_or("").parse::<u32>() {
                if firewall::detect().await != firewall::Manager::None {
                    let _ = firewall::remove_rule(&DeleteRuleRequest {
                        index: None,
                        port: Some(port),
                        proto: Some("tcp".into()),
                    })
                    .await;
                }
            }
        }
    }
    sqlx::query("DELETE FROM app_installs WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    tracing::info!("卸载应用: {}", row.name);
    Ok(())
}
