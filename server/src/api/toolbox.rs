use axum::extract::State;
use axum::Json;

use crate::dto::{
    CacheCleanRequest, CacheCleanResult, CachePreview, HostEntry, HostsAddRequest,
    HostsDeleteRequest,
};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::toolbox;
use crate::state::AppState;

/// GET /api/v1/toolbox/cache
pub async fn cache_preview(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<CachePreview>> {
    Ok(Json(CachePreview {
        items: toolbox::cache_preview(&state.db, &state.config.data_dir).await?,
    }))
}

/// POST /api/v1/toolbox/cache/clean
pub async fn cache_clean(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<CacheCleanRequest>,
) -> AppResult<Json<CacheCleanResult>> {
    let result = toolbox::cache_clean(&state.db, &state.config.data_dir, &req.targets).await?;
    tracing::info!(cleaned = ?result.cleaned, "工具箱缓存清理");
    Ok(Json(result))
}

/// GET /api/v1/toolbox/hosts
pub async fn hosts_list(_user: AuthUser) -> AppResult<Json<Vec<HostEntry>>> {
    Ok(Json(toolbox::hosts_list().await?))
}

/// POST /api/v1/toolbox/hosts
pub async fn hosts_add(_user: AuthUser, Json(req): Json<HostsAddRequest>) -> AppResult<Json<()>> {
    toolbox::hosts_add(&req.ip, &req.hostnames).await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/hosts/delete
pub async fn hosts_delete(
    _user: AuthUser,
    Json(req): Json<HostsDeleteRequest>,
) -> AppResult<Json<()>> {
    toolbox::hosts_remove(req.index).await?;
    Ok(Json(()))
}
