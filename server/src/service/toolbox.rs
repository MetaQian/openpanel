use std::path::{Path, PathBuf};

use sqlx::SqlitePool;

use crate::dto::{CacheCleanResult, CacheTarget, HostEntry};
use crate::error::{AppError, AppResult};

const DOWNLOADS_KEEP_DAYS: i64 = 1;
const CRON_EXEC_KEEP_DAYS: i64 = 30;
const OP_LOG_KEEP_DAYS: i64 = 90;

fn dir_stats(dir: &Path) -> (i64, i64) {
    let mut count = 0i64;
    let mut size = 0i64;
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return (0, 0),
    };
    for ent in rd.flatten() {
        if let Ok(meta) = ent.metadata() {
            if meta.is_file() {
                count += 1;
                size += meta.len() as i64;
            }
        }
    }
    (count, size)
}

/// 缓存项预览
pub async fn cache_preview(
    pool: &SqlitePool,
    data_dir: &Path,
) -> AppResult<Vec<CacheTarget>> {
    let (dl_count, dl_size) = dir_stats(&data_dir.join("downloads"));

    let cron: (i64, Option<i64>) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(length(output)), 0) FROM cron_executions
         WHERE started_at < datetime('now', ?)",
    )
    .bind(format!("-{CRON_EXEC_KEEP_DAYS} day"))
    .fetch_one(pool)
    .await?;

    let logs: (i64, Option<i64>) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(length(detail)), 0) FROM operation_logs
         WHERE created_at < datetime('now', ?)",
    )
    .bind(format!("-{OP_LOG_KEEP_DAYS} day"))
    .fetch_one(pool)
    .await?;

    Ok(vec![
        CacheTarget {
            key: "downloads".into(),
            label: format!("下载临时文件（{DOWNLOADS_KEEP_DAYS} 天前）"),
            count: dl_count,
            size_bytes: dl_size,
        },
        CacheTarget {
            key: "cron_executions".into(),
            label: format!("计划任务执行记录（{CRON_EXEC_KEEP_DAYS} 天前）"),
            count: cron.0,
            size_bytes: cron.1.unwrap_or(0),
        },
        CacheTarget {
            key: "operation_logs".into(),
            label: format!("操作日志（{OP_LOG_KEEP_DAYS} 天前）"),
            count: logs.0,
            size_bytes: logs.1.unwrap_or(0),
        },
    ])
}

/// 清理缓存，返回清理项与释放字节
pub async fn cache_clean(
    pool: &SqlitePool,
    data_dir: &Path,
    targets: &[String],
) -> AppResult<CacheCleanResult> {
    let mut cleaned = Vec::new();
    let mut freed = 0i64;

    if targets.iter().any(|t| t == "downloads") {
        let dir = data_dir.join("downloads");
        if dir.is_dir() {
            let cutoff = std::time::SystemTime::now()
                - std::time::Duration::from_secs((DOWNLOADS_KEEP_DAYS * 86400) as u64);
            let mut rd = tokio::fs::read_dir(&dir).await?;
            let mut removed = 0i64;
            while let Some(ent) = rd.next_entry().await? {
                let ok_old = ent
                    .metadata()
                    .await
                    .map(|m| {
                        m.modified()
                            .map(|t| t < cutoff)
                            .unwrap_or(false)
                    })
                    .unwrap_or(false);
                if ok_old {
                    if let Ok(meta) = ent.metadata().await {
                        freed += meta.len() as i64;
                    }
                    match tokio::fs::remove_file(ent.path()).await {
                        Ok(()) => removed += 1,
                        Err(e) => tracing::warn!(error = %e, "删除下载临时文件失败"),
                    }
                }
            }
            if removed > 0 {
                cleaned.push("downloads".into());
            }
        }
    }

    if targets.iter().any(|t| t == "cron_executions") {
        let r = sqlx::query(
            "DELETE FROM cron_executions WHERE started_at < datetime('now', ?)",
        )
        .bind(format!("-{CRON_EXEC_KEEP_DAYS} day"))
        .execute(pool)
        .await?;
        if r.rows_affected() > 0 {
            cleaned.push("cron_executions".into());
        }
    }

    if targets.iter().any(|t| t == "operation_logs") {
        let r = sqlx::query("DELETE FROM operation_logs WHERE created_at < datetime('now', ?)")
            .bind(format!("-{OP_LOG_KEEP_DAYS} day"))
            .execute(pool)
            .await?;
        if r.rows_affected() > 0 {
            cleaned.push("operation_logs".into());
        }
    }

    Ok(CacheCleanResult {
        cleaned,
        freed_bytes: freed,
    })
}

fn parse_hosts(text: &str) -> Vec<HostEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut cols = line.split_whitespace();
        let Some(ip) = cols.next() else { continue };
        let hostnames = cols.collect::<Vec<_>>().join(" ");
        entries.push(HostEntry {
            index: entries.len(),
            ip: ip.to_string(),
            hostnames,
        });
    }
    entries
}

pub async fn hosts_list() -> AppResult<Vec<HostEntry>> {
    let text = tokio::fs::read_to_string("/etc/hosts").await?;
    Ok(parse_hosts(&text))
}

fn validate_host_line(ip: &str, hostnames: &str) -> AppResult<()> {
    if ip.parse::<std::net::IpAddr>().is_err() {
        return Err(AppError::BadRequest(format!("非法 IP 地址: {ip}")));
    }
    let names: Vec<&str> = hostnames.split_whitespace().collect();
    if names.is_empty() {
        return Err(AppError::BadRequest("至少填写一个主机名".into()));
    }
    if names
        .iter()
        .any(|n| !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_'))
    {
        return Err(AppError::BadRequest("主机名仅支持字母、数字、. - _".into()));
    }
    Ok(())
}

pub async fn hosts_add(ip: &str, hostnames: &str) -> AppResult<()> {
    validate_host_line(ip.trim(), hostnames)?;
    let mut text = tokio::fs::read_to_string("/etc/hosts").await?;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("{}\t{}\n", ip.trim(), hostnames.trim()));
    write_hosts(&text).await?;
    tracing::info!("hosts 添加: {ip} {hostnames}");
    Ok(())
}

pub async fn hosts_remove(index: usize) -> AppResult<()> {
    let text = tokio::fs::read_to_string("/etc/hosts").await?;
    let entries = parse_hosts(&text);
    let Some(entry) = entries.into_iter().nth(index) else {
        return Err(AppError::BadRequest("索引不存在".into()));
    };
    // 删除匹配的非注释行
    let kept: Vec<String> = text
        .lines()
        .filter(|line| {
            let t = line.trim();
            !(t.starts_with(entry.ip.as_str()) && t.contains(entry.hostnames.split_whitespace().next().unwrap_or("")))
        })
        .map(|l| l.to_string())
        .collect();
    let mut out = kept.join("\n");
    out.push('\n');
    write_hosts(&out).await?;
    tracing::info!("hosts 删除: {} {}", entry.ip, entry.hostnames);
    Ok(())
}

async fn write_hosts(text: &str) -> AppResult<()> {
    let tmp = PathBuf::from("/etc/hosts.openpanel-tmp");
    tokio::fs::write(&tmp, text).await?;
    tokio::fs::rename(&tmp, "/etc/hosts").await?;
    Ok(())
}
