//! 面板自更新接口

use axum::extract::State;
use axum::Json;

use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::update::{self, UpdateState};
use crate::state::AppState;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    #[serde(default)]
    pub version: Option<String>,
}

/// GET /api/v1/system/update/state —— 读取本地持久化的更新状态（不联网）
pub async fn state(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<UpdateState>> {
    Ok(Json(update::load_state(&state.db).await?))
}

/// POST /api/v1/system/update/check —— 联网重检一次并落库
pub async fn check(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<UpdateState>> {
    Ok(Json(update::refresh_state(&state.db).await?))
}

/// POST /api/v1/system/update/run
pub async fn run(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<RunRequest>,
) -> AppResult<Json<String>> {
    let task_id = update::spawn_run(
        state.db.clone(),
        state.config.data_dir.clone(),
        state.config.static_dir.clone(),
        state.tasks.clone(),
        req.version.clone(),
    );
    Ok(Json(task_id))
}
