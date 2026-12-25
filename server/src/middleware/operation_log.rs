use std::time::Instant;

use axum::extract::State;
use axum::body::Body;
use axum::http::{header, Method, Request};
use axum::middleware::Next;
use axum::response::Response;

use crate::service::auth::decode_token;
use crate::state::AppState;

/// 操作日志中间件：记录所有写操作（POST/PUT/DELETE/PATCH）
pub async fn operation_log(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let method = req.method().clone();
    if matches!(method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }

    let path = req.uri().path().to_string();
    // 中间件位于 nest 内层，路径可能已剥离 /api/v1 前缀，两种形态都兼容
    let stripped = path.strip_prefix("/api/v1/").unwrap_or(path.trim_start_matches('/'));
    let module = stripped.split('/').next().unwrap_or("").to_string();
    let detail = match req.uri().query() {
        Some(q) => format!("{path}?{q}"),
        None => path,
    };
    let username = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .and_then(|token| decode_token(&state.jwt_secret, token).ok())
        .map(|claims| claims.username)
        .unwrap_or_else(|| "unknown".into());

    let start = Instant::now();
    let resp = next.run(req).await;
    let status = resp.status();
    let duration_ms = start.elapsed().as_millis() as i64;

    let result = if status.is_success() { "success" } else { "failed" };

    let pool = state.db.clone();
    tokio::spawn(async move {
        let outcome = sqlx::query(
            "INSERT INTO operation_logs (username, module, action, detail, ip, status, duration_ms, created_at)
             VALUES (?, ?, ?, ?, '', ?, ?, datetime('now'))",
        )
        .bind(username)
        .bind(module)
        .bind(method.as_str())
        .bind(detail)
        .bind(result)
        .bind(duration_ms)
        .execute(&pool)
        .await;
        if let Err(e) = outcome {
            tracing::error!(error = %e, "写入操作日志失败");
        }
    });

    resp
}
