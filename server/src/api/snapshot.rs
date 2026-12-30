//! 快照备份接口

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tokio_util::io::ReaderStream;

use crate::dto::{Snapshot, SnapshotCreateRequest};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::snapshot;
use crate::state::AppState;

/// GET /api/v1/snapshots
pub async fn list(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Vec<Snapshot>>> {
    Ok(Json(snapshot::list(&state.db).await?))
}

/// POST /api/v1/snapshots
pub async fn create(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<SnapshotCreateRequest>,
) -> AppResult<Json<String>> {
    let task_id = snapshot::spawn_create(
        state.db.clone(),
        state.config.data_dir.clone(),
        state.tasks.clone(),
        req.note.trim().to_string(),
    );
    Ok(Json(task_id))
}

/// GET /api/v1/snapshots/{id}/download
pub async fn download(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    let path = snapshot::path_of(&state.db, id).await?;
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|_| AppError::BadRequest("快照文件不存在".into()))?;
    let name = path
        .rsplit('/')
        .next()
        .unwrap_or("snapshot.tar.gz")
        .to_string();
    let stream = ReaderStream::new(file);
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/gzip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        axum::body::Body::from_stream(stream),
    )
        .into_response())
}

/// DELETE /api/v1/snapshots/{id}
pub async fn remove(State(state): State<AppState>, _user: AuthUser, Path(id): Path<i64>) -> AppResult<Json<()>> {
    snapshot::remove(&state.db, id).await?;
    Ok(Json(()))
}

/// POST /api/v1/snapshots/{id}/restore —— 暂存快照，重启后生效
pub async fn restore(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    snapshot::stage_restore(&state.db, &state.config.data_dir, id).await?;
    Ok(Json(()))
}
