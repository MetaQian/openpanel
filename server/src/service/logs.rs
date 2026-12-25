use sqlx::SqlitePool;

use crate::dto::{LogEntry, LogListResponse, LogQuery};
use crate::error::AppResult;
use crate::service::nginx;
use std::path::PathBuf;

/// 按条件拼接 WHERE 子句（QueryBuilder 防注入）
fn append_filters(qb: &mut sqlx::QueryBuilder<sqlx::Sqlite>, q: &LogQuery) {
    let module = q.module.as_deref().filter(|m| !m.is_empty());
    let keyword = q.keyword.as_deref().filter(|k| !k.is_empty());
    if module.is_none() && keyword.is_none() {
        return;
    }
    qb.push(" WHERE ");
    let mut first = true;
    if let Some(module) = module {
        qb.push(if first { "module = " } else { " AND module = " });
        first = false;
        qb.push_bind(module);
    }
    if let Some(keyword) = keyword {
        let like = format!("%{keyword}%");
        if first {
            qb.push("(username LIKE ");
        } else {
            qb.push(" AND (username LIKE ");
        }
        qb.push_bind(like.clone());
        qb.push(" OR detail LIKE ");
        qb.push_bind(like.clone());
        qb.push(" OR module LIKE ");
        qb.push_bind(like);
        qb.push(")");
    }
}

pub async fn query(pool: &SqlitePool, q: &LogQuery) -> AppResult<LogListResponse> {
    let page = q.page.max(1);
    let page_size = q.page_size.clamp(1, 200);
    let offset = ((page - 1) * page_size) as i64;

    let mut count_qb = sqlx::QueryBuilder::new("SELECT COUNT(*) FROM operation_logs");
    append_filters(&mut count_qb, q);
    let total: (i64,) = count_qb.build_query_as().fetch_one(pool).await?;

    let mut list_qb = sqlx::QueryBuilder::new(
        "SELECT id, username, module, action, detail, ip, status, duration_ms, created_at
         FROM operation_logs",
    );
    append_filters(&mut list_qb, q);
    list_qb.push(" ORDER BY id DESC LIMIT ");
    list_qb.push_bind(page_size as i64);
    list_qb.push(" OFFSET ");
    list_qb.push_bind(offset);
    let items = list_qb.build_query_as::<LogEntry>().fetch_all(pool).await?;

    Ok(LogListResponse {
        items,
        total: total.0 as u32,
        page,
        page_size,
    })
}

/// 网站访问/错误日志尾部
pub async fn website_log(
    pool: &SqlitePool,
    site: &str,
    kind: &str,
    lines: u32,
) -> AppResult<String> {
    if kind != "access" && kind != "error" {
        return Err(crate::error::AppError::BadRequest(
            "日志类型仅支持 access 或 error".into(),
        ));
    }
    let valid = !site.is_empty()
        && site.len() <= 64
        && site
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return Err(crate::error::AppError::BadRequest(
            "非法站点名称".into(),
        ));
    }
    let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM websites WHERE name = ?")
        .bind(site)
        .fetch_one(pool)
        .await?;
    if exists.0 == 0 {
        return Err(crate::error::AppError::BadRequest(
            "站点不存在".into(),
        ));
    }
    let path = PathBuf::from(format!("/var/log/nginx/openpanel-{site}.{kind}.log"));
    nginx::tail_file(&path, lines.clamp(1, 2000)).await
}

/// 面板系统日志（journald，仅 Linux systemd）
pub async fn system_log(lines: u32) -> AppResult<String> {
    #[cfg(target_os = "linux")]
    {
        let out = tokio::process::Command::new("journalctl")
            .args([
                "-u",
                "openpanel",
                "-n",
                &lines.clamp(1, 2000).to_string(),
                "--no-pager",
                "-o",
                "short-iso",
            ])
            .output()
            .await
            .map_err(|e| crate::error::AppError::BadRequest(format!("执行 journalctl 失败: {e}")))?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = lines;
        Err(crate::error::AppError::BadRequest(
            "系统日志仅支持 Linux systemd 环境".into(),
        ))
    }
}
