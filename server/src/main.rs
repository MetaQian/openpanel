mod api;
mod config;
mod db;
mod dto;
mod error;
mod middleware;
mod service;
mod state;

use tower_http::cors::CorsLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = config::Config::load()?;
    // 快照恢复：启动时先应用待恢复内容（数据库替换 + 目录合并）
    service::snapshot::apply_pending_restore(&config.data_dir);
    let state = AppState::init(config).await?;

    // 更新检查：启动即查一次，之后每 6 小时
    service::update::spawn_periodic_check(state.db.clone());

    // 监控历史采样任务
    service::stats::spawn(
        state.db.clone(),
        state.monitor.clone(),
        state.config.monitor_retention_days,
        state.config.data_dir.clone(),
    );

    // 计划任务调度循环
    service::cron::spawn(state.db.clone());

    // 线上软件仓库周期同步（每 10 分钟；未配置则不启动）
    service::appstore::spawn_sync(
        state.db.clone(),
        state.config.apps_registry_url.clone(),
    );

    // SSL 证书自动续期（每 24 小时检查，到期前 30 天续期）
    service::acme::spawn_renewal(
        state.db.clone(),
        state.config.data_dir.clone(),
        state.config.acme_staging,
    );

    let addr = format!("{}:{}", state.config.host, state.config.port);
    let app = api::router(state).layer(CorsLayer::permissive());

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(
        "OpenPanel v{} 启动成功，访问地址: http://{} (按 Ctrl+C 退出)",
        env!("CARGO_PKG_VERSION"),
        listener.local_addr()?
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("收到退出信号，正在关闭服务...");
        })
        .await?;

    Ok(())
}
