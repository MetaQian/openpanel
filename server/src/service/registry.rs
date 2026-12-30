//! 镜像仓库凭证：DB 持久化 + 同步 ~/.docker/config.json（docker CLI 拉取自动使用）

use std::path::PathBuf;

use base64::Engine;
use serde_json::{json, Value};
use sqlx::SqlitePool;

use crate::dto::{RegistryCredential, RegistryUpsertRequest};
use crate::error::{AppError, AppResult};

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<RegistryCredential>> {
    let rows =
        sqlx::query_as::<_, RegistryCredential>(
            "SELECT id, registry, username, password, created_at FROM registry_credentials ORDER BY id",
        )
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// 校验仓库主机格式：可带端口，不含协议与路径
fn valid_registry(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() || s.len() > 253 || s.contains("://") || s.contains('/') {
        return false;
    }
    let host = s.split(':').next().unwrap_or(s);
    !host.is_empty()
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && !host.starts_with('-')
        && !host.ends_with('-')
}

/// 保存凭证并同步 docker config
pub async fn upsert(pool: &SqlitePool, req: &RegistryUpsertRequest) -> AppResult<()> {
    let registry = req.registry.trim();
    let username = req.username.trim();
    if !valid_registry(registry) {
        return Err(AppError::BadRequest(
            "仓库地址格式不合法（主机名[:端口]，不含协议与路径）".into(),
        ));
    }
    if username.is_empty() || req.password.is_empty() {
        return Err(AppError::BadRequest("用户名与密码不能为空".into()));
    }
    sqlx::query(
        "INSERT INTO registry_credentials (registry, username, password) VALUES (?, ?, ?)
         ON CONFLICT(registry) DO UPDATE SET username = excluded.username, password = excluded.password",
    )
    .bind(registry)
    .bind(username)
    .bind(&req.password)
    .execute(pool)
    .await?;
    set_docker_auth(registry, username, &req.password).await?;
    tracing::info!("镜像仓库凭证已保存: {registry}");
    Ok(())
}

pub async fn remove(pool: &SqlitePool, id: i64) -> AppResult<()> {
    let reg: Option<(String,)> = sqlx::query_as("SELECT registry FROM registry_credentials WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let Some((registry,)) = reg else {
        return Err(AppError::BadRequest("凭证不存在".into()));
    };
    sqlx::query("DELETE FROM registry_credentials WHERE id = ?").bind(id).execute(pool).await?;
    remove_docker_auth(&registry).await?;
    Ok(())
}

fn docker_config_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    PathBuf::from(home).join(".docker").join("config.json")
}

async fn read_config() -> Value {
    tokio::fs::read_to_string(docker_config_path())
        .await
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}))
}

async fn write_config(cfg: &Value) -> AppResult<()> {
    let dir = docker_config_path().parent().unwrap().to_path_buf();
    tokio::fs::create_dir_all(&dir).await?;
    let text = serde_json::to_string_pretty(cfg)?;
    tokio::fs::write(docker_config_path(), text).await?;
    use std::os::unix::fs::PermissionsExt;
    let _ = tokio::fs::set_permissions(&docker_config_path(), std::fs::Permissions::from_mode(0o600)).await;
    Ok(())
}

/// 写入/更新单个 auths 条目（不碰 docker 自身登录的其他条目）
async fn set_docker_auth(registry: &str, username: &str, password: &str) -> AppResult<()> {
    let mut cfg = read_config().await;
    if cfg.get("auths").is_none() {
        cfg["auths"] = json!({});
    }
    let auth = base64::engine::general_purpose::STANDARD
        .encode(format!("{}:{}", username, password));
    cfg["auths"][registry] = json!({ "auth": auth });
    write_config(&cfg).await
}

/// 按 registry 删除 auths 条目
async fn remove_docker_auth(registry: &str) -> AppResult<()> {
    let mut cfg = read_config().await;
    if let Some(auths) = cfg["auths"].as_object_mut() {
        auths.remove(registry);
    }
    write_config(&cfg).await
}
