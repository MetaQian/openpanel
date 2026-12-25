use axum::extract::{Multipart, Query};
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::IntoResponse;
use axum::Json;
use tokio_util::io::ReaderStream;

use crate::dto::{
    ArchiveCompressRequest, ArchiveCompressResponse, ArchiveExtractRequest, ChmodRequest,
    DeleteRequest, ListQuery, PathQuery, PathRequest, ReadResponse, RenameRequest, TrashEntry,
    TrashIdRequest, UploadQuery, UploadResponse, WriteRequest,
};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::{archive, files};
use crate::state::AppState;

/// GET /api/v1/files/list
pub async fn list(
    _user: AuthUser,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<crate::dto::FileListResponse>> {
    let path = files::normalize_path(&q.path)?;
    let page_size = q.page_size.clamp(1, 500);
    Ok(Json(files::list(&path, q.keyword.as_deref(), q.page, page_size).await?))
}

/// GET /api/v1/files/read
pub async fn read(_user: AuthUser, Query(q): Query<PathQuery>) -> AppResult<Json<ReadResponse>> {
    let path = files::normalize_path(&q.path)?;
    let content = files::read_text(&path).await?;
    Ok(Json(ReadResponse {
        path: q.path,
        content,
    }))
}

/// POST /api/v1/files/write
pub async fn write(_user: AuthUser, Json(req): Json<WriteRequest>) -> AppResult<Json<()>> {
    let path = files::normalize_path(&req.path)?;
    files::write_text(&path, &req.content).await?;
    Ok(Json(()))
}

/// POST /api/v1/files/mkdir
pub async fn mkdir(_user: AuthUser, Json(req): Json<PathRequest>) -> AppResult<Json<()>> {
    let path = files::normalize_path(&req.path)?;
    files::mkdir(&path).await?;
    Ok(Json(()))
}

/// POST /api/v1/files/rename
pub async fn rename(_user: AuthUser, Json(req): Json<RenameRequest>) -> AppResult<Json<()>> {
    let from = files::normalize_path(&req.from)?;
    let to = files::normalize_path(&req.to)?;
    files::rename(&from, &to).await?;
    Ok(Json(()))
}

/// POST /api/v1/files/delete
pub async fn delete(_user: AuthUser, Json(req): Json<DeleteRequest>) -> AppResult<Json<()>> {
    if req.paths.is_empty() {
        return Err(AppError::BadRequest("未指定要删除的路径".into()));
    }
    for raw in &req.paths {
        let path = files::normalize_path(raw)?;
        files::remove(&path).await?;
    }
    Ok(Json(()))
}

/// POST /api/v1/files/chmod
pub async fn chmod(_user: AuthUser, Json(req): Json<ChmodRequest>) -> AppResult<Json<()>> {
    let path = files::normalize_path(&req.path)?;
    files::chmod(&path, &req.mode).await?;
    Ok(Json(()))
}

/// POST /api/v1/files/upload?dir=...&overwrite=...（multipart/form-data）
pub async fn upload(
    _user: AuthUser,
    Query(q): Query<UploadQuery>,
    mut multipart: Multipart,
) -> AppResult<Json<UploadResponse>> {
    let dir = files::normalize_path(&q.dir)?;
    if !dir.is_dir() {
        return Err(AppError::BadRequest(format!("目录不存在: {}", dir.display())));
    }

    let mut saved = Vec::new();
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("解析上传数据失败: {e}")))?
    {
        let raw_name = field
            .file_name()
            .map(|s| s.to_string())
            .unwrap_or_else(|| "upload.bin".into());
        let name = sanitize_filename(&raw_name)?;
        let target = dir.join(&name);
        if target.exists() && !q.overwrite {
            return Err(AppError::BadRequest(format!("文件已存在: {name}（如需覆盖请勾选覆盖选项）")));
        }

        let mut file = tokio::fs::File::create(&target).await?;
        loop {
            match field.chunk().await {
                Ok(Some(chunk)) => {
                    tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await?;
                }
                Ok(None) => break,
                Err(e) => {
                    return Err(AppError::BadRequest(format!("读取上传流失败: {e}")));
                }
            }
        }
        tokio::io::AsyncWriteExt::flush(&mut file).await?;
        saved.push(name);
    }

    if saved.is_empty() {
        return Err(AppError::BadRequest("未收到任何文件".into()));
    }
    tracing::info!(count = saved.len(), dir = %dir.display(), "用户上传文件");
    Ok(Json(UploadResponse { saved }))
}

