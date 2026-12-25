use serde::{Deserialize, Serialize};

/// 网站
#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Website {
    pub id: i64,
    pub name: String,
    pub domain: String,
    /// static | proxy
    pub kind: String,
    pub root: String,
    pub proxy_pass: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteCreateRequest {
    pub name: String,
    pub domain: String,
    /// static | proxy
    pub kind: String,
    /// static 类型可选根目录（默认面板数据目录 www/<name>）
    #[serde(default)]
    pub root: Option<String>,
    /// proxy 类型的上游地址（http:// 或 https://）
    #[serde(default)]
    pub proxy_pass: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxStatus {
    pub installed: bool,
    pub active: bool,
    pub version: Option<String>,
}
