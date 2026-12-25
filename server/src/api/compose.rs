use axum::extract::{Path, Query, State};
use axum::Json;

use crate::dto::{ComposeActionRequest, ComposeProject, ComposeSaveRequest};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::compose;
use crate::state::AppState;

/// GET /api/v1/compose/projects
pub async fn list(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<ComposeProject>>> {
    Ok(Json(compose::list(&state.config.data_dir).await?))
}

/// POST /api/v1/compose/projects — 创建/覆盖保存
pub async fn save(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<ComposeSaveRequest>,
) -> AppResult<Json<()>> {
    compose::save_file(&state.config.data_dir, &req.name, &req.content).await?;
    tracing::info!("保存编排项目: {}", req.name);
    Ok(Json(()))
}

/// GET /api/v1/compose/projects/{name}/file
pub async fn read_file(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
) -> AppResult<Json<String>> {
    Ok(Json(compose::read_file(&state.config.data_dir, &name).await?))
}

/// POST /api/v1/compose/projects/{name}/file — 更新内容
pub async fn update_file(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
    Json(req): Json<ComposeSaveRequest>,
) -> AppResult<Json<()>> {
    compose::save_file(&state.config.data_dir, &name, &req.content).await?;
    Ok(Json(()))
}

/// POST /api/v1/compose/projects/{name}/validate — 仅校验不落盘
pub async fn validate(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
    Json(req): Json<ComposeSaveRequest>,
) -> AppResult<Json<()>> {
    compose::validate_content(&state.config.data_dir, &name, &req.content).await?;
    Ok(Json(()))
}

/// GET /api/v1/compose/projects/{name}/env — 读取 .env
pub async fn get_env(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
) -> AppResult<Json<String>> {
    Ok(Json(compose::read_env(&state.config.data_dir, &name).await?))
}

/// POST /api/v1/compose/projects/{name}/env — 写入 .env
pub async fn put_env(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
    Json(req): Json<ComposeSaveRequest>,
) -> AppResult<Json<()>> {
    compose::write_env(&state.config.data_dir, &name, &req.content).await?;
    Ok(Json(()))
}

/// POST /api/v1/compose/projects/{name}/action
pub async fn action(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
    Json(req): Json<ComposeActionRequest>,
) -> AppResult<Json<crate::dto::TaskIdDto>> {
    let task_id =
        compose::action(&state.config.data_dir, &state.tasks, &name, &req.action)?;
    Ok(Json(crate::dto::TaskIdDto { task_id }))
}

/// GET /api/v1/compose/projects/{name}/logs
pub async fn logs(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> AppResult<Json<String>> {
    let tail = q.get("tail").map(String::as_str).unwrap_or("100");
    Ok(Json(compose::logs(&state.config.data_dir, &name, tail).await?))
}

/// DELETE /api/v1/compose/projects/{name}
pub async fn remove(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
) -> AppResult<Json<()>> {
    compose::remove(&state.config.data_dir, &name).await?;
    tracing::info!("删除编排项目: {}", name);
    Ok(Json(()))
}