/// POST /api/v1/files/archive/compress
pub async fn compress(
    _user: AuthUser,
    Json(req): Json<ArchiveCompressRequest>,
) -> AppResult<Json<ArchiveCompressResponse>> {
    let paths: Vec<std::path::PathBuf> = req
        .paths
        .iter()
        .map(|p| files::normalize_path(p))
        .collect::<AppResult<Vec<_>>>()?;
    let dest = match &req.dest {
        Some(d) => files::normalize_path(d)?,
        None => paths
            .first()
            .and_then(|p| p.parent())
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/")),
    };
    let archive_path = archive::compress(&paths, &dest).await?;
    tracing::info!(archive = %archive_path.display(), "打包文件");
    Ok(Json(ArchiveCompressResponse {
        archive: archive_path.to_string_lossy().into_owned(),
    }))
}

/// POST /api/v1/files/archive/extract
pub async fn extract(
    _user: AuthUser,
    Json(req): Json<ArchiveExtractRequest>,
) -> AppResult<Json<()>> {
    let archive_path = files::normalize_path(&req.archive)?;
    let dest = match &req.dest {
        Some(d) => Some(files::normalize_path(d)?),
        None => None,
    };
    archive::extract(&archive_path, dest.as_deref()).await?;
    tracing::info!(archive = %archive_path.display(), "解压归档");
    Ok(Json(()))
}

/// GET /api/v1/files/trash — 回收站列表
pub async fn trash_list(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<TrashEntry>>> {
    Ok(Json(files::trash_list(&state.config.data_dir).await?))
}

/// POST /api/v1/files/trash — 移入回收站
pub async fn trash_move(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<DeleteRequest>,
) -> AppResult<Json<()>> {
    let paths: Vec<std::path::PathBuf> = req
        .paths
        .iter()
        .map(|p| files::normalize_path(p))
        .collect::<AppResult<Vec<_>>>()?;
    files::trash_paths(&paths, &state.config.data_dir).await?;
    Ok(Json(()))
}

/// POST /api/v1/files/trash/restore
pub async fn trash_restore(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<TrashIdRequest>,
) -> AppResult<Json<()>> {
    files::trash_restore(&req.id, &state.config.data_dir).await?;
    Ok(Json(()))
}

/// POST /api/v1/files/trash/delete — 彻底删除
pub async fn trash_delete(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<TrashIdRequest>,
) -> AppResult<Json<()>> {
    files::trash_delete(&req.id, &state.config.data_dir).await?;
    Ok(Json(()))
}

/// POST /api/v1/files/trash/empty — 清空回收站
pub async fn trash_empty(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<()>> {
    files::trash_empty(&state.config.data_dir).await?;
    Ok(Json(()))
}

/// GET /api/v1/files/download?path=...（文件直传；目录打包为 tar.gz）
pub async fn download(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<PathQuery>,
) -> AppResult<axum::response::Response> {
    let path = files::normalize_path(&q.path)?;
    let meta = tokio::fs::metadata(&path)
        .await
        .map_err(|_| AppError::BadRequest(format!("路径不存在: {}", path.display())))?;

    if meta.is_dir() {
        let downloads = state.config.data_dir.join("downloads");
        tokio::fs::create_dir_all(&downloads).await?;
        let stamp = chrono::Utc::now().timestamp();
        let archive = downloads.join(format!("openpanel-dl-{stamp}.tar.gz"));
        let src = path.clone();
        let dest = archive.clone();
        tokio::task::spawn_blocking(move || build_tar_gz(&src, &dest))
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("打包任务失败: {e}")))?
            .map_err(|e| AppError::Internal(anyhow::anyhow!("打包失败: {e}")))?;
        return stream_file(&archive).await;
    }

    stream_file(&path).await
}

async fn stream_file(path: &std::path::Path) -> AppResult<axum::response::Response> {
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|_| AppError::BadRequest(format!("文件不可读: {}", path.display())))?;
    let body = axum::body::Body::from_stream(ReaderStream::new(file));

    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "download".into());
    let mut headers = HeaderMap::new();
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .map_err(|_| AppError::Internal(anyhow::anyhow!("非法文件名")))?;
    headers.insert(header::CONTENT_DISPOSITION, disposition);
    Ok((headers, body).into_response())
}

/// 目录递归打包为 tar.gz
fn build_tar_gz(src: &std::path::Path, dest: &std::path::Path) -> std::io::Result<()> {
    let file = std::fs::File::create(dest)?;
    let gz = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
    let mut builder = tar::Builder::new(gz);
    let root_name = src
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| std::ffi::OsString::from("download"));
    // append_dir_all 递归包含子目录与文件
    builder.append_dir_all(root_name, src)?;
    builder.finish()?;
    Ok(())
}

/// 上传文件名清洗：禁止路径分隔符与 . / ..
fn sanitize_filename(raw: &str) -> AppResult<String> {
    let name = raw.trim();
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Err(AppError::BadRequest(format!("非法文件名: {raw}")));
    }
    Ok(name.into())
}
