use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

/// 统一错误响应体
#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: i32,
    pub message: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("未登录或登录已过期")]
    Unauthenticated,
    // Forbidden / UsernameTaken 将在权限体系与用户管理（Phase 1+）中启用
    #[allow(dead_code)]
    #[error("没有权限执行此操作")]
    Forbidden,
    #[error("资源不存在")]
    NotFound,
    #[error("用户名或密码错误")]
    InvalidCredentials,
    #[allow(dead_code)]
    #[error("用户名已存在")]
    UsernameTaken,
    #[error("面板已完成初始化")]
    AlreadyInit,
    #[error("参数错误: {0}")]
    BadRequest(String),
    /// 内部错误：详细信息只写日志，不暴露给客户端
    #[error("服务器内部错误")]
    Internal(#[source] anyhow::Error),
}

impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        AppError::Internal(err)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        AppError::Internal(anyhow::Error::new(err))
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::Internal(err.into())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::Internal(err.into())
    }
}

impl AppError {
    /// 日志/任务进度用：Internal 错误透出底层原因，其余原样返回
    pub fn detail(&self) -> String {
        match self {
            AppError::Internal(err) => format!("{err:#}"),
            other => other.to_string(),
        }
    }

    fn parts(&self) -> (StatusCode, i32) {
        match self {
            AppError::Unauthenticated => (StatusCode::UNAUTHORIZED, 40100),
            AppError::Forbidden => (StatusCode::FORBIDDEN, 40300),
            AppError::NotFound => (StatusCode::NOT_FOUND, 40400),
            AppError::InvalidCredentials => (StatusCode::UNAUTHORIZED, 40101),
            AppError::UsernameTaken => (StatusCode::BAD_REQUEST, 40001),
            AppError::AlreadyInit => (StatusCode::BAD_REQUEST, 40002),
            AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, 40000),
            AppError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, 50000),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = self.parts();
        if let AppError::Internal(err) = &self {
            tracing::error!(error = ?err, "内部错误");
        }
        (
            status,
            Json(ErrorBody {
                code,
                message: self.to_string(),
            }),
        )
            .into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;
