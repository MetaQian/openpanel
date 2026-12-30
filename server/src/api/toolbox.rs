use axum::extract::State;
use axum::Json;

use crate::dto::{
    CacheCleanRequest, CacheCleanResult, CachePreview, HostEntry, HostsAddRequest,
    HostsDeleteRequest,
};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::toolbox;
use crate::state::AppState;

/// GET /api/v1/toolbox/cache
pub async fn cache_preview(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<CachePreview>> {
    Ok(Json(CachePreview {
        items: toolbox::cache_preview(&state.db, &state.config.data_dir).await?,
    }))
}

/// POST /api/v1/toolbox/cache/clean
pub async fn cache_clean(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<CacheCleanRequest>,
) -> AppResult<Json<CacheCleanResult>> {
    let result = toolbox::cache_clean(&state.db, &state.config.data_dir, &req.targets).await?;
    tracing::info!(cleaned = ?result.cleaned, "工具箱缓存清理");
    Ok(Json(result))
}

/// GET /api/v1/toolbox/hosts
pub async fn hosts_list(_user: AuthUser) -> AppResult<Json<Vec<HostEntry>>> {
    Ok(Json(toolbox::hosts_list().await?))
}

/// POST /api/v1/toolbox/hosts
pub async fn hosts_add(_user: AuthUser, Json(req): Json<HostsAddRequest>) -> AppResult<Json<()>> {
    toolbox::hosts_add(&req.ip, &req.hostnames).await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/hosts/delete
pub async fn hosts_delete(
    _user: AuthUser,
    Json(req): Json<HostsDeleteRequest>,
) -> AppResult<Json<()>> {
    toolbox::hosts_remove(req.index).await?;
    Ok(Json(()))
}

// ---------------------------------------------------------------------------
// 快速设置：DNS / Swap / 时间
// ---------------------------------------------------------------------------

use crate::dto::{
    DnsInfo, DnsSetRequest, Fail2banActionRequest, Fail2banConfigRequest, Fail2banInfo,
    Fail2banUnbanRequest, NtpSetRequest, SwapCreateRequest, TimeSetRequest,
};

/// GET /api/v1/toolbox/dns
pub async fn dns_info(_user: AuthUser) -> AppResult<Json<DnsInfo>> {
    Ok(Json(toolbox::dns_info().await?))
}

/// PUT /api/v1/toolbox/dns
pub async fn dns_set(_user: AuthUser, Json(req): Json<DnsSetRequest>) -> AppResult<Json<()>> {
    toolbox::dns_set(&req).await?;
    Ok(Json(()))
}

/// GET /api/v1/toolbox/swap
pub async fn swap_info(_user: AuthUser) -> AppResult<Json<crate::dto::SwapInfo>> {
    Ok(Json(toolbox::swap_info().await?))
}

/// POST /api/v1/toolbox/swap/create
pub async fn swap_create(_user: AuthUser, Json(req): Json<SwapCreateRequest>) -> AppResult<Json<()>> {
    toolbox::swap_create(&req).await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/swap/disable
pub async fn swap_disable(_user: AuthUser) -> AppResult<Json<()>> {
    toolbox::swap_disable().await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/swap/enable
pub async fn swap_enable(_user: AuthUser) -> AppResult<Json<()>> {
    toolbox::swap_enable().await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/swap/remove
pub async fn swap_remove(_user: AuthUser) -> AppResult<Json<()>> {
    toolbox::swap_remove().await?;
    Ok(Json(()))
}

/// GET /api/v1/toolbox/time
pub async fn time_info(_user: AuthUser) -> AppResult<Json<crate::dto::TimeInfo>> {
    Ok(Json(toolbox::time_info().await?))
}

/// POST /api/v1/toolbox/time/ntp
pub async fn time_set_ntp(_user: AuthUser, Json(req): Json<NtpSetRequest>) -> AppResult<Json<()>> {
    toolbox::time_set_ntp(&req).await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/time/set
pub async fn time_set(_user: AuthUser, Json(req): Json<TimeSetRequest>) -> AppResult<Json<()>> {
    toolbox::time_set(&req).await?;
    Ok(Json(()))
}

// ---------------------------------------------------------------------------
// Fail2ban
// ---------------------------------------------------------------------------

/// GET /api/v1/toolbox/fail2ban
pub async fn fail2ban_info(_user: AuthUser) -> AppResult<Json<Fail2banInfo>> {
    Ok(Json(toolbox::f2b_info().await?))
}

/// POST /api/v1/toolbox/fail2ban/install
pub async fn fail2ban_install(_user: AuthUser) -> AppResult<Json<()>> {
    toolbox::f2b_install().await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/fail2ban/action
pub async fn fail2ban_action(
    _user: AuthUser,
    Json(req): Json<Fail2banActionRequest>,
) -> AppResult<Json<()>> {
    toolbox::f2b_action(&req).await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/fail2ban/config
pub async fn fail2ban_config(
    _user: AuthUser,
    Json(req): Json<Fail2banConfigRequest>,
) -> AppResult<Json<()>> {
    toolbox::f2b_config(&req).await?;
    Ok(Json(()))
}

/// POST /api/v1/toolbox/fail2ban/unban
pub async fn fail2ban_unban(_user: AuthUser, Json(req): Json<Fail2banUnbanRequest>) -> AppResult<Json<()>> {
    toolbox::f2b_unban(&req).await?;
    Ok(Json(()))
}
