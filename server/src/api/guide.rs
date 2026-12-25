use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;

use crate::dto::{GuideInfo, GuideInstallRequest, GuideQuery, TaskIdDto};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::guide;
use crate::service::tasks::TaskState;
use crate::state::AppState;

/// GET /api/v1/guide?module=docker|firewall
pub async fn info(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<GuideQuery>,
) -> AppResult<Json<GuideInfo>> {
    Ok(Json(guide::guide(&q.module, &state.docker).await?))
}

/// POST /api/v1/guide/install
pub async fn install(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<GuideInstallRequest>,
) -> AppResult<Json<TaskIdDto>> {
    // 已就绪时拒绝重复安装
    if req.module == "docker" && state.docker.status().await?.available {
        return Err(AppError::BadRequest("Docker 已就绪，无需安装".into()));
    }
    let task_id = guide::install(&req.module, state.tasks.clone())?;
    Ok(Json(TaskIdDto { task_id }))
}

/// GET /api/v1/tasks/{id}
pub async fn task(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<(StatusCode, Json<TaskState>)> {
    match state.tasks.get(&id) {
        Some(task) => Ok((StatusCode::OK, Json(task))),
        None => Err(AppError::NotFound),
    }
}
