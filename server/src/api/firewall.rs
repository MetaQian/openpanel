use axum::extract::State;
use axum::Json;

use crate::dto::{AddRuleRequest, DeleteRuleRequest, FirewallStatus, SetActiveRequest};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::firewall;
use crate::state::AppState;

/// GET /api/v1/firewall/status
pub async fn status(_user: AuthUser) -> AppResult<Json<FirewallStatus>> {
    Ok(Json(firewall::status().await?))
}

/// POST /api/v1/firewall/rules
pub async fn add_rule(_user: AuthUser, Json(req): Json<AddRuleRequest>) -> AppResult<Json<()>> {
    firewall::add_rule(&req).await?;
    Ok(Json(()))
}

/// POST /api/v1/firewall/rules/delete
pub async fn delete_rule(
    _user: AuthUser,
    Json(req): Json<DeleteRuleRequest>,
) -> AppResult<Json<()>> {
    firewall::remove_rule(&req).await?;
    Ok(Json(()))
}

/// POST /api/v1/firewall/active
pub async fn set_active(
    State(_state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<SetActiveRequest>,
) -> AppResult<Json<()>> {
    firewall::set_active(req.active).await?;
    Ok(Json(()))
}
