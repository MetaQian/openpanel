use axum::extract::{Query, State};
use axum::Json;

use crate::dto::{KillRequest, ProcessListQuery, ProcessListResponse, PortsResponse};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::process;
use crate::state::AppState;

/// GET /api/v1/process/list
pub async fn list(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<ProcessListQuery>,
) -> AppResult<Json<ProcessListResponse>> {
    let page_size = q.page_size.clamp(1, 500);
    let query = ProcessListQuery { page_size, ..q };
    let service = state.process.clone();
    let result = tokio::task::spawn_blocking(move || service.list(&query))
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("进程列表任务失败: {e}")))?;
    Ok(Json(result?))
}

/// POST /api/v1/process/kill
pub async fn kill(_user: AuthUser, Json(req): Json<KillRequest>) -> AppResult<Json<()>> {
    process::kill(req.pid, req.force)?;
    tracing::info!(pid = req.pid, force = req.force, "结束进程");
    Ok(Json(()))
}

/// GET /api/v1/process/ports
pub async fn ports(_user: AuthUser) -> AppResult<Json<PortsResponse>> {
    let response = tokio::task::spawn_blocking(process::list_ports)
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("端口探测任务失败: {e}")))?;
    Ok(Json(response))
}
