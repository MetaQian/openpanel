use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};

/// JWT 载荷
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// 用户 ID
    pub sub: String,
    pub username: String,
    pub role: String,
    pub iat: u64,
    pub exp: u64,
}

/// 用户行记录
#[derive(Debug, sqlx::FromRow)]
pub struct UserRow {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub nickname: String,
    pub role: String,
}

/// argon2id 密码哈希
pub fn hash_password(password: &str) -> AppResult<String> {
    let mut salt = [0u8; 16];
    rand::rng().fill_bytes(&mut salt);
    let hash = Argon2::default()
        .hash_password_with_salt(password.as_bytes(), &salt)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("密码哈希失败: {e}")))?;
    Ok(hash.to_string())
}

/// 校验密码
pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    match PasswordHash::new(stored_hash) {
        Ok(hash) => Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok(),
        Err(_) => false,
    }
}

pub fn validate_username(username: &str) -> AppResult<()> {
    let ok = username.len() >= 3
        && username.len() <= 32
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok {
        Ok(())
    } else {
        Err(AppError::BadRequest(
            "用户名需为 3-32 位字母、数字、下划线或连字符".into(),
        ))
    }
}

pub fn validate_password(password: &str) -> AppResult<()> {
    let ok = password.len() >= 8
        && password.len() <= 64
        && password.chars().any(|c| c.is_ascii_alphabetic())
        && password.chars().any(|c| c.is_ascii_digit());
    if ok {
        Ok(())
    } else {
        Err(AppError::BadRequest(
            "密码需为 8-64 位，且至少包含一个字母和一个数字".into(),
        ))
    }
}

pub async fn user_count(pool: &SqlitePool) -> AppResult<i64> {
    let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;
    Ok(row.0)
}

pub async fn find_user_by_username(pool: &SqlitePool, username: &str) -> AppResult<Option<UserRow>> {
    let user = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, password_hash, nickname, role FROM users WHERE username = ?",
    )
    .bind(username)
    .fetch_optional(pool)
    .await?;
    Ok(user)
}

pub async fn find_user_by_id(pool: &SqlitePool, id: i64) -> AppResult<Option<UserRow>> {
    let user = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, password_hash, nickname, role FROM users WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(user)
}

pub async fn create_user(
    pool: &SqlitePool,
    username: &str,
    password: &str,
    nickname: &str,
    role: &str,
) -> AppResult<UserRow> {
    let hash = hash_password(password)?;
    sqlx::query("INSERT INTO users (username, password_hash, nickname, role) VALUES (?, ?, ?, ?)")
        .bind(username)
        .bind(&hash)
        .bind(nickname)
        .bind(role)
        .execute(pool)
        .await?;

    find_user_by_username(pool, username)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("创建用户后查询失败")))
}

/// 签发 JWT
pub fn issue_token(secret: &str, user: &UserRow, ttl_hours: u64) -> AppResult<String> {
    let now = Utc::now();
    let claims = Claims {
        sub: user.id.to_string(),
        username: user.username.clone(),
        role: user.role.clone(),
        iat: now.timestamp() as u64,
        exp: (now + chrono::Duration::hours(ttl_hours.max(1) as i64)).timestamp() as u64,
    };
    let encoding_key = EncodingKey::from_secret(secret.as_bytes())
        .map_err(|e| AppError::Internal(anyhow::anyhow!("JWT 密钥无效: {e}")))?;
    encode(&Header::default(), &claims, &encoding_key)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("签发令牌失败: {e}")))
}

/// 校验并解析 JWT
pub fn decode_token(secret: &str, token: &str) -> AppResult<Claims> {
    let decoding_key = DecodingKey::from_secret(secret.as_bytes())
        .map_err(|_| AppError::Unauthenticated)?;
    let data = decode::<Claims>(token, &decoding_key, &Validation::default())
        .map_err(|_| AppError::Unauthenticated)?;
    Ok(data.claims)
}

/// 用户档案（不含密码哈希）
#[derive(sqlx::FromRow, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub id: i64,
    pub username: String,
    pub nickname: String,
    pub role: String,
    pub status: String,
    pub created_at: String,
}

pub async fn list_users(pool: &SqlitePool) -> AppResult<Vec<UserProfile>> {
    Ok(sqlx::query_as(
        "SELECT id, username, nickname, role, status, created_at FROM users ORDER BY id",
    )
    .fetch_all(pool)
    .await?)
}

/// 修改自己的密码（校验原密码）
pub async fn change_password(
    pool: &SqlitePool,
    user_id: i64,
    old: &str,
    new: &str,
) -> AppResult<()> {
    validate_password(new)?;
    let row = find_user_by_id(pool, user_id)
        .await?
        .ok_or_else(|| AppError::BadRequest("用户不存在".into()))?;
    if !verify_password(old, &row.password_hash) {
        return Err(AppError::BadRequest("原密码错误".into()));
    }
    let hash = hash_password(new)?;
    sqlx::query("UPDATE users SET password_hash = ?, updated_at = datetime('now') WHERE id = ?")
        .bind(&hash)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// 管理员重置指定用户密码
pub async fn reset_password(pool: &SqlitePool, user_id: i64, new: &str) -> AppResult<()> {
    validate_password(new)?;
    let hash = hash_password(new)?;
    let res =
        sqlx::query("UPDATE users SET password_hash = ?, updated_at = datetime('now') WHERE id = ?")
            .bind(&hash)
            .bind(user_id)
            .execute(pool)
            .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::BadRequest("用户不存在".into()));
    }
    Ok(())
}

/// 更新昵称 / 角色
pub async fn update_user(
    pool: &SqlitePool,
    user_id: i64,
    nickname: Option<&str>,
    role: Option<&str>,
) -> AppResult<()> {
    if let Some(r) = role {
        if r != "admin" && r != "user" {
            return Err(AppError::BadRequest("角色仅支持 admin / user".into()));
        }
    }
    let row = find_user_by_id(pool, user_id)
        .await?
        .ok_or_else(|| AppError::BadRequest("用户不存在".into()))?;
    let nickname = nickname.unwrap_or(&row.nickname).to_string();
    let role = role.unwrap_or(&row.role).to_string();
    sqlx::query("UPDATE users SET nickname = ?, role = ?, updated_at = datetime('now') WHERE id = ?")
        .bind(nickname)
        .bind(role)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// 删除用户（不能删自己；至少保留一个管理员）
pub async fn delete_user(pool: &SqlitePool, user_id: i64, actor_id: i64) -> AppResult<()> {
    if user_id == actor_id {
        return Err(AppError::BadRequest("不能删除当前登录账号".into()));
    }
    let row = find_user_by_id(pool, user_id)
        .await?
        .ok_or_else(|| AppError::BadRequest("用户不存在".into()))?;
    if row.role == "admin" {
        let admins = sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM users WHERE role = 'admin'")
            .fetch_one(pool)
            .await?;
        if admins.0 <= 1 {
            return Err(AppError::BadRequest("至少保留一个管理员账号".into()));
        }
    }
    sqlx::query("DELETE FROM users WHERE id = ?")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}
