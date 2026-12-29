use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use sqlx::SqlitePool;

use crate::dto::{
    AddRuleRequest, AppInstall, AppInstallRequest, AppMeta, AppParam, DeleteRuleRequest,
};
use crate::error::{AppError, AppResult};
use crate::service::{compose, firewall, process, tasks};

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
                category: "监控".into(),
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

/// 读取运行时设置（DB 持久化）
pub async fn get_setting(pool: &SqlitePool, key: &str) -> Option<String> {
    sqlx::query_as::<_, (String,)>("SELECT value FROM app_settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .map(|(v,)| v)
}

/// 写入运行时设置
pub async fn set_setting(pool: &SqlitePool, key: &str, value: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO app_settings (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value,
         updated_at = datetime('now')",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

const KEY_REGISTRY_URL: &str = "apps_registry_url";

/// 线上仓库生效地址：DB 设置（空串表示禁用远程）> 环境变量 > None
pub async fn resolve_registry_url(
    pool: &SqlitePool,
    env_url: Option<&str>,
) -> Option<String> {
    if let Some(v) = get_setting(pool, KEY_REGISTRY_URL).await {
        let t = v.trim();
        return if t.is_empty() { None } else { Some(t.to_string()) };
    }
    env_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

// ---------------------------------------------------------------------------
// 线上仓库（Cloudflare Worker）：同步到本地 SQLite 持久化，商店读本地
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
    /// 线上仓库的多版本列表（Docker Hub tag 合并后的结果）
    #[serde(default)]
    versions: Option<Vec<String>>,
}

#[derive(Debug, serde::Deserialize)]
struct RemoteCatalog {
    #[serde(default)]
    apps: Vec<RemoteApp>,
    /// 线上仓库的分类列表（顺序即导航栏顺序）；旧版仓库可能没有该字段
    #[serde(default)]
    categories: Option<Vec<String>>,
}

/// 线上仓库缺失分类时的兜底列表（与商店子导航一致）
pub const DEFAULT_CATEGORIES: [&str; 4] = ["数据库", "Web", "监控", "工具"];

/// 整理待持久化的分类：优先线上列表，缺失时用默认列表，最后补上应用引用但未列出的分类
fn merged_categories(remote: Option<&[String]>, apps: &[RemoteApp]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |name: &str, out: &mut Vec<String>| {
        let name = name.trim();
        if !name.is_empty() && !out.iter().any(|c| c == name) {
            out.push(name.to_string());
        }
    };
    match remote {
        Some(list) if !list.is_empty() => {
            for c in list {
                push(c, &mut out);
            }
        }
        _ => {
            for c in DEFAULT_CATEGORIES {
                push(c, &mut out);
            }
        }
    }
    for app in apps {
        push(&app.category, &mut out);
    }
    out
}

/// 分类持久化（事务内全量替换，sort 即顺序）
async fn persist_categories(pool: &SqlitePool, categories: &[String]) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM app_categories").execute(&mut *tx).await?;
    for (i, name) in categories.iter().enumerate() {
        sqlx::query("INSERT INTO app_categories (name, sort) VALUES (?, ?)")
            .bind(name)
            .bind(i as i64)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// 本地持久化的分类列表；从未同步过或为空时返回默认列表
pub async fn categories(pool: &SqlitePool) -> Vec<String> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT name FROM app_categories ORDER BY sort, name")
            .fetch_all(pool)
            .await
            .unwrap_or_default();
    if rows.is_empty() {
        return DEFAULT_CATEGORIES.iter().map(|s| s.to_string()).collect();
    }
    rows.into_iter().map(|(n,)| n).collect()
}

/// 拉取远程目录（无缓存：同步写库、读取走库）
async fn fetch_remote(url: &str) -> Option<(Vec<RemoteApp>, Option<Vec<String>>)> {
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
    Some((catalog.apps, catalog.categories))
}

/// 同步远程目录到本地库（事务内全量替换）
pub async fn sync_catalog(pool: &SqlitePool, url: &str) -> AppResult<usize> {
    let (apps, remote_categories) = fetch_remote(url).await.ok_or_else(|| {
        AppError::Internal(anyhow::anyhow!("无法获取线上应用仓库: {url}"))
    })?;
    let categories = merged_categories(remote_categories.as_deref(), &apps);
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM apps_remote")
        .execute(&mut *tx)
        .await?;
    for app in &apps {
        let versions = app.versions.clone().unwrap_or_default();
        sqlx::query(
            "INSERT INTO apps_remote (key, name, description, category, params, versions, compose)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&app.key)
        .bind(&app.name)
        .bind(&app.description)
        .bind(&app.category)
        .bind(serde_json::to_string(&app.params).unwrap_or_else(|_| "[]".into()))
        .bind(serde_json::to_string(&versions).unwrap_or_else(|_| "[]".into()))
        .bind(&app.compose)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    persist_categories(pool, &categories).await?;
    tracing::info!("线上应用仓库已同步: {} 个应用", apps.len());
    Ok(apps.len())
}

#[derive(sqlx::FromRow)]
struct RemoteRow {
    key: String,
    name: String,
    description: String,
    category: String,
    params: String,
    versions: String,
    compose: String,
}

fn row_to_meta(row: &RemoteRow) -> AppMeta {
    let mut params: Vec<AppParam> = serde_json::from_str(&row.params).unwrap_or_else(|_| Vec::new());
    let versions: Vec<String> = serde_json::from_str(&row.versions).unwrap_or_default();
    // 远程版本列表优先作为 IMAGE_VERSION 的选项，让安装抽屉能选到完整版本
    if !versions.is_empty() {
        for p in params.iter_mut() {
            if p.key == "IMAGE_VERSION" {
                p.options = versions.clone();
                let has_default = p
                    .default
                    .as_deref()
                    .map(|d| versions.iter().any(|v| v == d))
                    .unwrap_or(false);
                if !has_default {
                    p.default = versions.first().cloned();
                }
            }
        }
    }
    AppMeta {
        key: row.key.clone(),
        name: row.name.clone(),
        description: row.description.clone(),
        category: row.category.clone(),
        params,
    }
}

/// 本地库中的应用；从未同步过返回 None
async fn local_apps(pool: &SqlitePool) -> Option<Vec<AppMeta>> {
    let rows = sqlx::query_as::<_, RemoteRow>(
        "SELECT key, name, description, category, params, versions, compose FROM apps_remote ORDER BY key",
    )
        .fetch_all(pool)
        .await
        .ok()?;
    if rows.is_empty() {
        return None;
    }
    Some(rows.iter().map(row_to_meta).collect())
}

async fn find_local_row(pool: &SqlitePool, key: &str) -> AppResult<Option<RemoteRow>> {
    let row = sqlx::query_as::<_, RemoteRow>(
        "SELECT key, name, description, category, params, versions, compose FROM apps_remote WHERE key = ?",
    )
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

/// 应用目录：本地库优先；为空时尝试同步一次；失败回落内置模板
pub async fn catalog(pool: &SqlitePool, registry_url: Option<&str>) -> Vec<AppMeta> {
    if let Some(apps) = local_apps(pool).await {
        return apps;
    }
    if let Some(url) = registry_url {
        if sync_catalog(pool, url).await.is_ok() {
            if let Some(apps) = local_apps(pool).await {
                return apps;
            }
        }
        tracing::warn!("线上应用仓库不可用，回落内置模板");
    }
    all_apps().into_iter().map(|(m, _)| m).collect()
}

/// 解析应用模板：本地库优先；查不到再同步一次重试；最后回落内置
pub async fn resolve_app(
    pool: &SqlitePool,
    key: &str,
    registry_url: Option<&str>,
) -> AppResult<(AppMeta, String)> {
    if let Some(row) = find_local_row(pool, key).await? {
        let compose = row.compose.clone();
        return Ok((row_to_meta(&row), compose));
    }
    if let Some(url) = registry_url {
        let _ = sync_catalog(pool, url).await;
        if let Some(row) = find_local_row(pool, key).await? {
            let compose = row.compose.clone();
            return Ok((row_to_meta(&row), compose));
        }
    }
    all_apps()
        .into_iter()
        .find(|(m, _)| m.key == key)
        .map(|(m, y)| (m, y.to_string()))
        .ok_or_else(|| AppError::BadRequest(format!("未知应用: {key}")))
}

/// 后台周期同步（每 10 分钟）；未配置线上仓库则不启动
pub fn spawn_sync(pool: SqlitePool, registry_url: Option<String>) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(600));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            // 每轮重新解析：设置页改地址后立即生效，无需重启
            let Some(url) = resolve_registry_url(&pool, registry_url.as_deref()).await else {
                continue;
            };
            if let Err(e) = sync_catalog(&pool, &url).await {
                tracing::warn!("周期同步线上应用仓库失败: {e}");
            }
        }
    });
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
    #[derive(sqlx::FromRow)]
    struct Row {
        id: i64,
        app_key: String,
        name: String,
        created_at: String,
        params: String,
    }
    let rows = sqlx::query_as::<_, Row>(
        "SELECT id, app_key, name, created_at, params FROM app_installs ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let params: std::collections::HashMap<String, String> =
                serde_json::from_str(&r.params).unwrap_or_default();
            AppInstall {
                id: r.id,
                app_key: r.app_key,
                name: r.name,
                created_at: r.created_at,
                version: params.get("IMAGE_VERSION").cloned(),
                host_port: params.get("HOST_PORT").and_then(|s| s.parse().ok()),
                external_access: params
                    .get("EXTERNAL_ACCESS")
                    .map(|s| s == "true")
                    .unwrap_or(false),
            }
        })
        .collect())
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
    let (meta, yaml) = resolve_app(pool, &req.key, registry_url).await?;
    // 安装抽屉里编辑过 compose 时以用户版本为准（占位符校验仍走 build_env）
    let yaml = match req.compose_override.as_deref() {
        Some(c) if !c.trim().is_empty() => c.to_string(),
        _ => yaml,
    };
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
    // 启动前端口预检：按实际绑定地址判定（外部访问=0.0.0.0，否则=127.0.0.1）
    if let Some(port) = env.get("HOST_PORT").and_then(|v| v.parse::<u16>().ok()) {
        // 80/443 为网站功能保留端口，应用一律不得占用（无论网站是否已建）
        if port == 80 || port == 443 {
            return Err(AppError::BadRequest(format!(
                "端口 {port} 为网站功能保留端口，应用不可占用"
            )));
        }
        let bind = if req.external_access {
            "0.0.0.0"
        } else {
            "127.0.0.1"
        };
        if let Some(holder) = process::port_conflict(port, bind) {
            let who = holder
                .process
                .map(|p| format!("，占用进程: {p}"))
                .unwrap_or_default();
            return Err(AppError::BadRequest(format!(
                "端口 {port}（绑定 {bind}）已被占用{who}，请更换主机端口"
            )));
        }
    }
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
            stored.insert("CPU_LIMIT".to_string(), req.cpu_limit.to_string());
            stored.insert("MEM_LIMIT_MB".to_string(), req.mem_limit_mb.to_string());
            stored.insert("PULL_IMAGE".to_string(), req.pull_image.to_string());
            serde_json::to_string(&stored).unwrap_or_default()
        })
        .execute(pool)
        .await?;

    let opts = compose::ActionOpts {
        pull: req.pull_image,
        cpu_limit: req.cpu_limit,
        mem_limit_mb: req.mem_limit_mb,
    };
    let task_id = compose::action(data_dir, tasks, name, "up", opts)?;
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
