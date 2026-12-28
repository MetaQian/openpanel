use axum::extract::{Path, State};
use axum::Json;

use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::auth;
use crate::state::AppState;

/// GET /api/v1/users —— 用户列表（管理员）
pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<auth::UserProfile>>> {
    user.require_admin()?;
    Ok(Json(auth::list_users(&state.db).await?))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserRequest {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
}

/// POST /api/v1/users —— 创建用户（管理员）
pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateUserRequest>,
) -> AppResult<Json<()>> {
    user.require_admin()?;
    auth::validate_username(&req.username)?;
    auth::validate_password(&req.password)?;
    let role = req.role.as_deref().unwrap_or("user");
    if role != "admin" && role != "user" {
        return Err(AppError::BadRequest("角色仅支持 admin / user".into()));
    }
    auth::create_user(
        &state.db,
        &req.username,
        &req.password,
        req.nickname.as_deref().unwrap_or(""),
        role,
    )
    .await?;
    Ok(Json(()))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserRequest {
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
}

/// PUT /api/v1/users/{id} —— 更新昵称 / 角色（管理员）
pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<UpdateUserRequest>,
) -> AppResult<Json<()>> {
    user.require_admin()?;
    auth::update_user(
        &state.db,
        id,
        req.nickname.as_deref(),
        req.role.as_deref(),
    )
    .await?;
    Ok(Json(()))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordRequest {
    pub password: String,
}

/// POST /api/v1/users/{id}/password —— 重置密码（管理员）
pub async fn reset_password(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<ResetPasswordRequest>,
) -> AppResult<Json<()>> {
    user.require_admin()?;
    auth::reset_password(&state.db, id, &req.password).await?;
    Ok(Json(()))
}

/// DELETE /api/v1/users/{id} —— 删除用户（管理员）
pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    user.require_admin()?;
    auth::delete_user(&state.db, id, user.id).await?;
    Ok(Json(()))
}
