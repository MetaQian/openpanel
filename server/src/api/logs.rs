use axum::extract::{Query, State};
use axum::Json;

use crate::dto::{LogListResponse, LogQuery, SystemLogQuery, WebsiteLogQuery};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::logs;
use crate::state::AppState;

/// GET /api/v1/logs
pub async fn list(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<LogQuery>,
) -> AppResult<Json<LogListResponse>> {
    Ok(Json(logs::query(&state.db, &q).await?))
}

/// GET /api/v1/logs/website
pub async fn website(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<WebsiteLogQuery>,
) -> AppResult<Json<String>> {
    Ok(Json(
        logs::website_log(&state.db, &q.site, &q.kind, q.lines).await?,
    ))
}

/// GET /api/v1/logs/system
pub async fn system(_user: AuthUser, Query(q): Query<SystemLogQuery>) -> AppResult<Json<String>> {
    Ok(Json(logs::system_log(q.lines).await?))
}
