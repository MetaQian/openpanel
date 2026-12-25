use serde::{Deserialize, Serialize};

/// 进程信息
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cmd: String,
    pub user: String,
    pub cpu_percent: f32,
    pub mem_bytes: u64,
    pub run_seconds: u64,
    pub status: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessListResponse {
    pub items: Vec<ProcessInfo>,
    pub total: u32,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessListQuery {
    #[serde(default)]
    pub keyword: Option<String>,
    /// cpu | mem | name | pid
    #[serde(default)]
    pub sort_by: Option<String>,
    /// asc | desc（默认 desc）
    #[serde(default)]
    pub order: Option<String>,
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
}

fn default_page() -> u32 {
    1
}
fn default_page_size() -> u32 {
    50
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KillRequest {
    pub pid: u32,
    /// true 发送 SIGKILL，false 发送 SIGTERM
    #[serde(default)]
    pub force: bool,
}

/// 监听端口 / 连接信息
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortInfo {
    pub proto: String,
    pub local_address: String,
    pub port: u16,
    pub state: String,
    pub user: String,
    pub pid: Option<u32>,
    pub process: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortsResponse {
    /// 当前操作系统是否支持端口探测（目前仅 Linux）
    pub supported: bool,
    pub items: Vec<PortInfo>,
}
