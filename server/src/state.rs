use std::sync::Arc;

use sqlx::SqlitePool;

use crate::config::Config;
use crate::db;
use crate::service::monitor::Monitor;
use crate::service::process::ProcessService;
use crate::service::docker::DockerService;
use crate::service::tasks::TaskStore;

/// 全局应用状态（Clone 共享）
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: SqlitePool,
    pub jwt_secret: Arc<String>,
    pub monitor: Arc<Monitor>,
    pub process: Arc<ProcessService>,
    pub tasks: Arc<TaskStore>,
    pub docker: Arc<DockerService>,
}

impl AppState {
    pub async fn init(config: Config) -> anyhow::Result<Self> {
        let jwt_secret = Arc::new(config.jwt_secret_key()?);
        let pool = db::init(&config.data_dir).await?;
        let monitor = Monitor::start().await?;
        let process = ProcessService::new()?;
        let tasks = TaskStore::new();
        let docker = DockerService::new(tasks.clone())?;
        Ok(Self {
            config: Arc::new(config),
            db: pool,
            jwt_secret,
            monitor: Arc::new(monitor),
            process: Arc::new(process),
            tasks,
            docker: Arc::new(docker),
        })
    }
}
