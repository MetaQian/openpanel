use axum::extract::{Path, State};
use axum::Json;

use crate::dto::{
    CertCreateRequest, NginxCert, NginxStatus, Website, WebsiteCreateRequest,
    WebsiteUpdateRequest,
};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::nginx;
use crate::state::AppState;

/// GET /api/v1/nginx/status
pub async fn status(_user: AuthUser) -> AppResult<Json<NginxStatus>> {
    Ok(Json(nginx::status().await?))
}

/// GET /api/v1/nginx/sites
pub async fn list_sites(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<Website>>> {
    Ok(Json(nginx::list_sites(&state.db).await?))
}

/// POST /api/v1/nginx/sites
pub async fn create_site(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<WebsiteCreateRequest>,
) -> AppResult<Json<Website>> {
    Ok(Json(
        nginx::create_site(&state.db, &state.config.data_dir, &req).await?,
    ))
}

/// DELETE /api/v1/nginx/sites/{id}
pub async fn delete_site(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    nginx::delete_site(&state.db, id).await?;
    Ok(Json(()))
}

/// PUT /api/v1/nginx/sites/{id}
pub async fn update_site(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
    Json(req): Json<WebsiteUpdateRequest>,
) -> AppResult<Json<Website>> {
    Ok(Json(nginx::update_site(&state.db, id, &req).await?))
}

/// POST /api/v1/nginx/sites/{id}/default
pub async fn set_default(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    nginx::set_default(&state.db, id).await?;
    Ok(Json(()))
}

/// GET /api/v1/nginx/sites/{id}/logs
pub async fn site_logs(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<String>> {
    Ok(Json(nginx::site_logs(&state.db, id, 200).await?))
}

/// GET /api/v1/nginx/sites/{id}/conf
pub async fn get_conf(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<String>> {
    let site = nginx::list_sites(&state.db).await?;
    let site = site
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| crate::error::AppError::BadRequest("站点不存在".into()))?;
    Ok(Json(nginx::get_conf(&site.name).await?))
}

/// PUT /api/v1/nginx/sites/{id}/conf
pub async fn put_conf(
    _user: AuthUser,
    Path(id): Path<i64>,
    State(state): State<AppState>,
    Json(req): Json<ConfUpdateRequest>,
) -> AppResult<Json<()>> {
    let site = nginx::list_sites(&state.db).await?;
    let site = site
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| crate::error::AppError::BadRequest("站点不存在".into()))?;
    nginx::put_conf(&site.name, &req.content).await?;
    Ok(Json(()))
}

/// GET /api/v1/nginx/certs
pub async fn list_certs(State(state): State<AppState>, _user: AuthUser) -> AppResult<Json<Vec<NginxCert>>> {
    Ok(Json(nginx::list_certs(&state.db).await?))
}

/// POST /api/v1/nginx/certs
pub async fn create_cert(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<CertCreateRequest>,
) -> AppResult<Json<NginxCert>> {
    Ok(Json(
        nginx::create_cert(&state.db, &state.config.data_dir, &req).await?,
    ))
}

/// DELETE /api/v1/nginx/certs/{id}
pub async fn delete_cert(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<()>> {
    nginx::delete_cert(&state.db, id).await?;
    Ok(Json(()))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfUpdateRequest {
    pub content: String,
}
