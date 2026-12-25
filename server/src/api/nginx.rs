use axum::extract::{Path, State};
use axum::Json;

use crate::dto::{NginxStatus, Website, WebsiteCreateRequest};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::nginx;
use crate::state::AppState;

/// GET /api/v1/nginx/status
pub async fn status(_user: AuthUser) -> AppResult<Json<NginxStatus>> {
    Ok(Json(nginx::status().await?))
}

/// GET /api/v1/nginx/sites
pub async fn list_sites(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<Website>>> {
    Ok(Json(nginx::list_sites(&state.db).await?))
}

/// POST /api/v1/nginx/sites
pub async fn create_site(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<WebsiteCreateRequest>,
) -> AppResult<Json<Website>> {
    Ok(Json(
        nginx::create_site(&state.db, &state.config.data_dir, &req).await?,
    ))
}

/// DELETE /api/v1/nginx/sites/{id}
pub async fn delete_site(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    nginx::delete_site(&state.db, id).await?;
    Ok(Json(()))
}
