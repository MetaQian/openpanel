use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions};

/// 初始化 SQLite 连接池并执行迁移
pub async fn init(data_dir: &Path) -> anyhow::Result<SqlitePool> {
    let db_path = data_dir.join("openpanel.db");
    let url = format!("sqlite://{}?mode=rwc", db_path.display());

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&url)
        .await
        .with_context(|| format!("连接数据库失败: {}", db_path.display()))?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("执行数据库迁移失败")?;

    tracing::info!("数据库就绪: {}", db_path.display());
    Ok(pool)
}
