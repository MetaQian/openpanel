//! 运行环境接口

use axum::extract::{Path, Query, State};
use axum::Json;

use crate::dto::{RuntimeActionRequest, RuntimeEnv, ModuleRequest, RuntimeSaveRequest};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::runtime;
use crate::state::AppState;

/// GET /api/v1/runtimes
pub async fn list(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Vec<RuntimeEnv>>> {
    Ok(Json(runtime::list(&state.docker, &state.db).await?))
}

/// POST /api/v1/runtimes
pub async fn create(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<RuntimeSaveRequest>,
) -> AppResult<Json<RuntimeEnv>> {
    Ok(Json(runtime::create(&state.docker, &state.db, &req).await?))
}

/// PUT /api/v1/runtimes/{id}
pub async fn update(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<RuntimeSaveRequest>,
) -> AppResult<Json<RuntimeEnv>> {
    Ok(Json(runtime::update(&state.docker, &state.db, id, &req).await?))
}

/// DELETE /api/v1/runtimes/{id}
pub async fn remove(State(state): State<AppState>, _user: AuthUser, Path(id): Path<i64>) -> AppResult<Json<()>> {
    runtime::remove(&state.docker, &state.db, id).await?;
    Ok(Json(()))
}

/// POST /api/v1/runtimes/{id}/action
pub async fn action(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<RuntimeActionRequest>,
) -> AppResult<Json<()>> {
    runtime::action(&state.docker, &state.db, id, &req.action).await?;
    Ok(Json(()))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsQuery {
    #[serde(default = "default_tail")]
    pub tail: String,
}

fn default_tail() -> String {
    "200".into()
}

/// GET /api/v1/runtimes/{id}/logs?tail=200
pub async fn logs(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<LogsQuery>,
) -> AppResult<Json<String>> {
    Ok(Json(runtime::logs(&state.docker, &state.db, id, &q.tail).await?))
}

/// GET /api/v1/runtimes/{id}/modules
pub async fn modules_list(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<Vec<crate::dto::RuntimeModule>>> {
    Ok(Json(runtime::modules_list(&state.db, id).await?))
}

/// POST /api/v1/runtimes/{id}/modules
pub async fn modules_install(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<ModuleRequest>,
) -> AppResult<Json<String>> {
    Ok(Json(runtime::modules_install(&state.db, id, &req.pkg).await?))
}

/// POST /api/v1/runtimes/{id}/modules/uninstall
pub async fn modules_uninstall(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<ModuleRequest>,
) -> AppResult<Json<String>> {
    Ok(Json(runtime::modules_uninstall(&state.db, id, &req.pkg).await?))
}
