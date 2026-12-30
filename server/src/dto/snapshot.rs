//! 快照备份 DTO

use serde::{Deserialize, Serialize};

#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: i64,
    pub name: String,
    pub note: String,
    pub size: i64,
    pub version: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotCreateRequest {
    #[serde(default)]
    pub note: String,
}
