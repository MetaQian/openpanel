//! 智能体与模型账号 DTO

use serde::{Deserialize, Serialize};

/// 模型账号（API 列表返回时 key 掩码）
#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelAccount {
    pub id: i64,
    pub name: String,
    pub provider: String,
    pub base_url: String,
    #[serde(rename = "apiKeyMasked")]
    pub api_key_masked: String,
    pub models: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelAccountUpsertRequest {
    pub name: String,
    #[serde(default = "default_provider")]
    pub provider: String,
    pub base_url: String,
    /// 更新时留空表示不修改
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub models: Vec<String>,
}

fn default_provider() -> String {
    "openai".into()
}

/// 智能体
#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: i64,
    pub name: String,
    pub template: String,
    pub version: String,
    pub webui_port: u16,
    pub gateway_token: String,
    pub allow_addresses: Vec<String>,
    pub model_account_id: Option<i64>,
    pub model: String,
    pub backup_model: String,
    pub created_at: String,
    /// running | stopped | installing | missing | unknown
    pub status: String,
    pub container: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCreateRequest {
    pub name: String,
    #[serde(default = "default_template")]
    pub template: String,
    #[serde(default = "default_version")]
    pub version: String,
    pub webui_port: u16,
    #[serde(default)]
    pub allow_addresses: Vec<String>,
    #[serde(default)]
    pub model_account_id: Option<i64>,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub backup_model: String,
}

fn default_template() -> String {
    "openclaw".into()
}

fn default_version() -> String {
    "latest".into()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentActionRequest {
    pub action: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchModelsRequest {
    /// 编辑场景：apiKey 留空时回落到已存账号的 key
    #[serde(default)]
    pub account_id: Option<i64>,
    #[serde(default)]
    pub provider: String,
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentModelRequest {
    #[serde(default)]
    pub model_account_id: Option<i64>,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub backup_model: String,
}
