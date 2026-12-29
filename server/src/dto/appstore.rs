use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppParam {
    pub key: String,
    pub label: String,
    /// text | password | select | readonly
    pub kind: String,
    #[serde(default)]
    pub default: Option<String>,
    /// select 类型的可选项
    #[serde(default = "default_options")]
    pub options: Vec<String>,
    #[serde(default)]
    pub hint: Option<String>,
    /// 只读展示字段（不写入 .env）
    #[serde(default = "default_false")]
    pub readonly: bool,
    pub required: bool,
}

fn default_options() -> Vec<String> {
    Vec::new()
}
fn default_false() -> bool {
    false
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppMeta {
    pub key: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub params: Vec<AppParam>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct AppInstall {
    pub id: i64,
    pub app_key: String,
    pub name: String,
    pub created_at: String,
    /// 安装参数中的版本（IMAGE_VERSION），不透出密码等敏感参数
    pub version: Option<String>,
    /// 主机端口（HOST_PORT）
    pub host_port: Option<u16>,
    /// 是否允许外部访问
    pub external_access: bool,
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
    /// 安装时自定义 compose（覆盖模板；占位符仍须在参数中有值）
    #[serde(default)]
    pub compose_override: Option<String>,
    /// CPU 限制（核心数，0 表示不限制）
    #[serde(default)]
    pub cpu_limit: u32,
    /// 内存限制（MB，0 表示不限制）
    #[serde(default)]
    pub mem_limit_mb: u64,
    /// 启动前拉取镜像
    #[serde(default = "default_true")]
    pub pull_image: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUninstallRequest {
    pub id: i64,
}
