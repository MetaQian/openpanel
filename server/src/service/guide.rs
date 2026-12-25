use std::sync::Arc;

use crate::dto::GuideInfo;
use crate::error::AppResult;
use crate::service::docker::DockerService;
use crate::service::firewall;
use crate::service::system;
use crate::service::tasks::TaskStore;

/// 检测包管理器
pub fn detect_package_manager() -> Option<String> {
    for pm in ["apt-get", "dnf", "yum", "pacman", "zypper"] {
        if std::process::Command::new(pm)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Some(pm.to_string());
        }
    }
    None
}

/// 各模块的安装命令（按包管理器给出）
fn install_commands(module: &str, pm: &str) -> Vec<String> {
    let join = |parts: &[&str]| parts.join(" ");
    match (module, pm) {
        ("docker", "apt-get") => vec![
            join(&["apt-get", "update"]),
            join(&["apt-get", "install", "-y", "docker.io"]),
            join(&["systemctl", "enable", "--now", "docker"]),
        ],
        ("docker", "dnf" | "yum") => vec![
            join(&[pm, "install", "-y", "docker"]),
            join(&["systemctl", "enable", "--now", "docker"]),
        ],
        ("docker", "pacman") => vec![
            join(&["pacman", "-S", "--noconfirm", "docker"]),
            join(&["systemctl", "enable", "--now", "docker"]),
        ],
        ("docker", "zypper") => vec![
            join(&["zypper", "-n", "install", "docker"]),
            join(&["systemctl", "enable", "--now", "docker"]),
        ],
        ("firewall", "apt-get") => vec![join(&["apt-get", "install", "-y", "ufw"])],
        ("firewall", "dnf" | "yum") => vec![
            join(&[pm, "install", "-y", "firewalld"]),
            join(&["systemctl", "enable", "--now", "firewalld"]),
        ],
        ("firewall", "pacman") => vec![join(&["pacman", "-S", "--noconfirm", "ufw"])],
        ("firewall", "zypper") => vec![join(&["zypper", "-n", "install", "ufw"])],
        ("nginx", "apt-get") => vec![join(&["apt-get", "install", "-y", "nginx"])],
        ("nginx", "dnf" | "yum") => vec![join(&[pm, "install", "-y", "nginx"])],
        ("nginx", "pacman") => vec![join(&["pacman", "-S", "--noconfirm", "nginx"])],
        ("nginx", "zypper") => vec![join(&["zypper", "-n", "install", "nginx"])],
        _ => vec![],
    }
}

/// 生成安装引导信息
pub async fn guide(module: &str, docker: &DockerService) -> AppResult<GuideInfo> {
    let (available, note) = match module {
        "docker" => (docker.status().await?.available, None),
        "firewall" => (
            firewall::detect().await != firewall::Manager::None,
            None,
        ),
        "nginx" => (system::has_cmd("nginx").await, None),
        other => {
            return Err(crate::error::AppError::BadRequest(format!(
                "未知的模块: {other}"
            )))
        }
    };
    let pm = detect_package_manager();
    let commands = pm
        .as_deref()
        .map(|p| install_commands(module, p))
        .unwrap_or_default();
    let note = if module == "docker" && !available {
        Some("安装完成后即可在面板中管理容器；若拉取镜像超时，请为 Docker 配置镜像加速器。".to_string())
    } else {
        note
    };
    Ok(GuideInfo {
        module: module.to_string(),
        available,
        package_manager: pm,
        commands,
        note,
    })
}

/// 一键安装：后台执行安装命令，返回任务 id
pub fn install(module: &str, tasks: Arc<TaskStore>) -> AppResult<String> {
    let pm = detect_package_manager()
        .ok_or_else(|| crate::error::AppError::BadRequest("未检测到支持的包管理器".into()))?;
    let commands: Vec<Vec<String>> = install_commands(module, &pm)
        .into_iter()
        .map(|line| line.split_whitespace().map(String::from).collect())
        .collect();
    if commands.is_empty() {
        return Err(crate::error::AppError::BadRequest(format!(
            "{pm} 下暂无 {module} 的安装方案"
        )));
    }
    Ok(tasks.run_commands(&format!("install-{module}"), commands))
}
