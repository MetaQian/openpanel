use axum::extract::State;
use axum::Json;

use crate::dto::{AppInstall, AppInstallRequest, AppMeta, AppUninstallRequest};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::appstore;
use crate::state::AppState;

/// GET /api/v1/apps/catalog
pub async fn catalog(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<AppMeta>>> {
    Ok(Json(
        appstore::catalog(state.config.apps_registry_url.as_deref()).await,
    ))
}

/// GET /api/v1/apps/installed
pub async fn installed(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<AppInstall>>> {
    Ok(Json(appstore::installed(&state.db).await?))
}

/// POST /api/v1/apps/install
pub async fn install(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<AppInstallRequest>,
) -> AppResult<Json<String>> {
    let task_id = appstore::install(
        &state.db,
        &state.config.data_dir,
        &state.tasks,
        &req,
        state.config.apps_registry_url.as_deref(),
    )
    .await?;
    Ok(Json(task_id))
}

/// POST /api/v1/apps/uninstall
pub async fn uninstall(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<AppUninstallRequest>,
) -> AppResult<Json<()>> {
    appstore::uninstall(&state.db, &state.config.data_dir, req.id).await?;
    Ok(Json(()))
}
