use axum::Json;

use crate::dto::{SshLogin, SshSession, SshStatus};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::ssh;

/// GET /api/v1/ssh/status
pub async fn status(_user: AuthUser) -> AppResult<Json<SshStatus>> {
    Ok(Json(ssh::status().await?))
}

/// GET /api/v1/ssh/sessions
pub async fn sessions(_user: AuthUser) -> AppResult<Json<Vec<SshSession>>> {
    Ok(Json(ssh::sessions().await?))
}

/// GET /api/v1/ssh/logins
pub async fn logins(_user: AuthUser) -> AppResult<Json<Vec<SshLogin>>> {
    Ok(Json(ssh::logins().await?))
}

/// POST /api/v1/ssh/restart
pub async fn restart(_user: AuthUser) -> AppResult<Json<()>> {
    ssh::restart().await?;
    tracing::info!("SSH 服务已重启");
    Ok(Json(()))
}
