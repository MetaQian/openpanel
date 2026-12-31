use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::services::{ServeDir, ServeFile};

use crate::error::{AppError, AppResult};
use crate::state::AppState;

pub mod auth;
pub mod appstore;
pub mod compose;
pub mod cron;
pub mod docker;
pub mod db;
pub mod firewall;
pub mod guide;
pub mod logs;
pub mod nginx;
pub mod process;
pub mod registry;
pub mod agent;
pub mod runtime;
pub mod snapshot;
pub mod update;
pub mod ssh;
pub mod ssl;
pub mod system;
pub mod toolbox;
pub mod files;
pub mod dashboard;
pub mod users;

/// 构建应用路由
pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .nest(
            "/auth",
            Router::new()
                .route("/status", get(auth::status))
                .route("/setup", post(auth::setup))
                .route("/login", post(auth::login))
                .route("/profile", get(auth::profile))
                .route("/logout", post(auth::logout))
                .route("/password", post(auth::change_password)),
        )
        .nest(
            "/users",
            Router::new()
                .route("/", get(users::list).post(users::create))
                .route(
                    "/{id}",
                    axum::routing::put(users::update).delete(users::delete),
                )
                .route("/{id}/password", post(users::reset_password)),
        )
        .nest(
            "/dashboard",
            Router::new()
                .route("/overview", get(dashboard::overview))
                .route("/history", get(dashboard::history)),
        )
        .nest(
            "/files",
            Router::new()
                .route("/list", get(files::list))
                .route("/read", get(files::read))
                .route("/write", post(files::write))
                .route("/mkdir", post(files::mkdir))
                .route("/rename", post(files::rename))
                .route("/delete", post(files::delete))
                .route("/chmod", post(files::chmod))
                .route(
                    "/upload",
                    post(files::upload).layer(axum::extract::DefaultBodyLimit::max(200 * 1024 * 1024)),
                )
                .route("/download", get(files::download)),
        )
        .route("/files/archive/compress", post(files::compress))
        .route("/files/archive/extract", post(files::extract))
        .route("/files/trash", get(files::trash_list).post(files::trash_move))
        .route("/files/trash/restore", post(files::trash_restore))
        .route("/files/trash/delete", post(files::trash_delete))
        .route("/files/trash/empty", post(files::trash_empty))
        .route("/system/info", get(system::info))
        .route("/system/hostname", post(system::set_hostname))
        .route("/system/timezone", post(system::set_timezone))
        .route("/system/network", get(system::network))
        .route("/system/disks", get(system::disks))
        .route("/system/restart", post(system::restart))
        .route("/model-accounts", get(agent::model_accounts_list).post(agent::model_accounts_upsert))
        .route("/model-accounts/fetch-models", post(agent::model_accounts_fetch_models))
        .route("/model-accounts/{id}", axum::routing::delete(agent::model_accounts_remove))
        .route("/agents", get(agent::agents_list).post(agent::agents_create))
        .route("/agents/{id}/model", axum::routing::put(agent::agents_update_model))
        .route("/agents/{id}/action", post(agent::agents_action))
        .route("/agents/{id}", axum::routing::delete(agent::agents_remove))
        .route("/registries", get(registry::list).post(registry::upsert))
        .route("/registries/{id}", axum::routing::delete(registry::remove))
        .route("/system/update/state", get(update::state))
        .route("/system/update/check", post(update::check))
        .route("/system/update/run", post(update::run))
        .route("/ssh/status", get(ssh::status))
        .route("/ssh/sessions", get(ssh::sessions))
        .route("/ssh/logins", get(ssh::logins))
        .route("/ssh/restart", post(ssh::restart))
        .route("/nginx/status", get(nginx::status))
        .route("/nginx/sites", get(nginx::list_sites).post(nginx::create_site))
        .route("/nginx/sites/{id}", axum::routing::delete(nginx::delete_site).put(nginx::update_site))
        .route("/nginx/sites/{id}/default", post(nginx::set_default))
        .route("/nginx/sites/{id}/logs", get(nginx::site_logs))
        .route(
            "/nginx/sites/{id}/conf",
            get(nginx::get_conf).put(nginx::put_conf),
        )
        .route("/nginx/certs", get(nginx::list_certs).post(nginx::create_cert))
        .route("/nginx/certs/{id}", axum::routing::delete(nginx::delete_cert))
        .route("/nginx/certs/acme/apply", post(ssl::acme_apply))
        .route("/runtimes", get(runtime::list).post(runtime::create))
        .route(
            "/runtimes/{id}",
            axum::routing::put(runtime::update).delete(runtime::remove),
        )
        .route("/runtimes/{id}/action", post(runtime::action))
        .route("/runtimes/{id}/logs", get(runtime::logs))
        .route(
            "/runtimes/{id}/modules",
            get(runtime::modules_list).post(runtime::modules_install),
        )
        .route("/runtimes/{id}/modules/uninstall", post(runtime::modules_uninstall))
        .route("/nginx/certs/acme/dns/prepare", post(ssl::dns_prepare))
        .route("/nginx/certs/acme/dns/verify", post(ssl::dns_verify))
        .route("/nginx/certs/{id}/renew", post(ssl::acme_renew))
        .route("/cron/jobs", get(cron::list).post(cron::create))
        .route(
            "/cron/jobs/{id}",
            axum::routing::delete(cron::remove).put(cron::update),
        )
        .route("/cron/jobs/{id}/toggle", post(cron::toggle))
        .route("/cron/jobs/{id}/run", post(cron::run))
        .route("/cron/jobs/{id}/executions", get(cron::executions))
        .route("/cron/executions/{id}", get(cron::execution_detail))
        .route(
            "/compose/projects",
            get(compose::list).post(compose::save),
        )
        .route(
            "/compose/projects/{name}/file",
            get(compose::read_file).post(compose::update_file),
        )
        .route("/compose/projects/{name}/validate", post(compose::validate))
        .route(
            "/compose/projects/{name}/env",
            get(compose::get_env).post(compose::put_env),
        )
        .route("/compose/projects/{name}/action", post(compose::action))
        .route("/compose/projects/{name}/logs", get(compose::logs))
        .route("/compose/projects/{name}", axum::routing::delete(compose::remove))
        .nest(
            "/process",
            Router::new()
                .route("/list", get(process::list))
                .route("/kill", post(process::kill))
                .route("/ports", get(process::ports)),
        )
        .route("/logs", get(logs::list))
        .route("/logs/website", get(logs::website))
        .route("/logs/system", get(logs::system))
        .route("/apps/catalog", get(appstore::catalog))
        .route("/apps/categories", get(appstore::categories))
        .route("/apps/template", get(appstore::template))
        .route("/apps/port-check", get(appstore::port_check))
        .route("/apps/sync", post(appstore::sync))
        .route("/apps/installed", get(appstore::installed))
        .route("/apps/install", post(appstore::install))
        .route("/apps/uninstall", post(appstore::uninstall))
        .route(
            "/settings/apps-registry",
            get(appstore::get_apps_registry).post(appstore::set_apps_registry),
        )
        .route("/toolbox/cache", get(toolbox::cache_preview))
        .route("/toolbox/cache/clean", post(toolbox::cache_clean))
        .route(
            "/toolbox/hosts",
            get(toolbox::hosts_list).post(toolbox::hosts_add),
        )
        .route("/toolbox/hosts/delete", post(toolbox::hosts_delete))
        .route("/snapshots", get(snapshot::list).post(snapshot::create))
        .route("/snapshots/{id}/download", get(snapshot::download))
        .route("/snapshots/{id}/restore", post(snapshot::restore))
        .route("/snapshots/{id}", axum::routing::delete(snapshot::remove))
        .route("/toolbox/dns", get(toolbox::dns_info).put(toolbox::dns_set))
        .route("/toolbox/swap", get(toolbox::swap_info))
        .route("/toolbox/swap/create", post(toolbox::swap_create))
        .route("/toolbox/swap/disable", post(toolbox::swap_disable))
        .route("/toolbox/swap/enable", post(toolbox::swap_enable))
        .route("/toolbox/swap/remove", post(toolbox::swap_remove))
        .route("/toolbox/time", get(toolbox::time_info))
        .route("/toolbox/time/ntp", post(toolbox::time_set_ntp))
        .route("/toolbox/time/set", post(toolbox::time_set))
        .route("/toolbox/fail2ban", get(toolbox::fail2ban_info))
        .route("/toolbox/fail2ban/install", post(toolbox::fail2ban_install))
        .route("/toolbox/fail2ban/action", post(toolbox::fail2ban_action))
        .route("/toolbox/fail2ban/config", post(toolbox::fail2ban_config))
        .route("/toolbox/fail2ban/unban", post(toolbox::fail2ban_unban))
        .nest(
            "/firewall",
            Router::new()
                .route("/status", get(firewall::status))
                .route("/rules", post(firewall::add_rule))
                .route("/rules/delete", post(firewall::delete_rule))
                .route("/active", post(firewall::set_active)),
        )
        .route("/databases", get(db::instances))
        .route("/databases/{id}/dbs", get(db::list_dbs).post(db::create_db))
        .route("/databases/{id}/dbs/{name}", axum::routing::delete(db::drop_db))
        .route("/databases/{id}/backup", post(db::backup))
        .route("/databases/{id}/restore", post(db::restore))
        .route("/databases/{id}/accounts", get(db::list_accounts).post(db::create_account))
        .route("/databases/{id}/accounts/{name}/grants", get(db::account_grants))
        .route(
            "/databases/{id}/accounts/{name}",
            axum::routing::put(db::update_account),
        )
        .route("/databases/{id}/accounts/{name}", axum::routing::delete(db::drop_account))
        .route("/databases/{id}/backups", get(db::list_backups))
        .route(
            "/databases/{id}/backups/{name}/download",
            get(db::download_backup),
        )
        .nest(
            "/docker",
            Router::new()
                .route("/status", get(docker::status))
                .route("/stats", get(docker::stats))
                .route("/config", get(docker::daemon_config).post(docker::save_daemon_config))
                .route("/config/raw", get(docker::daemon_raw).post(docker::save_daemon_raw))
                .route("/config/restart", post(docker::restart_docker))
                .route("/containers", get(docker::containers))
                .route("/containers/{id}/action", post(docker::action))
                .route("/containers/{id}/logs", get(docker::logs))
                .route("/containers/{id}/ws", get(docker::container_ws))
                .route("/images", get(docker::images))
                .route("/images/pull", post(docker::pull))
                .route("/images/{id}/delete", post(docker::image_delete))
                .route("/networks", get(docker::networks))
                .route("/volumes", get(docker::volumes).post(docker::volume_create))
                .route("/volumes/{name}/delete", post(docker::volume_delete)),
        )
        .route("/guide", get(guide::info))
        .route("/guide/install", post(guide::install))
        .route("/tasks/{id}", get(guide::task))
        .route(
            "/health",
            get(|| async {
                Json(json!({
                    "status": "ok",
                    "version": env!("CARGO_PKG_VERSION"),
                }))
            }),
        )
        // 未匹配的 API 路径返回 JSON 404（而不是落到 SPA fallback）
        .with_state(state.clone())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::operation_log::operation_log,
        ))
        .fallback(api_not_found);

    let mut app = Router::new().nest("/api/v1", api);

    // 静态资源 + SPA fallback（生产模式）
    if let Some(dir) = &state.config.static_dir {
        if dir.is_dir() {
            let index = dir.join("index.html");
            tracing::info!("启用静态资源托管: {}", dir.display());
            app = app.fallback_service(ServeDir::new(dir.clone()).fallback(ServeFile::new(index)));
        }
    }

    // 缓存策略：hash 资源长缓存，其余（index.html / SPA 路由 / API）不缓存，
    // 避免发版后浏览器拿旧 index.html 引用旧 bundle。
    // 必须放在 fallback_service 之后，否则不覆盖 SPA fallback
    app = app.layer(axum::middleware::from_fn(cache_control));

    app
}

/// 未匹配 API 的兜底：返回统一 404
async fn api_not_found() -> AppResult<Json<Value>> {
    Err(AppError::NotFound)
}

/// 缓存策略中间件：/assets/ 下的 hash 资源 immutable 长缓存；其余 no-cache
async fn cache_control(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = req.uri().path().to_string();
    let mut res = next.run(req).await;
    let cache = if path.starts_with("/assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    if let Ok(v) = axum::http::HeaderValue::from_str(cache) {
        res.headers_mut()
            .insert(axum::http::header::CACHE_CONTROL, v);
    }
    res
}
