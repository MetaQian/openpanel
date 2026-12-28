use axum::extract::State;
use axum::extract::Query;
use axum::Json;

use crate::dto::{AppInstall, AppInstallRequest, AppMeta, AppUninstallRequest};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::appstore;
use crate::state::AppState;

/// GET /api/v1/apps/catalog
pub async fn catalog(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<AppMeta>>> {
    Ok(Json(
        appstore::catalog(&state.db, state.config.apps_registry_url.as_deref()).await,
    ))
}

/// POST /api/v1/apps/sync —— 打开商店时触发一次同步（另有后台 10 分钟周期同步）
pub async fn sync(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<usize>> {
    let url = state
        .config
        .apps_registry_url
        .clone()
        .ok_or_else(|| AppError::BadRequest("未配置线上应用仓库".into()))?;
    Ok(Json(appstore::sync_catalog(&state.db, &url).await?))
}

#[derive(serde::Deserialize)]
pub struct TemplateQuery {
    pub key: String,
}

/// GET /api/v1/apps/template?key=xxx —— 返回应用的 compose 模板（安装抽屉编辑用）
pub async fn template(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<TemplateQuery>,
) -> AppResult<Json<String>> {
    let (_meta, yaml) =
        appstore::resolve_app(&state.db, &q.key, state.config.apps_registry_url.as_deref()).await?;
    Ok(Json(yaml))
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
