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
