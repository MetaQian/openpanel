use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: i64,
    pub username: String,
    pub module: String,
    pub action: String,
    pub detail: String,
    pub ip: String,
    pub status: String,
    pub duration_ms: i64,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogListResponse {
    pub items: Vec<LogEntry>,
    pub total: u32,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogQuery {
    #[serde(default)]
    pub module: Option<String>,
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteLogQuery {
    pub site: String,
    /// access | error
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_lines")]
    pub lines: u32,
}

fn default_kind() -> String {
    "access".into()
}
fn default_lines() -> u32 {
    200
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemLogQuery {
    #[serde(default = "default_sys_lines")]
    pub lines: u32,
}

fn default_sys_lines() -> u32 {
    300
}

fn default_page() -> u32 {
    1
}
fn default_page_size() -> u32 {
    20
}
