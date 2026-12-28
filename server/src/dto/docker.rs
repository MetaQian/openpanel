use serde::{Deserialize, Serialize};

/// Docker 可用性总览
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerStatus {
    pub available: bool,
    pub version: String,
    pub os: String,
    pub arch: String,
    pub containers_total: u32,
    pub containers_running: u32,
    pub images_count: u32,
    pub networks_count: u32,
    pub volumes_count: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerDto {
    pub id: String,
    pub names: Vec<String>,
    pub image: String,
    pub state: String,
    pub status: String,
    pub created: String,
}

/// 容器实时指标快照（CPU/内存/网络速率）
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerStatDto {
    pub id: String,
    pub name: String,
    /// CPU 使用率（相对单核 100%，可超 100%）
    pub cpu_percent: f64,
    pub mem_usage: u64,
    pub mem_limit: u64,
    pub mem_percent: f64,
    pub net_rx_per_sec: u64,
    pub net_tx_per_sec: u64,
    pub blk_read_per_sec: u64,
    pub blk_write_per_sec: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageDto {
    pub id: String,
    pub repo_tags: Vec<String>,
    pub size: i64,
    pub created: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDto {
    pub name: String,
    pub id: String,
    pub driver: String,
    pub scope: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeDto {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerActionRequest {
    /// start | stop | restart | remove
    pub action: String,
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub reference: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeCreateRequest {
    pub name: String,
}

/// 依赖安装引导
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideInfo {
    pub module: String,
    /// 依赖是否已就绪
    pub available: bool,
    /// 检测到的包管理器：apt / dnf / yum / pacman / zypper
    pub package_manager: Option<String>,
    /// 安装命令（展示与一键安装共用）
    pub commands: Vec<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideInstallRequest {
    /// docker | firewall
    pub module: String,
}

#[derive(Debug, Deserialize)]
pub struct GuideQuery {
    pub module: String,
}

#[derive(Debug, Deserialize)]
pub struct ContainersQuery {
    #[serde(default)]
    pub keyword: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct WsQuery {
    /// WebSocket 握手无法携带自定义头，允许 query 传递令牌
    #[serde(default)]
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    #[serde(default)]
    pub tail: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageDeleteRequest {
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeDeleteRequest {
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerLogsDto {
    pub logs: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskIdDto {
    pub task_id: String,
}
