use axum::extract::{Path, Query, State};
use axum::Json;

use crate::dto::{
    ContainerActionRequest, ContainerLogsDto, ContainersQuery, DockerStatus, ImageDto,
    ImageDeleteRequest, LogsQuery, NetworkDto, PullRequest, TaskIdDto, VolumeCreateRequest,
    VolumeDeleteRequest, VolumeDto,
};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

/// GET /api/v1/docker/status
pub async fn status(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<DockerStatus>> {
    Ok(Json(state.docker.status().await?))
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
