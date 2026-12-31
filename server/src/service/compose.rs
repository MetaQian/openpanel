use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sqlx::SqlitePool;

use crate::dto::ComposeProject;
use crate::error::{AppError, AppResult};
use crate::service::process;
use crate::service::system::run;
use crate::service::tasks::TaskStore;

fn sanitize_name(name: &str) -> AppResult<String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(name.into())
    } else {
        Err(AppError::BadRequest(
            "编排名称仅支持字母、数字、- 与 _（不超过 64 位）".into(),
        ))
    }
}

fn project_dir(data_dir: &Path, name: &str) -> AppResult<PathBuf> {
    let name = sanitize_name(name)?;
    Ok(data_dir.join("compose").join(name))
}

fn compose_file(dir: &Path) -> PathBuf {
    dir.join("docker-compose.yml")
}

/// 项目列表：本地目录 + `docker compose ls` 运行状态
pub async fn list(data_dir: &Path, pool: &SqlitePool) -> AppResult<Vec<ComposeProject>> {
    let root = data_dir.join("compose");
    let mut names: Vec<String> = Vec::new();
    if let Ok(mut rd) = tokio::fs::read_dir(&root).await {
        while let Some(ent) = rd.next_entry().await? {
            if ent.path().is_dir() {
                names.push(ent.file_name().to_string_lossy().into_owned());
            }
        }
    }
    names.sort();

    let ls_text = run("docker", &["compose", "ls", "--format", "json", "--all"])
        .await
        .unwrap_or_else(|_| "[]".into());
    let mut runtime: Vec<(String, String, u32)> = Vec::new();
    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&ls_text) {
        if let Some(arr) = parsed.as_array() {
            for item in arr {
                runtime.push((
                    item["Name"].as_str().unwrap_or_default().to_string(),
                    item["Status"].as_str().unwrap_or_default().to_string(),
                    item["Running"].as_u64().unwrap_or(0) as u32,
                ));
            }
        }
    }

    let mut projects = Vec::new();
    // 软件商店安装记录：name -> app_key，用于区分编排来源
    let app_map: std::collections::HashMap<String, String> =
        sqlx::query_as::<_, (String, String)>("SELECT name, app_key FROM app_installs")
            .fetch_all(pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect();
    // 智能体项目：agents.name -> compose 项目名 agent-<name>
    let agent_projects: std::collections::HashSet<String> =
        sqlx::query_as::<_, (String,)>("SELECT name FROM agents")
            .fetch_all(pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|(n,)| format!("agent-{n}"))
            .collect();
    for name in names {
        let dir = root.join(&name);
        // 无编排文件的空目录不算项目
        if !compose_file(&dir).is_file() {
            continue;
        }
        // compose ls 的 Status 形如 "running(1)"，拆出基础状态与运行数
        let (status, running) = match runtime.iter().find(|(n, _, _)| *n == name) {
            Some((_, s, r)) => {
                let (base, paren) = match s.split_once('(') {
                    Some((b, rest)) => (
                        b.trim().to_string(),
                        rest.trim_end_matches(')').parse::<u32>().ok(),
                    ),
                    None => (s.trim().to_string(), None),
                };
                (base, paren.unwrap_or(*r))
            }
            None => ("stopped".to_string(), 0),
        };
        projects.push(ComposeProject {
            name: name.clone(),
            status,
            running,
            dir: dir.to_string_lossy().into_owned(),
            file_exists: true,
            source: if app_map.contains_key(&name) {
                "appstore".to_string()
            } else if agent_projects.contains(&name) {
                "agent".to_string()
            } else {
                "manual".to_string()
            },
            app_key: app_map.get(&name).cloned(),
        });
    }
    Ok(projects)
}

/// 保存 YAML 并校验（docker compose config -q），失败回滚
/// 本项目容器 pid（端口校验时排除自身占用）
async fn project_pids(name: &str) -> Vec<u32> {
    let ids = docker_stdout(&[
        "ps",
        "-aq",
        "--filter",
        &format!("label=com.docker.compose.project={name}"),
    ])
    .await;
    let mut pids = Vec::new();
    for id in ids.lines() {
        let pid = docker_stdout(&["inspect", "--format", "{{.State.Pid}}", id.trim()])
            .await
            .trim()
            .parse::<u32>()
            .unwrap_or(0);
        if pid != 0 {
            pids.push(pid);
        }
    }
    pids
}

