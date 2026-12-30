//! 运行环境（容器化应用运行时）DTO

use serde::{Deserialize, Serialize};

/// 环境变量键值对
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeEnvVar {
    pub key: String,
    pub value: String,
}

/// 运行环境详情
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeEnv {
    pub id: i64,
    pub name: String,
    /// node | python | java | go
    pub r#type: String,
    pub version: String,
    pub image: String,
    /// 源码/运行目录（宿主路径，容器内同路径挂载）
    pub source_dir: String,
    /// 启动命令（sh -c 执行，工作目录为 source_dir）
    pub run_cmd: String,
    /// 应用监听端口（宿主 127.0.0.1 同端口映射）
    pub port: u16,
    pub env: Vec<RuntimeEnvVar>,
    pub mount_dirs: Vec<String>,
    /// unless-stopped | always | no
    pub restart_policy: String,
    pub container_name: String,
    /// running | exited | missing | 其他容器状态
    pub status: String,
    /// 最近一次容器初始化失败原因（空表示无）
    pub last_error: String,
    pub created_at: String,
}

/// 创建/更新运行环境请求
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSaveRequest {
    pub name: String,
    pub r#type: String,
    #[serde(default)]
    pub version: String,
    pub source_dir: String,
    pub run_cmd: String,
    pub port: u16,
    #[serde(default)]
    pub env: Vec<RuntimeEnvVar>,
    #[serde(default)]
    pub mount_dirs: Vec<String>,
    #[serde(default)]
    pub restart_policy: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeActionRequest {
    pub action: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleRequest {
    pub pkg: String,
}

/// Node 已安装模块
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeModule {
    pub name: String,
    pub version: String,
}
