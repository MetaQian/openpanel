use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;

use crate::dto::{AuthResponse, LoginRequest, SetupRequest, SetupStatus, UserInfo};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::auth::{self, UserRow};
use crate::state::AppState;

/// GET /api/v1/auth/status — 是否需要初始化
pub async fn status(State(state): State<AppState>) -> AppResult<Json<SetupStatus>> {
    let count = auth::user_count(&state.db).await?;
    Ok(Json(SetupStatus { need_setup: count == 0 }))
}

/// POST /api/v1/auth/setup — 首次初始化（创建管理员并直接登录）
pub async fn setup(
    State(state): State<AppState>,
    Json(req): Json<SetupRequest>,
) -> AppResult<Json<AuthResponse>> {
    auth::validate_username(&req.username)?;
    auth::validate_password(&req.password)?;

    if auth::user_count(&state.db).await? > 0 {
        return Err(AppError::AlreadyInit);
    }

    let nickname = req.nickname.unwrap_or_default();
    let user = auth::create_user(&state.db, &req.username, &req.password, &nickname, "admin").await?;
    tracing::info!("面板初始化完成，管理员: {}", user.username);

    Ok(Json(build_auth_response(
        &state,
        user,
    )?))
}

/// POST /api/v1/auth/login — 登录
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> AppResult<Json<AuthResponse>> {
    let Some(user) = auth::find_user_by_username(&state.db, &req.username).await? else {
        // 不泄露用户是否存在
        return Err(AppError::InvalidCredentials);
    };
    if !auth::verify_password(&req.password, &user.password_hash) {
        return Err(AppError::InvalidCredentials);
    }
    Ok(Json(build_auth_response(&state, user)?))
}

/// GET /api/v1/auth/profile — 当前用户信息
pub async fn profile(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<UserInfo>> {
    let row = auth::find_user_by_id(&state.db, user.id)
        .await?
        .ok_or(AppError::Unauthenticated)?;
    Ok(Json(UserInfo {
        id: row.id,
        username: row.username,
        nickname: row.nickname,
        role: row.role,
    }))
}

/// POST /api/v1/auth/logout — 登出（JWT 无状态，客户端丢弃令牌即可；
/// 后续版本可引入令牌黑名单实现服务端失效）
pub async fn logout(_user: AuthUser) -> AppResult<StatusCode> {
    Ok(StatusCode::NO_CONTENT)
}

fn build_auth_response(state: &AppState, user: UserRow) -> AppResult<AuthResponse> {
    let ttl_hours = state.config.session_ttl_hours;
    let token = auth::issue_token(&state.jwt_secret, &user, ttl_hours)?;
    Ok(AuthResponse {
        token,
        token_type: "Bearer".into(),
        expires_in: ttl_hours.saturating_mul(3600),
        user: UserInfo {
            id: user.id,
            username: user.username,
            nickname: user.nickname,
            role: user.role,
        },
    })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
    pub old_password: String,
    pub new_password: String,
}

/// POST /api/v1/auth/password — 修改自己的密码
pub async fn change_password(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<ChangePasswordRequest>,
) -> AppResult<Json<()>> {
    auth::change_password(&state.db, user.id, &req.old_password, &req.new_password).await?;
    Ok(Json(()))
}
