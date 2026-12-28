use axum::extract::{Path, Query, State};
use axum::extract::ws::WebSocketUpgrade;
use axum::http::{header, HeaderMap};
use axum::response::Response;
use axum::Json;

use crate::dto::{
    ContainerActionRequest, ContainerLogsDto, ContainerStatDto, ContainersQuery, DockerStatus,
    DockerDaemonConfig,
    ImageDto,
    ImageDeleteRequest, LogsQuery, NetworkDto, PullRequest, TaskIdDto, VolumeCreateRequest,
    VolumeDeleteRequest, VolumeDto, WsQuery,
};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::auth::decode_token;
use crate::state::AppState;

/// GET /api/v1/docker/status
pub async fn status(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<DockerStatus>> {
    Ok(Json(state.docker.status().await?))
}

/// GET /api/v1/docker/stats —— 容器实时指标快照（CPU/内存/网络）
pub async fn stats(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<ContainerStatDto>>> {
    Ok(Json(state.docker.stats_snapshot().await?))
}

/// GET /api/v1/docker/config —— 读取 Docker 守护进程配置
pub async fn daemon_config(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<DockerDaemonConfig>> {
    Ok(Json(state.docker.daemon_config().await?))
}

/// POST /api/v1/docker/config —— 写回 daemon.json（保存后需重启 Docker 生效）
pub async fn save_daemon_config(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(cfg): Json<DockerDaemonConfig>,
) -> AppResult<Json<()>> {
    state.docker.write_daemon_config(&cfg).await?;
    Ok(Json(()))
}

/// POST /api/v1/docker/config/restart —— 重启 Docker 守护进程
pub async fn restart_docker(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<()>> {
    state.docker.restart_docker().await?;
    Ok(Json(()))
}

/// GET /api/v1/docker/config/raw —— daemon.json 原文
pub async fn daemon_raw(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({ "raw": state.docker.daemon_raw().await? })))
}

#[derive(serde::Deserialize)]
pub struct RawConfigRequest {
    pub raw: String,
}

/// POST /api/v1/docker/config/raw —— 直接写回 daemon.json 原文
pub async fn save_daemon_raw(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<RawConfigRequest>,
) -> AppResult<Json<()>> {
    state.docker.write_daemon_raw(&req.raw).await?;
    Ok(Json(()))
}

/// GET /api/v1/docker/containers
pub async fn containers(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<ContainersQuery>,
) -> AppResult<Json<Vec<crate::dto::ContainerDto>>> {
    Ok(Json(state.docker.containers(q.keyword.as_deref()).await?))
}

/// POST /api/v1/docker/containers/{id}/action
pub async fn action(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<ContainerActionRequest>,
) -> AppResult<Json<()>> {
    state.docker.container_action(&id, &req.action, req.force).await?;
    Ok(Json(()))
}

/// GET /api/v1/docker/containers/{id}/logs
pub async fn logs(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
    Query(q): Query<LogsQuery>,
) -> AppResult<Json<ContainerLogsDto>> {
    let logs = state.docker.logs(&id, q.tail.as_deref().unwrap_or("200")).await?;
    Ok(Json(ContainerLogsDto { logs }))
}

/// GET /api/v1/docker/images
pub async fn images(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Vec<ImageDto>>> {
    Ok(Json(state.docker.images().await?))
}

/// POST /api/v1/docker/images/pull
pub async fn pull(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<PullRequest>,
) -> AppResult<Json<TaskIdDto>> {
    let task_id = state.docker.pull_image(&req.reference)?;
    Ok(Json(TaskIdDto { task_id }))
}

/// POST /api/v1/docker/images/{id}/delete
pub async fn image_delete(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<ImageDeleteRequest>,
) -> AppResult<Json<()>> {
    state.docker.remove_image(&id, req.force).await?;
    Ok(Json(()))
}

/// GET /api/v1/docker/networks
pub async fn networks(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Vec<NetworkDto>>> {
    Ok(Json(state.docker.networks().await?))
}

/// GET /api/v1/docker/volumes
pub async fn volumes(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Vec<VolumeDto>>> {
    Ok(Json(state.docker.volumes().await?))
}

/// POST /api/v1/docker/volumes
pub async fn volume_create(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<VolumeCreateRequest>,
) -> AppResult<Json<()>> {
    state.docker.create_volume(&req.name).await?;
    Ok(Json(()))
}

/// POST /api/v1/docker/volumes/{name}/delete
pub async fn volume_delete(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(name): Path<String>,
    Json(req): Json<VolumeDeleteRequest>,
) -> AppResult<Json<()>> {
    state.docker.remove_volume(&name, req.force).await?;
    Ok(Json(()))
}

/// GET /api/v1/docker/containers/{id}/ws — 容器终端（WebSocket）
pub async fn container_ws(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<WsQuery>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    // 认证：Authorization 头或 query token（浏览器 WebSocket 无法自定义头）
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string)
        .or(q.token)
        .ok_or(AppError::Unauthenticated)?;
    let claims = decode_token(&state.jwt_secret, &token)?;
    tracing::info!(user = %claims.username, container = %id, "打开容器终端");
    state.docker.ensure_exists(&id).await?;

    let docker = state.docker.client();
    let cid = id.clone();
    Ok(ws.on_upgrade(move |socket| async move {
        crate::service::docker::terminal_bridge(docker, cid, socket).await;
    }))
}
