//! 镜像仓库凭证 DTO

use serde::{Deserialize, Serialize};

#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryCredential {
    pub id: i64,
    /// 仓库主机（如 registry.example.com，可带端口）
    pub registry: String,
    pub username: String,
    pub password: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryUpsertRequest {
    pub registry: String,
    pub username: String,
    pub password: String,
}
