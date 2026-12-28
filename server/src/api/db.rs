use axum::extract::{Path, State};
use axum::Json;
use axum::response::IntoResponse;
use tokio_util::io::ReaderStream;

use crate::dto::{
    DbAccountCreateRequest, DbAccountDto, DbAccountUpdateRequest, DbBackupDto, DbCreateRequest,
    DbInfoDto, DbInstanceDto, DbRestoreRequest,
};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

/// GET /api/v1/databases —— 本地数据库实例列表
pub async fn instances(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<DbInstanceDto>>> {
    Ok(Json(state.dbs.instances().await?))
}

/// GET /api/v1/databases/{id}/dbs —— 库列表 / keyspace
pub async fn list_dbs(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<DbInfoDto>>> {
    Ok(Json(state.dbs.list_dbs(&id).await?))
}

/// POST /api/v1/databases/{id}/dbs —— 创建数据库
pub async fn create_db(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<DbCreateRequest>,
) -> AppResult<Json<()>> {
    state.dbs.create_db(&id, &req).await?;
    Ok(Json(()))
}

/// DELETE /api/v1/databases/{id}/dbs/{name} —— 删除数据库
pub async fn drop_db(
    State(state): State<AppState>,
    _user: AuthUser,
    Path((id, name)): Path<(String, String)>,
) -> AppResult<Json<()>> {
    state.dbs.drop_db(&id, &name).await?;
    Ok(Json(()))
}

/// POST /api/v1/databases/{id}/backup —— 创建备份
pub async fn backup(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<DbBackupDto>> {
    Ok(Json(state.dbs.backup(&id).await?))
}

/// POST /api/v1/databases/{id}/restore —— 从备份恢复（破坏性）
pub async fn restore(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<DbRestoreRequest>,
) -> AppResult<Json<()>> {
    state.dbs.restore(&id, &req.backup).await?;
    Ok(Json(()))
}

/// GET /api/v1/databases/{id}/backups —— 备份列表
pub async fn list_backups(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<DbBackupDto>>> {
    Ok(Json(state.dbs.list_backups(&id).await?))
}

/// GET /api/v1/databases/{id}/accounts —— 账号列表
pub async fn list_accounts(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<DbAccountDto>>> {
    Ok(Json(state.dbs.list_accounts(&id).await?))
}

/// POST /api/v1/databases/{id}/accounts —— 创建账号
pub async fn create_account(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<DbAccountCreateRequest>,
) -> AppResult<Json<()>> {
    state.dbs.create_account(&id, &req).await?;
    Ok(Json(()))
}

/// DELETE /api/v1/databases/{id}/accounts/{name}?host= —— 删除账号
pub async fn drop_account(
    State(state): State<AppState>,
    _user: AuthUser,
    Path((id, name)): Path<(String, String)>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> AppResult<Json<()>> {
    state
        .dbs
        .drop_account(&id, &name, q.get("host").map(|s| s.as_str()))
        .await?;
    Ok(Json(()))
}

/// GET /api/v1/databases/{id}/accounts/{name}/grants?host= —— MySQL 账号授权库
pub async fn account_grants(
    State(state): State<AppState>,
    _user: AuthUser,
    Path((id, name)): Path<(String, String)>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> AppResult<Json<Vec<String>>> {
    Ok(Json(
        state
            .dbs
            .account_grants(&id, &name, q.get("host").map(|s| s.as_str()))
            .await?,
    ))
}

/// PUT /api/v1/databases/{id}/accounts/{name} —— 修改账号（密码/授权）
pub async fn update_account(
    State(state): State<AppState>,
    _user: AuthUser,
    Path((id, name)): Path<(String, String)>,
    Json(req): Json<DbAccountUpdateRequest>,
) -> AppResult<Json<()>> {
    state.dbs.update_account(&id, &name, &req).await?;
    Ok(Json(()))
}

/// GET /api/v1/databases/{id}/backups/{name}/download —— 下载备份
pub async fn download_backup(
    State(state): State<AppState>,
    _user: AuthUser,
    Path((id, name)): Path<(String, String)>,
) -> AppResult<axum::response::Response> {
    let file = state.dbs.backup_path(&id, &name).await?;
    let file = tokio::fs::File::open(&file)
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("打开备份失败: {e}")))?;
    let stream = ReaderStream::new(file);
    let body = axum::body::Body::from_stream(stream);
    Ok((
        [(
            axum::http::header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        )],
        body,
    )
        .into_response())
}
