//! 运行环境：容器化应用运行时（Node/Python/Java/Go）
//!
//! - 每个运行环境一个容器（openpanel-rt-<name>），restart policy 即进程守护
//! - 源码目录与容器内同路径挂载（保证应用内路径一致）
//! - 端口仅绑定 127.0.0.1，不暴露公网

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use bollard::models::{
    ContainerCreateBody, HostConfig, PortBinding, PortMap, RestartPolicy, RestartPolicyNameEnum,
};
use bollard::query_parameters::{
    CreateContainerOptions, CreateImageOptions, ListContainersOptions,
};
use futures_util::StreamExt;
use sqlx::SqlitePool;

use crate::dto::{RuntimeEnv, RuntimeEnvVar, RuntimeModule, RuntimeSaveRequest};
use crate::error::{AppError, AppResult};
use crate::service::docker::DockerService;
use crate::service::process;

/// 类型可选版本
pub fn type_versions(t: &str) -> &'static [&'static str] {
    match t {
        "node" => &["18", "20", "22"],
        "python" => &["3.10", "3.11", "3.12", "3.13"],
        "java" => &["8", "11", "17", "21"],
        "go" => &[""],
        _ => &[],
    }
}

pub fn type_default_cmd(t: &str) -> &'static str {
    match t {
        "node" => "npm start",
        "python" => "python main.py",
        "java" => "java -jar app.jar",
        "go" => "./app",
        _ => "",
    }
}

pub fn type_default_port(t: &str) -> u16 {
    match t {
        "node" => 3000,
        "python" => 8000,
        "java" | "go" => 8080,
        _ => 0,
    }
}

fn image_for(t: &str, version: &str) -> AppResult<String> {
    match t {
        "node" => Ok(format!("node:{version}-alpine")),
        "python" => Ok(format!("python:{version}-slim")),
        "java" => Ok(format!("eclipse-temurin:{version}-jre")),
        "go" => Ok("debian:bookworm-slim".into()),
        other => Err(AppError::BadRequest(format!("不支持的运行环境类型: {other}"))),
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    #[sqlx(rename = "type")]
    rtype: String,
    version: String,
    image: String,
    source_dir: String,
    run_cmd: String,
    port: i64,
    env: String,
    mount_dirs: String,
    restart_policy: String,
    container_name: String,
    last_error: String,
    created_at: String,
}

fn parse_env(raw: &str) -> Vec<RuntimeEnvVar> {
    serde_json::from_str(raw).unwrap_or_default()
}

fn to_dto(r: &Row, status: &str) -> RuntimeEnv {
    RuntimeEnv {
        id: r.id,
        name: r.name.clone(),
        r#type: r.rtype.clone(),
        version: r.version.clone(),
        image: r.image.clone(),
        source_dir: r.source_dir.clone(),
        run_cmd: r.run_cmd.clone(),
        port: r.port as u16,
        env: parse_env(&r.env),
        mount_dirs: serde_json::from_str(&r.mount_dirs).unwrap_or_default(),
        restart_policy: r.restart_policy.clone(),
        container_name: r.container_name.clone(),
        status: status.to_string(),
        last_error: r.last_error.clone(),
        created_at: r.created_at.clone(),
    }
}

async fn load_row(pool: &SqlitePool, id: i64) -> AppResult<Row> {
    sqlx::query_as::<_, Row>(
        "SELECT id, name, type, version, image, source_dir, run_cmd, port, env, mount_dirs, restart_policy, container_name, last_error, created_at FROM runtime_envs WHERE id = ?",
    )
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("运行环境不存在".into()))
}

/// 容器状态：running | exited | 其他容器状态 | missing（容器不存在）
async fn container_status(docker: &DockerService, names: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(list) = docker
        .client()
        .list_containers(Some(ListContainersOptions {
            all: true,
            ..Default::default()
        }))
        .await
    else {
        return out;
    };
    for c in list {
        let name = c
            .names
            .as_ref()
            .and_then(|n| n.first())
            .map(|s| s.trim_start_matches('/').to_string());
        let Some(name) = name else { continue };
        if !names.contains(&name) {
            continue;
        }
        let state = c
            .state
            .as_ref()
            .map(|s| format!("{s:?}").to_lowercase())
            .unwrap_or_else(|| "unknown".into());
        out.insert(name, state);
    }
    out
}

