use serde::{Deserialize, Serialize};

/// 可清理的缓存项
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheTarget {
    pub key: String,
    pub label: String,
    pub count: i64,
    pub size_bytes: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachePreview {
    pub items: Vec<CacheTarget>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheCleanRequest {
    pub targets: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheCleanResult {
    pub cleaned: Vec<String>,
    pub freed_bytes: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostEntry {
    pub index: usize,
    pub ip: String,
    pub hostnames: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostsAddRequest {
    pub ip: String,
    pub hostnames: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostsDeleteRequest {
    pub index: usize,
}

/// DNS 配置信息
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsInfo {
    /// 是否由 systemd-resolved 管理（/etc/resolv.conf 为符号链接）
    pub resolved: bool,
    pub symlink: Option<String>,
    pub nameservers: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsSetRequest {
    pub servers: Vec<String>,
}

/// Swap 状态
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapInfo {
    pub enabled: bool,
    /// 总量/空闲（字节）
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// 当前启用的 swap 设备/文件
    pub devices: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapCreateRequest {
    pub size_gb: u64,
}

/// 时间与 NTP
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeInfo {
    pub now: String,
    pub ntp: bool,
    pub synchronized: bool,
    pub servers: Vec<String>,
    pub timezone: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NtpSetRequest {
    pub enabled: bool,
    #[serde(default)]
    pub servers: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSetRequest {
    /// 形如 2026-12-30 12:00:00
    pub datetime: String,
}

/// Fail2ban 状态
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fail2banInfo {
    pub installed: bool,
    pub active: bool,
    pub boot: bool,
    /// sshd jail 是否已由面板配置
    pub jail_configured: bool,
    pub maxretry: u32,
    pub bantime: u64,
    pub banned: Vec<String>,
    pub total_banned: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fail2banConfigRequest {
    pub maxretry: u32,
    /// 秒
    pub bantime: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fail2banActionRequest {
    pub action: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fail2banUnbanRequest {
    pub ip: String,
}
