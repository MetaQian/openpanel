//! 面板自更新接口

use axum::extract::State;
use axum::Json;

use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::update::{self, UpdateCheck};
use crate::state::AppState;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    #[serde(default)]
    pub version: Option<String>,
}

/// GET /api/v1/system/update/check
pub async fn check(_user: AuthUser) -> AppResult<Json<UpdateCheck>> {
    Ok(Json(update::check().await?))
}

/// POST /api/v1/system/update/run
pub async fn run(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<RunRequest>,
) -> AppResult<Json<String>> {
    let task_id = update::spawn_run(
        state.config.data_dir.clone(),
        state.config.static_dir.clone(),
        state.tasks.clone(),
        req.version.clone(),
    );
    Ok(Json(task_id))
}
