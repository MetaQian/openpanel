use axum::extract::State;
use axum::Json;

use crate::dto::Overview;
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

/// GET /api/v1/dashboard/overview — 系统概览快照
pub async fn overview(
    State(_state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Overview>> {
    Ok(Json(_state.monitor.snapshot().await))
}
