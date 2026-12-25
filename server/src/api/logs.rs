use axum::extract::{Query, State};
use axum::Json;

use crate::dto::{LogListResponse, LogQuery};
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