/// 解析 compose 实际绑定的主机端口（docker compose config --format json）
async fn resolved_host_ports(dir: &Path, file: &Path) -> Vec<(String, u16)> {
    let Ok(out) = tokio::process::Command::new("docker")
        .args([
            "compose",
            "--project-directory",
            &dir.to_string_lossy(),
            "-f",
            &file.to_string_lossy(),
            "config",
            "--format",
            "json",
        ])
        .output()
        .await
    else {
        return vec![];
    };
    if !out.status.success() {
        return vec![];
    }
    let Ok(d) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return vec![];
    };
    let mut ports = Vec::new();
    let Some(services) = d.get("services").and_then(|v| v.as_object()) else {
        return ports;
    };
    for svc in services.values() {
        let Some(list) = svc.get("ports").and_then(|v| v.as_array()) else {
            continue;
        };
        for p in list {
            let host_ip = p
                .get("host_ip")
                .and_then(|v| v.as_str())
                .unwrap_or("0.0.0.0")
                .to_string();
            let port = p
                .get("published")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<u16>().ok())
                        .or_else(|| v.as_u64().map(|n| n as u16))
                });
            if let Some(port) = port {
                ports.push((host_ip, port));
            }
        }
    }
    ports
}

/// 编排端口校验：80/443 网站保留 + 与已占用端口冲突（排除本项目自身容器）
async fn validate_project_ports(name: &str, dir: &Path, file: &Path) -> AppResult<()> {
    let own_pids = project_pids(name).await;
    for (host_ip, port) in resolved_host_ports(dir, file).await {
        if port == 80 || port == 443 {
            return Err(AppError::BadRequest(format!(
                "端口 {port} 为网站功能保留端口，编排不可占用"
            )));
        }
        let bind = if host_ip == "127.0.0.1" {
            "127.0.0.1"
        } else {
            "0.0.0.0"
        };
        if let Some(holder) = process::port_conflict(port, bind) {
            if holder.pid.map(|p| own_pids.contains(&p)).unwrap_or(false) {
                continue; // 自身容器占用，编辑非端口字段时不误报
            }
            let who = holder.process.unwrap_or("其他进程".into());
            return Err(AppError::BadRequest(format!(
                "端口 {port}（绑定 {host_ip}）已被 {who} 占用，请修改编排端口"
            )));
        }
    }
    Ok(())
}

pub async fn save_file(data_dir: &Path, name: &str, content: &str) -> AppResult<()> {
    let dir = project_dir(data_dir, name)?;
    if content.trim().is_empty() {
        return Err(AppError::BadRequest("编排内容不能为空".into()));
    }
    tokio::fs::create_dir_all(&dir).await?;
    let file = compose_file(&dir);
    // 备份原内容：校验失败时回滚，避免编辑丢文件
    let backup = tokio::fs::read_to_string(&file).await.ok();
    tokio::fs::write(&file, content).await?;

    let out = tokio::process::Command::new("docker")
        .args([
            "compose",
            "--project-directory",
            &dir.to_string_lossy(),
            "-f",
            &file.to_string_lossy(),
            "config",
            "-q",
        ])
        .output()
        .await
        .map_err(|e| AppError::BadRequest(format!("执行 docker compose 失败: {e}")))?;
    if !out.status.success() {
        match backup {
            Some(prev) => {
                let _ = tokio::fs::write(&file, prev).await;
            }
            None => {
                let _ = tokio::fs::remove_file(&file).await;
            }
        }
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::BadRequest(if err.is_empty() {
            "编排文件校验失败".into()
        } else {
            err
        }));
    }
    // 端口校验：保留端口 / 占用冲突，失败回滚
    if let Err(e) = validate_project_ports(name, &dir, &file).await {
        match backup {
            Some(prev) => {
                let _ = tokio::fs::write(&file, prev).await;
            }
            None => {
                let _ = tokio::fs::remove_file(&file).await;
            }
        }
        return Err(e);
    }
    Ok(())
}

/// 仅校验内容不落盘（临时文件 + config -q）
pub async fn validate_content(data_dir: &Path, name: &str, content: &str) -> AppResult<()> {
    if content.trim().is_empty() {
        return Err(AppError::BadRequest("编排内容不能为空".into()));
    }
    let dir = project_dir(data_dir, name)?;
    tokio::fs::create_dir_all(&dir).await?;
    let tmp = dir.join(".validate-tmp.yml");
    tokio::fs::write(&tmp, content).await?;
    let out = tokio::process::Command::new("docker")
        .args([
            "compose",
            "--project-directory",
            &dir.to_string_lossy(),
            "-f",
            &tmp.to_string_lossy(),
            "config",
            "-q",
        ])
        .output()
        .await
        .map_err(|e| AppError::BadRequest(format!("执行 docker compose 失败: {e}")))?;
    let _ = tokio::fs::remove_file(&tmp).await;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::BadRequest(if err.is_empty() {
            "编排内容校验失败".into()
        } else {
            err
        }));
    }
    Ok(())
}

