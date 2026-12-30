use axum::extract::State;
use axum::Json;

use crate::dto::{DiskEntry, HostnameSetRequest, NetworkInfoDto, SystemInfo, TimezoneSetRequest};
use crate::error::AppResult;
use crate::middleware::auth::AuthUser;
use crate::service::system;
use crate::state::AppState;

/// GET /api/v1/system/info
pub async fn info(_user: AuthUser) -> AppResult<Json<SystemInfo>> {
    Ok(Json(system::system_info().await?))
}

/// POST /api/v1/system/hostname
pub async fn set_hostname(
    State(_state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<HostnameSetRequest>,
) -> AppResult<Json<()>> {
    system::set_hostname(&req.name).await?;
    tracing::info!("主机名修改为: {}", req.name);
    Ok(Json(()))
}

/// POST /api/v1/system/timezone
pub async fn set_timezone(Json(req): Json<TimezoneSetRequest>) -> AppResult<Json<()>> {
    system::set_timezone(&req.timezone).await?;
    tracing::info!("时区修改为: {}", req.timezone);
    Ok(Json(()))
}

/// GET /api/v1/system/network
pub async fn network(_user: AuthUser) -> AppResult<Json<NetworkInfoDto>> {
    Ok(Json(system::network_info().await?))
}

/// GET /api/v1/system/disks
pub async fn disks(_user: AuthUser) -> AppResult<Json<Vec<DiskEntry>>> {
    Ok(Json(system::disk_list().await?))
}

/// POST /api/v1/system/restart —— 重启面板服务（快照恢复后应用用）
pub async fn restart(_user: AuthUser) -> AppResult<Json<()>> {
    // 延迟一点再重启，让响应先返回
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        let _ = crate::service::system::run("systemctl", &["restart", "openpanel.service"]).await;
    });
    tracing::info!("收到重启请求，0.8s 后重启面板服务");
    Ok(Json(()))
}