pub async fn list(docker: &DockerService, pool: &SqlitePool) -> AppResult<Vec<RuntimeEnv>> {
    let rows = sqlx::query_as::<_, Row>(
        "SELECT id, name, type, version, image, source_dir, run_cmd, port, env, mount_dirs, restart_policy, container_name, last_error, created_at FROM runtime_envs ORDER BY id",
    )
        .fetch_all(pool)
        .await?;
    let names: Vec<String> = rows.iter().map(|r| r.container_name.clone()).collect();
    let states = container_status(docker, &names).await;
    Ok(rows
        .iter()
        .map(|r| {
            let status = states
                .get(&r.container_name)
                .cloned()
                .unwrap_or_else(|| "missing".into());
            to_dto(r, &status)
        })
        .collect())
}

fn validate(req: &RuntimeSaveRequest) -> AppResult<()> {
    let name = req.name.trim();
    if name.is_empty()
        || name.len() > 63
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(AppError::BadRequest(
            "名称仅支持小写字母、数字与 -（不超过 63 位）".into(),
        ));
    }
    if type_versions(&req.r#type).is_empty() {
        return Err(AppError::BadRequest(format!(
            "不支持的运行环境类型: {}",
            req.r#type
        )));
    }
    if req.r#type != "go" && !type_versions(&req.r#type).contains(&req.version.as_str()) {
        return Err(AppError::BadRequest(format!(
            "{} 不支持版本 {}",
            req.r#type, req.version
        )));
    }
    if !req.source_dir.starts_with('/') {
        return Err(AppError::BadRequest("源码目录必须为绝对路径".into()));
    }
    if req.run_cmd.trim().is_empty() {
        return Err(AppError::BadRequest("启动命令不能为空".into()));
    }
    if req.port == 0 || req.port > 65535 {
        return Err(AppError::BadRequest("端口不合法".into()));
    }
    if !matches!(
        req.restart_policy.as_str(),
        "unless-stopped" | "always" | "no"
    ) {
        return Err(AppError::BadRequest(
            "守护策略仅支持 unless-stopped / always / no".into(),
        ));
    }
    for e in &req.env {
        if e.key.trim().is_empty() {
            return Err(AppError::BadRequest("环境变量名不能为空".into()));
        }
    }
    Ok(())
}

/// 挂载目录：源码目录必挂（容器内同路径），加上用户附加目录
fn mount_list(row: &Row) -> Vec<String> {
    let mut out = vec![row.source_dir.clone()];
    for d in serde_json::from_str::<Vec<String>>(&row.mount_dirs).unwrap_or_default() {
        if d.starts_with('/') && !out.contains(&d) && d != row.source_dir {
            out.push(d);
        }
    }
    out
}

/// 确保镜像存在（缺失时同步拉取）
async fn ensure_image(docker: &DockerService, image: &str) -> AppResult<()> {
    if docker
        .client()
        .inspect_image(image, None::<bollard::query_parameters::InspectImageOptions>)
        .await
        .is_ok()
    {
        return Ok(());
    }
    let options = CreateImageOptions {
        from_image: Some(image.to_string()),
        ..Default::default()
    };
    let mut stream = docker.client().create_image(Some(options), None, None);
    while let Some(item) = stream.next().await {
        let info = item.map_err(|e| AppError::Internal(anyhow::anyhow!("拉取镜像失败: {e}")))?;
        if let Some(detail) = &info.error_detail {
            return Err(AppError::Internal(anyhow::anyhow!(
                "拉取镜像失败: {:?}",
                detail.message
            )));
        }
    }
    Ok(())
}

/// 创建/重建容器
async fn provision(docker: &DockerService, row: &Row) -> AppResult<()> {
    ensure_image(docker, &row.image).await?;
    let mut port_bindings: PortMap = HashMap::new();
    port_bindings.insert(
        format!("{}/tcp", row.port),
        Some(vec![PortBinding {
            host_ip: Some("127.0.0.1".into()),
            host_port: Some(row.port.to_string()),
        }]),
    );
    let host_config = HostConfig {
        // bind 格式为 宿主路径:容器路径；只给路径会被 docker 当作匿名卷声明
        binds: Some(
            mount_list(row)
                .into_iter()
                .map(|d| format!("{d}:{d}"))
                .collect(),
        ),
        port_bindings: Some(port_bindings),
        restart_policy: Some(RestartPolicy {
            name: Some(match row.restart_policy.as_str() {
                "always" => RestartPolicyNameEnum::ALWAYS,
                "no" => RestartPolicyNameEnum::NO,
                _ => RestartPolicyNameEnum::UNLESS_STOPPED,
            }),
            maximum_retry_count: None,
        }),
        ..Default::default()
    };
    let env: Vec<String> = parse_env(&row.env)
        .into_iter()
        .map(|e| format!("{}={}", e.key, e.value))
        .collect();
    let body = ContainerCreateBody {
        image: Some(row.image.clone()),
        cmd: Some(vec![
            "sh".to_string(),
            "-c".to_string(),
            row.run_cmd.clone(),
        ]),
        env: Some(env),
        working_dir: Some(row.source_dir.clone()),
        host_config: Some(host_config),
        ..Default::default()
    };
    docker
        .client()
        .create_container(
            Some(CreateContainerOptions {
                name: Some(row.container_name.clone()),
                ..Default::default()
            }),
            body,
        )
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("创建容器失败: {e}")))?;
    docker
        .client()
        .start_container(&row.container_name, None)
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("启动容器失败: {e}")))?;
    Ok(())
}

