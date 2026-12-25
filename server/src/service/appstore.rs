use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use sqlx::SqlitePool;

use crate::dto::{AppInstall, AppMeta, AppParam};
use crate::error::{AppError, AppResult};
use crate::service::{compose, tasks};


fn all_apps() -> Vec<(AppMeta, &'static str)> {
    vec![
        (
            AppMeta {
                key: "nginx",
                name: "Nginx",
                description: "轻量 Web 服务器 / 静态站点",
                category: "Web",
                params: vec![
                    AppParam { key: "HOST_PORT", label: "主机端口", kind: "text", default: Some("8080".into()), required: true },
                    AppParam { key: "MOUNT_DIR", label: "静态目录", kind: "text", default: Some("/opt/openpanel-data/apps/nginx".into()), required: true },
                ],
            },
            include_str!("../../apps/nginx.yml"),
        ),
        (
            AppMeta {
                key: "redis",
                name: "Redis",
                description: "内存缓存 / 键值数据库",
                category: "数据库",
                params: vec![
                    AppParam { key: "HOST_PORT", label: "主机端口", kind: "text", default: Some("6379".into()), required: true },
                    AppParam { key: "PASSWORD", label: "访问密码", kind: "password", default: None, required: true },
                    AppParam { key: "MOUNT_DIR", label: "数据目录", kind: "text", default: Some("/opt/openpanel-data/apps/redis".into()), required: true },
                ],
            },
            include_str!("../../apps/redis.yml"),
        ),
        (
            AppMeta {
                key: "mysql",
                name: "MySQL",
                description: "关系型数据库 8.0",
                category: "数据库",
                params: vec![
                    AppParam { key: "HOST_PORT", label: "主机端口", kind: "text", default: Some("3306".into()), required: true },
                    AppParam { key: "ROOT_PASSWORD", label: "root 密码", kind: "password", default: None, required: true },
                    AppParam { key: "MOUNT_DIR", label: "数据目录", kind: "text", default: Some("/opt/openpanel-data/apps/mysql".into()), required: true },
                ],
            },
            include_str!("../../apps/mysql.yml"),
        ),
        (
            AppMeta {
                key: "postgres",
                name: "PostgreSQL",
                description: "关系型数据库 16",
                category: "数据库",
                params: vec![
                    AppParam { key: "HOST_PORT", label: "主机端口", kind: "text", default: Some("5432".into()), required: true },
                    AppParam { key: "POSTGRES_PASSWORD", label: "密码", kind: "password", default: None, required: true },
                    AppParam { key: "MOUNT_DIR", label: "数据目录", kind: "text", default: Some("/opt/openpanel-data/apps/postgres".into()), required: true },
                ],
            },
            include_str!("../../apps/postgres.yml"),
        ),
        (
            AppMeta {
                key: "portainer",
                name: "Portainer",
                description: "容器管理 Web UI",
                category: "工具",
                params: vec![AppParam { key: "HOST_PORT", label: "主机端口", kind: "text", default: Some("9443".into()), required: true }],
            },
            include_str!("../../apps/portainer.yml"),
        ),
        (
            AppMeta {
                key: "uptime-kuma",
                name: "Uptime Kuma",
                description: "服务可用性监控",
                category: "工具",
                params: vec![
                    AppParam { key: "HOST_PORT", label: "主机端口", kind: "text", default: Some("3001".into()), required: true },
                    AppParam { key: "MOUNT_DIR", label: "数据目录", kind: "text", default: Some("/opt/openpanel-data/apps/uptime-kuma".into()), required: true },
                ],
            },
            include_str!("../../apps/uptime-kuma.yml"),
        ),
    ]
}

pub fn catalog() -> Vec<AppMeta> {
    all_apps().into_iter().map(|(m, _)| m).collect()
}

/// 渲染 YAML：${KEY} 替换为参数值（缺省回落到默认值）
fn render(yaml: &str, params: &HashMap<String, String>, meta: &AppMeta) -> AppResult<String> {
    let mut out = yaml.to_string();
    for param in &meta.params {
        let value = params
            .get(param.key)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .or_else(|| param.default.clone())
            .ok_or_else(|| AppError::BadRequest(format!("缺少必填参数: {}", param.label)))?;
        out = out.replace(&format!("${{{}}}", param.key), &value);
    }
    if out.contains("${") {
        return Err(AppError::BadRequest("模板存在未填充的参数".into()));
    }
    Ok(out)
}

pub async fn installed(pool: &SqlitePool) -> AppResult<Vec<AppInstall>> {
    let rows = sqlx::query_as::<_, AppInstall>(
        "SELECT id, app_key, name, created_at FROM app_installs ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// 安装应用：渲染 compose 文件 + 落库 + 异步 up，返回任务 id
pub async fn install(
    pool: &SqlitePool,
    data_dir: &Path,
    tasks: &Arc<tasks::TaskStore>,
    req: &crate::dto::AppInstallRequest,
) -> AppResult<String> {
    let (meta, yaml) = all_apps()
        .into_iter()
        .find(|(m, _)| m.key == req.key)
        .ok_or_else(|| AppError::BadRequest(format!("未知应用: {}", req.key)))?;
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

    let yaml = render(yaml, &req.params, &meta)?;
    compose::save_file(data_dir, name, &yaml).await?;
    sqlx::query("INSERT INTO app_installs (app_key, name, params) VALUES (?, ?, ?)")
        .bind(&req.key)
        .bind(name)
        .bind(serde_json::to_string(&req.params).unwrap_or_default())
        .execute(pool)
        .await?;

    let task_id = compose::action(data_dir, tasks, name, "up")?;
    tracing::info!("安装应用: {} ({})", meta.name, name);
    Ok(task_id)
}

/// 卸载应用：down + 删除编排目录 + 删除记录
pub async fn uninstall(pool: &SqlitePool, data_dir: &Path, id: i64) -> AppResult<()> {
    let row = sqlx::query_as::<_, AppInstall>(
        "SELECT id, app_key, name, created_at FROM app_installs WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("应用记录不存在".into()))?;
    compose::remove(data_dir, &row.name).await?;
    sqlx::query("DELETE FROM app_installs WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    tracing::info!("卸载应用: {}", row.name);
    Ok(())
}
