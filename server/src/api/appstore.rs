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
    Ok(Json(
        appstore::catalog(&state.db, state.config.apps_registry_url.as_deref()).await,
    ))
}

/// POST /api/v1/apps/sync —— 打开商店时触发一次同步（另有后台 10 分钟周期同步）
pub async fn sync(
    State(state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<usize>> {
    let url = state
        .config
        .apps_registry_url
        .clone()
        .ok_or_else(|| AppError::BadRequest("未配置线上应用仓库".into()))?;
    Ok(Json(appstore::sync_catalog(&state.db, &url).await?))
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
    let (_meta, yaml) =
        appstore::resolve_app(&state.db, &q.key, state.config.apps_registry_url.as_deref()).await?;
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
    let task_id = appstore::install(
        &state.db,
        &state.config.data_dir,
        &state.tasks,
        &req,
        state.config.apps_registry_url.as_deref(),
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