/// 读取项目 .env
pub async fn read_env(data_dir: &Path, name: &str) -> AppResult<String> {
    let dir = project_dir(data_dir, name)?;
    Ok(tokio::fs::read_to_string(dir.join(".env")).await.unwrap_or_default())
}

/// 写入项目 .env（compose 自动读取，变量占位符由此解析）
pub async fn write_env(data_dir: &Path, name: &str, content: &str) -> AppResult<()> {
    let dir = project_dir(data_dir, name)?;
    tokio::fs::create_dir_all(&dir).await?;
    tokio::fs::write(dir.join(".env"), content).await?;
    Ok(())
}

pub async fn read_file(data_dir: &Path, name: &str) -> AppResult<String> {
    let dir = project_dir(data_dir, name)?;
    Ok(tokio::fs::read_to_string(compose_file(&dir))
        .await
        .unwrap_or_default())
}

/// up / down / restart：后台任务执行，输出写入任务日志
/// 应用共享网络（所有编排加入同一个外部网络，避免每个应用各自建网络）
pub const SHARED_NETWORK: &str = "openpanel-network";

async fn docker_stdout(args: &[&str]) -> String {
    tokio::process::Command::new("docker")
        .args(args)
        .output()
        .await
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// 共享网络不存在时创建（幂等）
async fn ensure_shared_network() {
    let ok = tokio::process::Command::new("docker")
        .args(["network", "inspect", SHARED_NETWORK])
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        let _ = tokio::process::Command::new("docker")
            .args(["network", "create", SHARED_NETWORK])
            .output()
            .await;
    }
}

/// 启动后按参数给项目容器施加 CPU / 内存限制（docker update 持久化到容器）
async fn apply_project_limits(name: &str, cpu_limit: u32, mem_limit_mb: u64) -> Vec<String> {
    let mut logs = Vec::new();
    if cpu_limit == 0 && mem_limit_mb == 0 {
        return logs;
    }
    let ids = docker_stdout(&[
        "ps",
        "-aq",
        "--filter",
        &format!("label=com.docker.compose.project={name}"),
    ])
    .await;
    for id in ids.lines() {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        let mut args: Vec<String> = vec!["update".into()];
        if cpu_limit > 0 {
            args.push("--cpus".into());
            args.push(cpu_limit.to_string());
        }
        if mem_limit_mb > 0 {
            args.push("--memory".into());
            args.push(format!("{mem_limit_mb}m"));
        }
        args.push(id.to_string());
        logs.push(format!("$ docker {}", args.join(" ")));
        let _ = tokio::process::Command::new("docker")
            .args(args.iter().map(|s| s.as_str()))
            .output()
            .await;
    }
    logs
}

/// 解析 .env 文本为键值对
fn parse_env(content: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
            map.insert(k.trim().to_string(), v);
        }
    }
    map
}

/// 从 compose 文本中提取镜像列表（用 .env 替换 ${VAR} 占位符）
fn compose_images(content: &str, env: &std::collections::HashMap<String, String>) -> Vec<String> {
    let mut images = Vec::new();
    for line in content.lines() {
        if let Some(img) = line.trim().strip_prefix("image:") {
            let mut img = img.trim().to_string();
            for (k, v) in env {
                img = img.replace(&format!("${{{k}}}"), v);
            }
            if !img.is_empty() && !images.contains(&img) {
                images.push(img);
            }
        }
    }
    images
}

/// 启动动作的附加选项
#[derive(Default)]
pub struct ActionOpts {
    /// 启动前先 docker compose pull 拉取镜像
    pub pull: bool,
    /// CPU 限制（核心数，0 不限制）
    pub cpu_limit: u32,
    /// 内存限制（MB，0 不限制）
    pub mem_limit_mb: u64,
}

/// 执行 docker 命令并把输出写入任务日志；返回是否成功
async fn run_logged(store: &TaskStore, id: &str, args: Vec<String>) -> bool {
    store.push(id, format!("$ docker {}", args.join(" ")));
    match tokio::process::Command::new("docker")
        .args(args.iter().map(|s| s.as_str()))
        .output()
        .await
    {
        Ok(out) => {
            let bytes = if out.stderr.is_empty() {
                &out.stdout
            } else {
                &out.stderr
            };
            for line in String::from_utf8_lossy(bytes).lines().take(200) {
                store.push(id, line.to_string());
            }
            out.status.success()
        }
        Err(e) => {
            store.push(id, format!("执行失败: {e}"));
            false
        }
    }
}

