use serde::{Deserialize, Serialize};

#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CronJob {
    pub id: i64,
    pub name: String,
    pub command: String,
    pub schedule: String,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub last_status: Option<String>,
    pub created_at: String,
}

#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CronExecution {
    pub id: i64,
    pub job_id: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub exit_code: Option<i32>,
    pub status: String,
    /// 列表查询为截断预览，详情为全文
    pub output_head: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CronJobCreateRequest {
    pub name: String,
    pub command: String,
    /// cron 表达式（5/6 字段）或 interval:<秒>
    pub schedule: String,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CronJobUpdateRequest {
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub schedule: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CronToggleRequest {
    pub enabled: bool,
}
