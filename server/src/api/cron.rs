use axum::extract::{Path, State};
use axum::Json;

use crate::dto::{
    CronExecution, CronJob, CronJobCreateRequest, CronJobUpdateRequest, CronToggleRequest,
};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::cron;
use crate::state::AppState;

/// GET /api/v1/cron/jobs
pub async fn list(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Vec<CronJob>>> {
    Ok(Json(cron::list_jobs(&state.db).await?))
}

/// POST /api/v1/cron/jobs
pub async fn create(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<CronJobCreateRequest>,
) -> AppResult<Json<CronJob>> {
    Ok(Json(cron::create_job(&state.db, &req).await?))
}

/// PUT /api/v1/cron/jobs/{id}
pub async fn update(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<CronJobUpdateRequest>,
) -> AppResult<Json<CronJob>> {
    Ok(Json(cron::update_job(&state.db, id, &req).await?))
}

/// DELETE /api/v1/cron/jobs/{id}
pub async fn remove(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    cron::delete_job(&state.db, id).await?;
    Ok(Json(()))
}

/// POST /api/v1/cron/jobs/{id}/toggle
pub async fn toggle(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<CronToggleRequest>,
) -> AppResult<Json<()>> {
    cron::set_enabled(&state.db, id, req.enabled).await?;
    Ok(Json(()))
}

/// POST /api/v1/cron/jobs/{id}/run
pub async fn run(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<i64>> {
    Ok(Json(cron::run_now(&state.db, id).await?))
}

/// GET /api/v1/cron/jobs/{id}/executions
pub async fn executions(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Vec<CronExecution>>> {
    Ok(Json(cron::list_executions(&state.db, id, 50).await?))
}

/// GET /api/v1/cron/executions/{id}
pub async fn execution_detail(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<CronExecution>> {
    Ok(Json(cron::get_execution(&state.db, id).await?))
}
