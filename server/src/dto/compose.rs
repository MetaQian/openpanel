use serde::{Deserialize, Serialize};

/// Compose 编排项目
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeProject {
    pub name: String,
    /// compose ls 的运行状态（running / stopped / paused / unknown）
    pub status: String,
    /// 运行中的服务数
    pub running: u32,
    pub dir: String,
    pub file_exists: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeSaveRequest {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeActionRequest {
    /// up | down | restart
    pub action: String,
}
