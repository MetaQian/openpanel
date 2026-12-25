use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::services::{ServeDir, ServeFile};

use crate::error::{AppError, AppResult};
use crate::state::AppState;

pub mod auth;
pub mod dashboard;

/// 构建应用路由
pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .nest(
            "/auth",
            Router::new()
                .route("/status", get(auth::status))
                .route("/setup", post(auth::setup))
                .route("/login", post(auth::login))
                .route("/profile", get(auth::profile))
                .route("/logout", post(auth::logout)),
        )
        .nest(
            "/dashboard",
            Router::new().route("/overview", get(dashboard::overview)),
        )
        .route(
            "/health",
            get(|| async {
                Json(json!({
                    "status": "ok",
                    "version": env!("CARGO_PKG_VERSION"),
                }))
            }),
        )
        // 未匹配的 API 路径返回 JSON 404（而不是落到 SPA fallback）
        .with_state(state.clone())
        .fallback(api_not_found);

    let mut app = Router::new().nest("/api/v1", api);

    // 静态资源 + SPA fallback（生产模式）
    if let Some(dir) = &state.config.static_dir {
        if dir.is_dir() {
            let index = dir.join("index.html");
            tracing::info!("启用静态资源托管: {}", dir.display());
            app = app.fallback_service(ServeDir::new(dir.clone()).fallback(ServeFile::new(index)));
        }
    }

    app
}

/// 未匹配 API 的兜底：返回统一 404
async fn api_not_found() -> AppResult<Json<Value>> {
    Err(AppError::NotFound)
}
