use serde::{Deserialize, Serialize};

/// 历史趋势查询参数
#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    /// 时间范围：1h / 6h / 24h / 7d
    #[serde(default)]
    pub range: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResponse {
    pub range: String,
    pub points: Vec<HistoryPoint>,
    pub disks: Vec<HistoryDisk>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPoint {
    pub ts: i64,
    pub cpu: f64,
    pub mem_used: i64,
    pub mem_total: i64,
    pub swap_used: i64,
    pub load1: f64,
    pub load5: f64,
    pub load15: f64,
    /// 字节/秒
    pub net_rx_rate: f64,
    pub net_tx_rate: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDisk {
    pub mount: String,
    pub total: i64,
    pub points: Vec<HistoryDiskPoint>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDiskPoint {
    pub ts: i64,
    pub used_percent: f64,
}

/// 聚合查询中间行
#[derive(sqlx::FromRow)]
pub struct StatsRow {
    pub bucket: i64,
    pub cpu: f64,
    pub mem_used: i64,
    pub mem_total: i64,
    pub swap_used: i64,
    pub load1: f64,
    pub load5: f64,
    pub load15: f64,
    pub net_rx_rate: f64,
    pub net_tx_rate: f64,
}

#[derive(sqlx::FromRow)]
pub struct DiskRow {
    pub mount: String,
    pub bucket: i64,
    pub used: i64,
    pub total: i64,
}
