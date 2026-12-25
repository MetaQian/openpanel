use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use sqlx::SqlitePool;

use crate::dto::Overview;
use crate::service::monitor::Monitor;

/// 采样间隔（秒）
const SAMPLE_INTERVAL: u64 = 10;
/// 保留清理周期（秒）
const PURGE_INTERVAL: u64 = 3600;

/// 启动监控历史采样任务：每 10s 写入一条聚合样本，并按保留天数清理旧数据
pub fn spawn(pool: SqlitePool, monitor: Arc<Monitor>, retention_days: u64, data_dir: std::path::PathBuf) {
    tokio::spawn(async move {
        purge(&pool, retention_days, &data_dir).await;

        let mut sample_ticker = tokio::time::interval(Duration::from_secs(SAMPLE_INTERVAL));
        let mut purge_ticker = tokio::time::interval(Duration::from_secs(PURGE_INTERVAL));
        // 跳过立即触发的首个 tick
        sample_ticker.tick().await;
        purge_ticker.tick().await;

        let mut last: Option<Overview> = None;
        let mut last_ts: i64 = 0;

        loop {
            tokio::select! {
                _ = sample_ticker.tick() => {
                    let overview = monitor.snapshot().await;
                    let now = Utc::now().timestamp();
                    let (rx_rate, tx_rate) = match &last {
                        Some(prev) => {
                            let dt = (now - last_ts).max(1) as f64;
                            (
                                delta(&overview.network.total_received, &prev.network.total_received) as f64 / dt,
                                delta(&overview.network.total_transmitted, &prev.network.total_transmitted) as f64 / dt,
                            )
                        }
                        None => (0.0, 0.0),
                    };
                    if let Err(e) = insert_sample(&pool, &overview, now, rx_rate, tx_rate).await {
                        tracing::error!(error = %e, "写入监控采样失败");
                    }
                    last = Some(overview);
                    last_ts = now;
                }
                _ = purge_ticker.tick() => {
                    purge(&pool, retention_days, &data_dir).await;
                }
            }
        }
    });
}

fn delta(cur: &u64, prev: &u64) -> u64 {
    if *cur >= *prev {
        *cur - *prev
    } else {
        // 计数器重置（如重启），本周期速率记 0
        0
    }
}

async fn insert_sample(pool: &SqlitePool, ov: &Overview, ts: i64, rx_rate: f64, tx_rate: f64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO system_stats (ts, cpu, mem_used, mem_total, swap_used, load1, load5, load15, net_rx_rate, net_tx_rate)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(ts)
    .bind(ov.cpu.usage_percent)
    .bind(ov.memory.used as i64)
    .bind(ov.memory.total as i64)
    .bind(ov.memory.swap_used as i64)
    .bind(ov.cpu.load_avg[0])
    .bind(ov.cpu.load_avg[1])
    .bind(ov.cpu.load_avg[2])
    .bind(rx_rate)
    .bind(tx_rate)
    .execute(pool)
    .await?;

    for disk in &ov.disks {
        sqlx::query("INSERT INTO disk_stats (ts, mount, used, total) VALUES (?, ?, ?, ?)")
            .bind(ts)
            .bind(&disk.mount_point)
            .bind(disk.used as i64)
            .bind(disk.total as i64)
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// 清理过期采样与过期下载临时文件
async fn purge(pool: &SqlitePool, retention_days: u64, data_dir: &std::path::Path) {
    let cutoff = Utc::now().timestamp() - retention_days.saturating_mul(86400) as i64;
    if let Err(e) = sqlx::query("DELETE FROM system_stats WHERE ts < ?").bind(cutoff).execute(pool).await {
        tracing::error!(error = %e, "清理 system_stats 失败");
    }
    if let Err(e) = sqlx::query("DELETE FROM disk_stats WHERE ts < ?").bind(cutoff).execute(pool).await {
        tracing::error!(error = %e, "清理 disk_stats 失败");
    }

    // 清理 1 小时前的下载临时文件
    let downloads = data_dir.join("downloads");
    let expire = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    if let Ok(mut rd) = tokio::fs::read_dir(&downloads).await {
        while let Ok(Some(ent)) = rd.next_entry().await {
            let ok_mtime = ent
                .metadata()
                .await
                .map(|m| m.modified().map(|t| t < expire).unwrap_or(false))
                .unwrap_or(false);
            if ok_mtime {
                let _ = tokio::fs::remove_file(ent.path()).await;
            }
        }
    }
}

