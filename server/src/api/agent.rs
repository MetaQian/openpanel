//! 智能体与模型账号接口

use axum::extract::{Path, State};
use axum::Json;

use crate::dto::{
    Agent, AgentActionRequest, AgentCreateRequest, AgentModelRequest, FetchModelsRequest,
    ModelAccount,
    ModelAccountUpsertRequest,
};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::{agent, model_account};
use crate::state::AppState;

// ---- 模型账号 ----

pub async fn model_accounts_list(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<ModelAccount>>> {
    Ok(Json(model_account::list(&state.db).await?))
}

pub async fn model_accounts_upsert(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<ModelAccountUpsertRequest>,
) -> AppResult<Json<()>> {
    model_account::upsert(&state.db, &req).await?;
    Ok(Json(()))
}

pub async fn model_accounts_remove(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    model_account::remove(&state.db, id).await?;
    Ok(Json(()))
}

pub async fn model_accounts_fetch_models(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<FetchModelsRequest>,
) -> AppResult<Json<Vec<String>>> {
    Ok(Json(model_account::fetch_models(&state.db, &req).await?))
}

// ---- 智能体 ----

pub async fn agents_list(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<Agent>>> {
    Ok(Json(agent::list(&state.db, &state.config.data_dir).await?))
}

pub async fn agents_create(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<AgentCreateRequest>,
) -> AppResult<Json<String>> {
    Ok(Json(agent::create(&state.db, &state.config.data_dir, &state.tasks, &req).await?))
}

pub async fn agents_action(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<AgentActionRequest>,
) -> AppResult<Json<String>> {
    Ok(Json(
        agent::action(&state.db, &state.config.data_dir, &state.tasks, id, &req.action).await?,
    ))
}

pub async fn agents_remove(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    agent::remove(&state.db, &state.config.data_dir, id).await?;
    Ok(Json(()))
}

pub async fn agents_update_model(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<AgentModelRequest>,
) -> AppResult<Json<()>> {
    agent::update_model(
        &state.db,
        &state.config.data_dir,
        &state.tasks,
        id,
        req.model_account_id,
        &req.model,
        &req.backup_model,
    )
    .await?;
    Ok(Json(()))
}
