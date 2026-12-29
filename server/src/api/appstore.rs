use axum::extract::State;
use axum::extract::Query;
use axum::Json;

use crate::dto::{AppInstall, AppInstallRequest, AppMeta, AppUninstallRequest};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::appstore;
use crate::service::process;
use crate::state::AppState;

/// GET /api/v1/apps/catalog
pub async fn catalog(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<AppMeta>>> {
    let url =
        appstore::resolve_registry_url(&state.db, state.config.apps_registry_url.as_deref()).await;
    Ok(Json(
        appstore::catalog(&state.db, url.as_deref()).await,
    ))
}

/// GET /api/v1/apps/categories —— 分类列表（与线上仓库同步后持久化；未同步过返回默认列表）
pub async fn categories(State(state): State<AppState>, _user: AuthUser) -> Json<Vec<String>> {
    Json(appstore::categories(&state.db).await)
}

/// POST /api/v1/apps/sync —— 打开商店时触发一次同步（另有后台 10 分钟周期同步）
pub async fn sync(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<usize>> {
    let Some(url) =
        appstore::resolve_registry_url(&state.db, state.config.apps_registry_url.as_deref()).await
    else {
        return Err(AppError::BadRequest("未配置线上应用仓库".into()));
    };
    Ok(Json(appstore::sync_catalog(&state.db, &url).await?))
}

#[derive(serde::Serialize)]
pub struct RegistryDto {
    pub url: String,
    /// 保存后是否已成功同步一次
    pub synced: bool,
    /// 同步失败时的原因（不影响保存结果）
    pub error: Option<String>,
}

/// GET /api/v1/settings/apps-registry —— 当前生效的线上仓库地址
pub async fn get_apps_registry(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<RegistryDto>> {
    let url =
        appstore::resolve_registry_url(&state.db, state.config.apps_registry_url.as_deref()).await
            .unwrap_or_default();
    Ok(Json(RegistryDto {
        url,
        synced: true,
        error: None,
    }))
}

#[derive(serde::Deserialize)]
pub struct RegistryRequest {
    pub url: String,
}

/// POST /api/v1/settings/apps-registry —— 设置线上仓库地址（空串=禁用远程，用内置模板）
pub async fn set_apps_registry(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<RegistryRequest>,
) -> AppResult<Json<RegistryDto>> {
    let raw = req.url.trim();
    if !raw.is_empty() && !(raw.starts_with("http://") || raw.starts_with("https://")) {
        return Err(AppError::BadRequest(
            "仓库地址需以 http:// 或 https:// 开头".into(),
        ));
    }
    let url = raw.trim_end_matches('/');
    if !url.is_empty() {
        // https:// 后面必须有主机名
        let after_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or("");
        if after_scheme.is_empty() || after_scheme.starts_with('/') {
            return Err(AppError::BadRequest("仓库地址缺少主机名".into()));
        }
    }
    appstore::set_setting(&state.db, "apps_registry_url", url).await?;
    // 保存后立即同步一次，不等周期任务
    if url.is_empty() {
        return Ok(Json(RegistryDto {
            url: url.to_string(),
            synced: true,
            error: None,
        }));
    }
    match appstore::sync_catalog(&state.db, url).await {
        Ok(_) => Ok(Json(RegistryDto {
            url: url.to_string(),
            synced: true,
            error: None,
        })),
        Err(e) => Ok(Json(RegistryDto {
            url: url.to_string(),
            synced: false,
            // 暴露同步失败的具体原因（仅认证后的管理接口）
            error: Some(match &e {
                AppError::Internal(src) => src.to_string(),
                other => other.to_string(),
            }),
        })),
    }
}

#[derive(serde::Deserialize)]
pub struct TemplateQuery {
    pub key: String,
}

#[derive(serde::Deserialize)]
pub struct PortCheckQuery {
    pub port: u16,
    /// 绑定地址：0.0.0.0（外部访问）或 127.0.0.1（默认）
    #[serde(default)]
    pub addr: Option<String>,
}

#[derive(serde::Serialize)]
pub struct PortCheckResponse {
    pub free: bool,
    pub process: Option<String>,
    pub pid: Option<u32>,
}

/// GET /api/v1/apps/port-check?port= —— 主机端口占用预检（安装抽屉实时提示用）
pub async fn port_check(
    Query(q): Query<PortCheckQuery>,
) -> AppResult<Json<PortCheckResponse>> {
    // 80/443 为网站功能保留端口
    if q.port == 80 || q.port == 443 {
        return Ok(Json(PortCheckResponse {
            free: false,
            process: Some("网站功能保留".into()),
            pid: None,
        }));
    }
    let bind = q.addr.as_deref().unwrap_or("127.0.0.1");
    match process::port_conflict(q.port, bind) {
        Some(h) => Ok(Json(PortCheckResponse {
            free: false,
            process: h.process,
            pid: h.pid,
        })),
        None => Ok(Json(PortCheckResponse {
            free: true,
            process: None,
            pid: None,
        })),
    }
}

/// GET /api/v1/apps/template?key=xxx —— 返回应用的 compose 模板（安装抽屉编辑用）
pub async fn template(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<TemplateQuery>,
) -> AppResult<Json<String>> {
    let url =
        appstore::resolve_registry_url(&state.db, state.config.apps_registry_url.as_deref()).await;
    let (_meta, yaml) =
        appstore::resolve_app(&state.db, &q.key, url.as_deref()).await?;
    Ok(Json(yaml))
}

/// GET /api/v1/apps/installed
pub async fn installed(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Vec<AppInstall>>> {
    Ok(Json(appstore::installed(&state.db).await?))
}

/// POST /api/v1/apps/install
pub async fn install(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<AppInstallRequest>,
) -> AppResult<Json<String>> {
    let url =
        appstore::resolve_registry_url(&state.db, state.config.apps_registry_url.as_deref()).await;
    let task_id = appstore::install(
        &state.db,
        &state.config.data_dir,
        &state.tasks,
        &req,
        url.as_deref(),
    )
    .await?;
    Ok(Json(task_id))
}

/// POST /api/v1/apps/uninstall
pub async fn uninstall(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<AppUninstallRequest>,
) -> AppResult<Json<()>> {
    appstore::uninstall(&state.db, &state.config.data_dir, req.id).await?;
    Ok(Json(()))
}
