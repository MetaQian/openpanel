use serde::{Deserialize, Serialize};

/// 防火墙规则
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallRule {
    /// 端口（如 "8080"），多条/任意时为原始描述
    pub port: String,
    /// tcp / udp / any
    pub proto: String,
    /// ALLOW / DENY
    pub action: String,
    pub source: String,
    pub comment: String,
    /// ufw 编号（仅 active 状态可得，用于按编号删除）
    pub index: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallStatus {
    /// ufw / firewalld / 空字符串表示未检测到
    pub manager: String,
    pub active: bool,
    pub rules: Vec<FirewallRule>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddRuleRequest {
    pub port: u32,
    /// tcp | udp
    pub proto: String,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRuleRequest {
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub port: Option<u32>,
    #[serde(default)]
    pub proto: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetActiveRequest {
    pub active: bool,
}
