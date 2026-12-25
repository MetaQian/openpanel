use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use sqlx::SqlitePool;
use tokio::sync::Semaphore;

use crate::dto::{CronExecution, CronJob, CronJobCreateRequest, CronJobUpdateRequest};
use crate::error::{AppError, AppResult};

const OUTPUT_CAP: usize = 64 * 1024;
const RUN_TIMEOUT: Duration = Duration::from_secs(600);
const TICK: Duration = Duration::from_secs(5);
const MAX_CONCURRENT: usize = 4;

/// 调度类型：cron 表达式 或 固定间隔
enum Kind {
    Cron {
        schedule: cron::Schedule,
        source: String,
    },
    Interval(u64),
}

/// 返回 (调度类型, 规范化后的存储表达式)
fn parse_schedule(spec: &str) -> AppResult<(Kind, String)> {
    let spec = spec.trim();
    if let Some(rest) = spec.strip_prefix("interval:") {
        let secs: u64 = rest
            .trim()
            .parse()
            .map_err(|_| AppError::BadRequest(format!("非法间隔: {spec}")))?;
        if secs < 5 {
            return Err(AppError::BadRequest("间隔最短 5 秒".into()));
        }
        return Ok((Kind::Interval(secs), spec.to_string()));
    }
    // 5 字段表达式补秒位（0 秒），统一为 6 字段
    let fields = spec.split_whitespace().count();
    let normalized = if fields == 5 {
        format!("0 {spec}")
    } else if fields == 6 {
        spec.to_string()
    } else {
        return Err(AppError::BadRequest(format!(
            "无法解析的调度表达式: {spec}"
        )));
    };
    let schedule: cron::Schedule = normalized
        .parse()
        .map_err(|e| AppError::BadRequest(format!("cron 表达式非法: {e}")))?;
    Ok((
        Kind::Cron {
            schedule,
            source: normalized.clone(),
        },
        normalized,
    ))
}

fn describe(kind: &Kind) -> String {
    match kind {
        Kind::Interval(secs) => format!("每 {secs} 秒"),
        Kind::Cron { source, .. } => source.clone(),
    }
}

/// 下次触发时间（相对上次运行/创建时间）
fn next_fire(kind: &Kind, base: DateTime<Utc>) -> DateTime<Utc> {
    match kind {
        Kind::Interval(secs) => base + chrono::Duration::seconds(*secs as i64),
        Kind::Cron { schedule, .. } => schedule
            .after(&base)
            .next()
            .unwrap_or_else(|| base + chrono::Duration::days(1)),
    }
}

pub async fn list_jobs(pool: &SqlitePool) -> AppResult<Vec<CronJob>> {
    let jobs = sqlx::query_as::<_, CronJob>(
        "SELECT id, name, command, schedule, enabled, last_run_at, last_status, created_at
         FROM cron_jobs ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    Ok(jobs)
}

pub async fn create_job(
    pool: &SqlitePool,
    req: &CronJobCreateRequest,
) -> AppResult<CronJob> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(AppError::BadRequest("任务名称不合法".into()));
    }
    if req.command.trim().is_empty() {
        return Err(AppError::BadRequest("命令不能为空".into()));
    }
    let (kind, normalized) = parse_schedule(&req.schedule)?;

    let id = sqlx::query(
        "INSERT INTO cron_jobs (name, command, schedule, enabled) VALUES (?, ?, ?, ?)",
    )
    .bind(name)
    .bind(req.command.trim())
    .bind(&normalized)
    .bind(req.enabled.unwrap_or(true))
    .execute(pool)
    .await
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            AppError::BadRequest("任务名称已存在".into())
        } else {
            AppError::Internal(e.into())
        }
    })?
    .last_insert_rowid();

    tracing::info!(name, schedule = %describe(&kind), "创建计划任务");
    get_job(pool, id).await
}

async fn get_job(pool: &SqlitePool, id: i64) -> AppResult<CronJob> {
    sqlx::query_as::<_, CronJob>(
        "SELECT id, name, command, schedule, enabled, last_run_at, last_status, created_at
         FROM cron_jobs WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("任务不存在".into()))
}

pub async fn update_job(
    pool: &SqlitePool,
    id: i64,
    req: &CronJobUpdateRequest,
) -> AppResult<CronJob> {
    let job = get_job(pool, id).await?;
    let mut command = job.command.clone();
    let mut schedule = job.schedule.clone();
    if let Some(c) = &req.command {
        if c.trim().is_empty() {
            return Err(AppError::BadRequest("命令不能为空".into()));
        }
        command = c.trim().to_string();
    }
    if let Some(s) = &req.schedule {
        let (_, normalized) = parse_schedule(s)?;
        schedule = normalized;
    }
    sqlx::query("UPDATE cron_jobs SET command = ?, schedule = ? WHERE id = ?")
        .bind(&command)
        .bind(&schedule)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(get_job(pool, id).await?)
}