fn spawn_provision(docker: Arc<DockerService>, pool: SqlitePool, id: i64) {
    tokio::spawn(async move {
        let Ok(row) = load_row(&pool, id).await else {
            return;
        };
        match provision(&docker, &row).await {
            Ok(()) => {
                let _ = sqlx::query("UPDATE runtime_envs SET last_error = '' WHERE id = ?")
                    .bind(id)
                    .execute(&pool)
                    .await;
            }
            Err(e) => {
                let detail = e.detail();
                tracing::error!("运行环境 {} 容器初始化失败: {}", row.name, detail);
                let _ =
                    sqlx::query("UPDATE runtime_envs SET last_error = ? WHERE id = ?")
                        .bind(detail)
                        .bind(id)
                        .execute(&pool)
                        .await;
            }
        }
    });
}

pub async fn create(
    docker: &Arc<DockerService>,
    pool: &SqlitePool,
    req: &RuntimeSaveRequest,
) -> AppResult<RuntimeEnv> {
    validate(req)?;
    let name = req.name.trim();
    let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM runtime_envs WHERE name = ?")
        .bind(name)
        .fetch_one(pool)
        .await?;
    if exists.0 > 0 {
        return Err(AppError::BadRequest("运行环境名称已存在".into()));
    }
    if process::port_conflict(req.port, "127.0.0.1").is_some() {
        return Err(AppError::BadRequest(format!(
            "端口 {}（127.0.0.1）已被占用",
            req.port
        )));
    }
    let image = image_for(&req.r#type, &req.version)?;
    let container_name = format!("openpanel-rt-{name}");
    let env_json = serde_json::to_string(&req.env).unwrap_or_else(|_| "[]".into());
    let mount_json = serde_json::to_string(&req.mount_dirs).unwrap_or_else(|_| "[]".into());
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO runtime_envs (name, type, version, image, source_dir, run_cmd, port, env, mount_dirs, restart_policy, container_name)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(name)
    .bind(&req.r#type)
    .bind(&req.version)
    .bind(&image)
    .bind(req.source_dir.trim())
    .bind(req.run_cmd.trim())
    .bind(req.port as i64)
    .bind(&env_json)
    .bind(&mount_json)
    .bind(&req.restart_policy)
    .bind(&container_name)
    .fetch_one(pool)
    .await?;
    let _ = tokio::fs::create_dir_all(req.source_dir.trim()).await;
    spawn_provision(Arc::clone(docker), pool.clone(), id);
    let row = load_row(pool, id).await?;
    Ok(to_dto(&row, "missing"))
}

pub async fn update(
    docker: &Arc<DockerService>,
    pool: &SqlitePool,
    id: i64,
    req: &RuntimeSaveRequest,
) -> AppResult<RuntimeEnv> {
    validate(req)?;
    let old = load_row(pool, id).await?;
    let name = req.name.trim();
    if name != old.name {
        let exists: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM runtime_envs WHERE name = ? AND id <> ?")
                .bind(name)
                .bind(id)
                .fetch_one(pool)
                .await?;
        if exists.0 > 0 {
            return Err(AppError::BadRequest("运行环境名称已存在".into()));
        }
    }
    if req.port as i64 != old.port && process::port_conflict(req.port, "127.0.0.1").is_some() {
        return Err(AppError::BadRequest(format!(
            "端口 {}（127.0.0.1）已被占用",
            req.port
        )));
    }
    let image = image_for(&req.r#type, &req.version)?;
    let container_name = format!("openpanel-rt-{name}");
    let env_json = serde_json::to_string(&req.env).unwrap_or_else(|_| "[]".into());
    let mount_json = serde_json::to_string(&req.mount_dirs).unwrap_or_else(|_| "[]".into());
    sqlx::query(
        "UPDATE runtime_envs SET name=?, type=?, version=?, image=?, source_dir=?, run_cmd=?, port=?, env=?, mount_dirs=?, restart_policy=?, container_name=? WHERE id=?",
    )
    .bind(name)
    .bind(&req.r#type)
    .bind(&req.version)
    .bind(&image)
    .bind(req.source_dir.trim())
    .bind(req.run_cmd.trim())
    .bind(req.port as i64)
    .bind(&env_json)
    .bind(&mount_json)
    .bind(&req.restart_policy)
    .bind(&container_name)
    .bind(id)
    .execute(pool)
    .await?;
    let _ = tokio::fs::create_dir_all(req.source_dir.trim()).await;
    // 配置变更需重建容器（端口/挂载/命令/环境变量都在创建时固化）
    if container_name != old.container_name {
        let _ = docker
            .container_action(&old.container_name, "remove", true)
            .await;
    }
    spawn_provision(Arc::clone(docker), pool.clone(), id);
    let row = load_row(pool, id).await?;
    Ok(to_dto(&row, "missing"))
}

pub async fn action(
    docker: &DockerService,
    pool: &SqlitePool,
    id: i64,
    action: &str,
) -> AppResult<()> {
    let row = load_row(pool, id).await?;
    let states = container_status(docker, &[row.container_name.clone()]).await;
    if action == "start" && !states.contains_key(&row.container_name) {
        // 容器尚未创建（初始化失败等）：按当前配置重建
        return provision(docker, &row).await;
    }
    docker
        .container_action(&row.container_name, action, action == "stop")
        .await
}

pub async fn remove(docker: &DockerService, pool: &SqlitePool, id: i64) -> AppResult<()> {
    let row = load_row(pool, id).await?;
    let _ = docker
        .container_action(&row.container_name, "remove", true)
        .await;
    sqlx::query("DELETE FROM runtime_envs WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn logs(
    docker: &DockerService,
    pool: &SqlitePool,
    id: i64,
    tail: &str,
) -> AppResult<String> {
    let row = load_row(pool, id).await?;
    docker.logs(&row.container_name, tail).await
}

// ---------------------------------------------------------------------------
// Node 模块管理（npm）
// ---------------------------------------------------------------------------

async fn npm_exec(row: &Row, args: &[&str]) -> AppResult<String> {
    use tokio::process::Command;
    let mut cmd = Command::new("docker");
    cmd.arg("exec")
        .arg("-w")
        .arg(&row.source_dir)
        .arg(&row.container_name)
        .args(args);
    let out = tokio::time::timeout(Duration::from_secs(300), cmd.output())
        .await
        .map_err(|_| AppError::BadRequest("命令执行超时（300s）".into()))?
        .map_err(|e| AppError::Internal(anyhow::anyhow!("docker exec 失败: {e}")))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::BadRequest(if err.is_empty() {
            format!("命令执行失败: {}", args.join(" "))
        } else {
            err
        }));
    }
    Ok(text)
}

fn require_node(row: &Row) -> AppResult<()> {
    if row.rtype != "node" {
        return Err(AppError::BadRequest("模块管理仅支持 Node 运行环境".into()));
    }
    Ok(())
}

pub async fn modules_list(pool: &SqlitePool, id: i64) -> AppResult<Vec<RuntimeModule>> {
    let row = load_row(pool, id).await?;
    require_node(&row)?;
    let out = npm_exec(&row, &["npm", "ls", "--depth=0", "--json"]).await?;
    let v: serde_json::Value = serde_json::from_str(&out)
        .map_err(|_| AppError::Internal(anyhow::anyhow!("npm ls 输出解析失败")))?;
    let mut list = Vec::new();
    if let Some(deps) = v["dependencies"].as_object() {
        for (name, info) in deps {
            list.push(RuntimeModule {
                name: name.clone(),
                version: info["version"].as_str().unwrap_or("").to_string(),
            });
        }
    }
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}

fn valid_pkg(pkg: &str) -> AppResult<String> {
    let p = pkg.trim();
    if p.is_empty() || p.len() > 214 || p.chars().any(|c| c.is_whitespace()) || p.starts_with('-')
    {
        return Err(AppError::BadRequest("模块名不合法".into()));
    }
    Ok(p.to_string())
}

/// 取输出尾部（npm 输出可能很长，保留最后 2000 字符）
fn tail_str(s: &str) -> String {
    s.chars().rev().take(2000).collect::<Vec<_>>().into_iter().rev().collect()
}

pub async fn modules_install(pool: &SqlitePool, id: i64, pkg: &str) -> AppResult<String> {
    let row = load_row(pool, id).await?;
    require_node(&row)?;
    let pkg = valid_pkg(pkg)?;
    let out = npm_exec(&row, &["npm", "install", "--save", &pkg]).await?;
    Ok(tail_str(&out))
}

pub async fn modules_uninstall(pool: &SqlitePool, id: i64, pkg: &str) -> AppResult<String> {
    let row = load_row(pool, id).await?;
    require_node(&row)?;
    let pkg = valid_pkg(pkg)?;
    let out = npm_exec(&row, &["npm", "uninstall", &pkg]).await?;
    Ok(tail_str(&out))
}
