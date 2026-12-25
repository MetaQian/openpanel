use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;

use crate::error::{AppError, AppResult};
use crate::service::auth::{decode_token, Claims};
use crate::state::AppState;

/// 当前登录用户（从 Authorization: Bearer <token> 解析）
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: i64,
    // username/role 将在后续阶段的权限控制中使用
    #[allow(dead_code)]
    pub username: String,
    #[allow(dead_code)]
    pub role: String,
}

impl AuthUser {
    #[allow(dead_code)]
    pub fn require_admin(&self) -> AppResult<()> {
        if self.role == "admin" {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthenticated)?;

        let claims: Claims = decode_token(&state.jwt_secret, token)?;
        let id: i64 = claims.sub.parse().map_err(|_| AppError::Unauthenticated)?;

        Ok(AuthUser {
            id,
            username: claims.username,
            role: claims.role,
        })
    }
}