pub fn action(
    data_dir: &Path,
    tasks: &Arc<TaskStore>,
    name: &str,
    action: &str,
    opts: ActionOpts,
) -> AppResult<String> {
    let dir = project_dir(data_dir, name)?;
    let file = compose_file(&dir);
    if !file.is_file() {
        return Err(AppError::BadRequest("编排文件不存在".into()));
    }
    let sub = match action {
        "up" | "down" | "restart" => action,
        other => return Err(AppError::BadRequest(format!("不支持的操作: {other}"))),
    };
    let file_str = file.to_string_lossy().into_owned();
    let dir_str = dir.to_string_lossy().into_owned();
    // --project-directory 确保 compose 从项目目录读取 .env
    let args: Vec<String> = if sub == "up" {
        vec![
            "compose".into(),
            "--project-directory".into(),
            dir_str,
            "-f".into(),
            file_str,
            "up".into(),
            "-d".into(),
        ]
    } else {
        vec![
            "compose".into(),
            "--project-directory".into(),
            dir_str,
            "-f".into(),
            file_str,
            sub.into(),
        ]
    };

    let task_id = tasks.create(&format!("compose-{sub}"));
    let store = tasks.clone();
    let id = task_id.clone();
    let name_owned = name.to_string();
    let file_path = file.clone();
    let is_up = sub == "up";
    tokio::spawn(async move {
        if is_up {
            ensure_shared_network().await;
            if opts.pull {
                let content =
                    tokio::fs::read_to_string(&file_path).await.unwrap_or_default();
                let env = parse_env(
                    &tokio::fs::read_to_string(file_path.parent().unwrap().join(".env"))
                        .await
                        .unwrap_or_default(),
                );
                for img in compose_images(&content, &env) {
                    if !run_logged(&store, &id, vec!["pull".into(), img]).await {
                        store.set_status(&id, "failed");
                        return;
                    }
                }
            }
        }
        let mut run_args = args.clone();
        let ok = run_logged(&store, &id, run_args).await;
        if !ok {
            store.set_status(&id, "failed");
            return;
        }
        if is_up && (opts.cpu_limit > 0 || opts.mem_limit_mb > 0) {
            for line in apply_project_limits(&name_owned, opts.cpu_limit, opts.mem_limit_mb).await
            {
                store.push(&id, line);
            }
        }
        store.set_status(&id, "success");
    });
    Ok(task_id)
}

pub async fn logs(data_dir: &Path, name: &str, tail: &str) -> AppResult<String> {
    let dir = project_dir(data_dir, name)?;
    let file = compose_file(&dir);
    if !file.is_file() {
        return Err(AppError::BadRequest("编排文件不存在".into()));
    }
    let tail = if tail.parse::<u32>().is_ok() {
        tail.to_string()
    } else {
        "100".into()
    };
    let file_str = file.to_string_lossy().into_owned();
    let out = tokio::time::timeout(
        Duration::from_secs(10),
        tokio::process::Command::new("docker")
            .args([
                "compose",
                "--project-directory",
                &dir.to_string_lossy(),
                "-f",
                &file_str,
                "logs",
                "--tail",
                &tail,
                "--no-color",
            ])
            .output(),
    )
    .await
    .map_err(|_| AppError::BadRequest("读取日志超时".into()))?
    .map_err(|e| AppError::BadRequest(format!("执行 docker compose 失败: {e}")))?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(text.chars().take(200_000).collect())
}

/// 删除项目：先 down 再移除目录
pub async fn remove(data_dir: &Path, name: &str) -> AppResult<()> {
    let dir = project_dir(data_dir, name)?;
    let file = compose_file(&dir);
    if file.is_file() {
        let _ = tokio::process::Command::new("docker")
            .args([
                "compose",
                "--project-directory",
                &dir.to_string_lossy(),
                "-f",
                &file.to_string_lossy(),
                "down",
            ])
            .output()
            .await;
    }
    // 兜底：down 失败或与异步 up 任务竞态时，按项目标签清理残留容器
    if let Ok(out) = tokio::process::Command::new("docker")
        .args([
            "ps",
            "-aq",
            "--filter",
            &format!("label=com.docker.compose.project={name}"),
        ])
        .output()
        .await
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let ids: Vec<&str> = stdout
            .lines()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if !ids.is_empty() {
            let mut args = vec!["rm", "-f"];
            args.extend(ids);
            let _ = tokio::process::Command::new("docker").args(&args).output().await;
        }
    }
    if dir.exists() {
        tokio::fs::remove_dir_all(&dir).await?;
    }
    Ok(())
}
