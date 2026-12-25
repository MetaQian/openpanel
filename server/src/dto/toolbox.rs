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
