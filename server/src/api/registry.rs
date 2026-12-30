//! 镜像仓库凭证接口

use axum::extract::{Path, State};
use axum::Json;

use crate::dto::{RegistryCredential, RegistryUpsertRequest};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::registry;
use crate::state::AppState;

/// GET /api/v1/registries
pub async fn list(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Vec<RegistryCredential>>> {
    Ok(Json(registry::list(&state.db).await?))
}

/// POST /api/v1/registries —— 新增或按仓库地址更新
pub async fn upsert(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<RegistryUpsertRequest>,
) -> AppResult<Json<()>> {
    registry::upsert(&state.db, &req).await?;
    Ok(Json(()))
}

/// DELETE /api/v1/registries/{id}
pub async fn remove(State(state): State<AppState>, _user: AuthUser, Path(id): Path<i64>) -> AppResult<Json<()>> {
    registry::remove(&state.db, id).await?;
    Ok(Json(()))
}
