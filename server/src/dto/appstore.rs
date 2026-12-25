use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppParam {
    pub key: &'static str,
    pub label: &'static str,
    /// text | password | select | readonly
    pub kind: &'static str,
    #[serde(default)]
    pub default: Option<String>,
    /// select 类型的可选项
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub hint: Option<String>,
    /// 只读展示字段（不写入 .env）
    #[serde(default)]
    pub readonly: bool,
    pub required: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppMeta {
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub params: Vec<AppParam>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct AppInstall {
    pub id: i64,
    pub app_key: String,
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInstallRequest {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub params: HashMap<String, String>,
    /// 允许端口外部访问（绑定 0.0.0.0 并放行防火墙）
    #[serde(default)]
    pub external_access: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUninstallRequest {
    pub id: i64,
}
