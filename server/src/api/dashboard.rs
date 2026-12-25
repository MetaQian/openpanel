use axum::extract::{Query, State};
use axum::Json;

use crate::dto::{
    DiskRow, HistoryDisk, HistoryDiskPoint, HistoryPoint, HistoryQuery, HistoryResponse, Overview,
    StatsRow,
};
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

/// GET /api/v1/dashboard/overview — 系统概览快照
pub async fn overview(
    State(_state): State<AppState>,
    _user: AuthUser,
) -> AppResult<Json<Overview>> {
    Ok(Json(_state.monitor.snapshot().await))
}

/// 支持的时间范围
const RANGES: [(&str, i64); 4] = [("1h", 3600), ("6h", 21600), ("24h", 86400), ("7d", 604800)];

/// GET /api/v1/dashboard/history?range=24h — 监控历史趋势（按桶聚合）
pub async fn history(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<HistoryQuery>,
) -> AppResult<Json<HistoryResponse>> {
    let range_key = q.range.as_deref().unwrap_or("24h");
    let (range, secs) = RANGES
        .iter()
        .find(|(k, _)| *k == range_key)
        .copied()
        .ok_or_else(|| {
            AppError::BadRequest(format!("不支持的时间范围: {range_key}（可选 1h/6h/24h/7d）"))
        })?;

    // 目标约 120 个数据点
    let bucket = (secs / 120).max(10);
    let now = chrono::Utc::now().timestamp();
    let start = now - secs;

    let rows = sqlx::query_as::<_, StatsRow>(
        "SELECT (ts / ?) * ? AS bucket,
                AVG(cpu) AS cpu, CAST(AVG(mem_used) AS INTEGER) AS mem_used,
                CAST(AVG(mem_total) AS INTEGER) AS mem_total, CAST(AVG(swap_used) AS INTEGER) AS swap_used,
                AVG(load1) AS load1, AVG(load5) AS load5,
                AVG(load15) AS load15, AVG(net_rx_rate) AS net_rx_rate, AVG(net_tx_rate) AS net_tx_rate
         FROM system_stats WHERE ts >= ?
         GROUP BY bucket ORDER BY bucket ASC",
    )
    .bind(bucket)
    .bind(bucket)
    .bind(start)
    .fetch_all(&state.db)
    .await?;

    let points = rows
        .into_iter()
        .map(|r| HistoryPoint {
            ts: r.bucket,
            cpu: r.cpu,
            mem_used: r.mem_used,
            mem_total: r.mem_total,
            swap_used: r.swap_used,
            load1: r.load1,
            load5: r.load5,
            load15: r.load15,
            net_rx_rate: r.net_rx_rate,
            net_tx_rate: r.net_tx_rate,
        })
        .collect();

    let disk_rows = sqlx::query_as::<_, DiskRow>(
        "SELECT mount, (ts / ?) * ? AS bucket, CAST(AVG(used) AS INTEGER) AS used, CAST(AVG(total) AS INTEGER) AS total
         FROM disk_stats WHERE ts >= ?
         GROUP BY mount, bucket ORDER BY mount, bucket ASC",
    )
    .bind(bucket)
    .bind(bucket)
    .bind(start)
    .fetch_all(&state.db)
    .await?;

    let mut disks: Vec<HistoryDisk> = Vec::new();
    for row in disk_rows {
        let point = HistoryDiskPoint {
            ts: row.bucket,
            used_percent: percent(row.used, row.total),
        };
        match disks.iter_mut().find(|d| d.mount == row.mount) {
            Some(disk) => disk.points.push(point),
            None => disks.push(HistoryDisk {
                mount: row.mount,
                total: row.total,
                points: vec![point],
            }),
        }
    }

    Ok(Json(HistoryResponse {
        range: range.to_string(),
        points,
        disks,
    }))
}

fn percent(used: i64, total: i64) -> f64 {
    if total <= 0 {
        0.0
    } else {
        ((used as f64 * 1000.0) / total as f64).round() / 10.0
    }
}