pub async fn delete_job(pool: &SqlitePool, id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM cron_jobs WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM cron_executions WHERE job_id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    tracing::info!("删除计划任务: {id}");
    Ok(())
}

pub async fn set_enabled(pool: &SqlitePool, id: i64, enabled: bool) -> AppResult<()> {
    sqlx::query("UPDATE cron_jobs SET enabled = ? WHERE id = ?")
        .bind(enabled)
        .bind(id)
        .execute(pool)
        .await?;
    tracing::info!("计划任务 {id} enabled={enabled}");
    Ok(())
}

pub async fn list_executions(
    pool: &SqlitePool,
    job_id: i64,
    limit: u32,
) -> AppResult<Vec<CronExecution>> {
    let rows = sqlx::query_as::<_, CronExecution>(
        "SELECT id, job_id, started_at, finished_at, exit_code, status,
                substr(output, 1, 200) AS output_head
         FROM cron_executions WHERE job_id = ?
         ORDER BY id DESC LIMIT ?",
    )
    .bind(job_id)
    .bind(limit as i64)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn get_execution(pool: &SqlitePool, id: i64) -> AppResult<CronExecution> {
    sqlx::query_as::<_, CronExecution>(
        "SELECT id, job_id, started_at, finished_at, exit_code, status, output
         FROM cron_executions WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("执行记录不存在".into()))
}

/// 立即执行一次
pub async fn run_now(pool: &SqlitePool, id: i64) -> AppResult<i64> {
    let job = get_job(pool, id).await?;
    execute_job(pool, &job).await
}

/// 后台调度循环：每 5s 检查到期任务
pub fn spawn(pool: SqlitePool) {
    tokio::spawn(async move {
        let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT));
        let mut ticker = tokio::time::interval(TICK);
        loop {
            ticker.tick().await;
            let jobs = match list_jobs(&pool).await {
                Ok(j) => j,
                Err(e) => {
                    tracing::error!(error = %e, "读取计划任务失败");
                    continue;
                }
            };
            let now = Utc::now();
            for job in jobs.into_iter().filter(|j| j.enabled) {
                let base = job
                    .last_run_at
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|| {
                        DateTime::parse_from_rfc3339(&format!("{}Z", job.created_at.replace(' ', "T")))
                            .map(|d| d.with_timezone(&Utc))
                            .unwrap_or(now)
                    });
                let kind = match parse_schedule(&job.schedule) {
                    Ok((k, _)) => k,
                    Err(_) => continue,
                };
                if next_fire(&kind, base) > now {
                    continue;
                }
                // 先推进 last_run_at 防止重复触发
                let _ = sqlx::query("UPDATE cron_jobs SET last_run_at = ? WHERE id = ?")
                    .bind(now.to_rfc3339())
                    .bind(job.id)
                    .execute(&pool)
                    .await;
                let sem = semaphore.clone();
                let pool2 = pool.clone();
                tokio::spawn(async move {
                    let _permit = sem.acquire().await;
                    if let Err(e) = execute_job(&pool2, &job).await {
                        tracing::error!(error = %e, job = job.name, "计划任务执行失败");
                    }
                });
            }
        }
    });
}

/// 执行任务并记录
async fn execute_job(pool: &SqlitePool, job: &CronJob) -> AppResult<i64> {
    let started = Utc::now();
    let exec_id = sqlx::query(
        "INSERT INTO cron_executions (job_id, started_at, status) VALUES (?, ?, 'running')",
    )
    .bind(job.id)
    .bind(started.to_rfc3339())
    .execute(pool)
    .await?
    .last_insert_rowid();

    let outcome = tokio::time::timeout(
        RUN_TIMEOUT,
        tokio::process::Command::new("sh")
            .arg("-c")
            .arg(&job.command)
            .output(),
    )
    .await;

    let (status, exit_code, output) = match outcome {
        Ok(Ok(out)) => {
            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            let text: String = text.chars().take(OUTPUT_CAP).collect();
            (
                if out.status.success() {
                    "success".to_string()
                } else {
                    "failed".to_string()
                },
                out.status.code(),
                text,
            )
        }
        Ok(Err(e)) => ("failed".to_string(), None, format!("启动失败: {e}")),
        Err(_) => ("failed".to_string(), None, "执行超时（10 分钟）".to_string()),
    };

    let finished = Utc::now();
    sqlx::query(
        "UPDATE cron_executions SET finished_at = ?, exit_code = ?, output = ?, status = ?
         WHERE id = ?",
    )
    .bind(finished.to_rfc3339())
    .bind(exit_code)
    .bind(&output)
    .bind(&status)
    .bind(exec_id)
    .execute(pool)
    .await?;
    sqlx::query("UPDATE cron_jobs SET last_status = ? WHERE id = ?")
        .bind(&status)
        .bind(job.id)
        .execute(pool)
        .await?;

    tracing::info!(job = %job.name, status, exec = exec_id, "计划任务执行完成");
    Ok(exec_id)
}
