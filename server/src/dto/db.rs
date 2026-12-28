use serde::{Deserialize, Serialize};

/// 本地数据库实例（从运行中容器发现）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbInstanceDto {
    pub container_id: String,
    pub container_name: String,
    /// mysql | postgres | redis | mongodb
    pub engine: String,
    pub version: String,
    pub status: String,
    pub host_port: Option<u16>,
    /// 容器 env 中的 root 密码（仅展示给管理员）
    pub root_password: Option<String>,
}

/// 数据库 / Redis keyspace 条目
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbInfoDto {
    pub name: String,
    /// 系统库（information_schema / mysql 等）
    pub system: bool,
    pub detail: Option<String>,
}

/// 备份文件
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbBackupDto {
    pub name: String,
    pub size: u64,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbCreateRequest {
    pub name: String,
    /// MySQL 字符集（白名单校验），缺省 utf8mb4
    #[serde(default)]
    pub charset: Option<String>,
    /// MySQL 排序规则（白名单校验），缺省 utf8mb4_unicode_ci
    #[serde(default)]
    pub collation: Option<String>,
}

/// 数据库账号
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbAccountDto {
    pub name: String,
    /// mysql 的 user@host；redis 等无 host 概念时为 None
    pub host: Option<String>,
    /// 附加信息（redis 的 ACL 配置摘要）
    pub detail: Option<String>,
    /// 已授权的库（mysql 解析自 SHOW GRANTS）
    #[serde(default)]
    pub grants: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbAccountCreateRequest {
    pub name: String,
    pub password: String,
    /// mysql 专用，默认 %
    #[serde(default)]
    pub host: Option<String>,
    /// 创建后授权的全库（可选）
    #[serde(default)]
    pub grant_db: Option<String>,
}

/// 修改账号：重置密码；mysql 可附带授权库全量列表（diff 增删授权）
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbAccountUpdateRequest {
    pub password: String,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub grant_dbs: Option<Vec<String>>,
}

/// 从备份恢复
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbRestoreRequest {
    pub backup: String,
}
