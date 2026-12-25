use crate::dto::{SshLogin, SshSession, SshStatus};
use crate::error::AppResult;
use crate::service::system::{has_cmd, run};

/// 探测 SSH 服务单元名（Debian 系为 ssh，RHEL 系为 sshd）
async fn detect_unit() -> Option<String> {
    for unit in ["ssh", "sshd"] {
        if tokio::process::Command::new("systemctl")
            .args(["cat", unit])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Some(unit.to_string());
        }
    }
    None
}

pub async fn status() -> AppResult<SshStatus> {
    let installed = has_cmd("sshd").await || std::path::Path::new("/usr/sbin/sshd").exists();
    let unit = detect_unit().await.unwrap_or_default();
    let active = if unit.is_empty() {
        false
    } else {
        run("systemctl", &["is-active", &unit])
            .await
            .map(|s| s == "active")
            .unwrap_or(false)
    };
    let port = if installed {
        run("sshd", &["-T"])
            .await
            .ok()
            .and_then(|text| {
                text.lines()
                    .find(|l| l.starts_with("port "))
                    .and_then(|l| l.split_whitespace().nth(1))
                    .and_then(|p| p.parse::<u16>().ok())
            })
    } else {
        None
    };
    // ssh -V 将版本信息输出到 stderr
    let mut version: Option<String> = None;
    for prog in ["ssh", "sshd"] {
        if let Ok(out) = tokio::process::Command::new(prog).arg("-V").output().await {
            let text = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let text = if text.is_empty() {
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            } else {
                text
            };
            if !text.is_empty() {
                version = Some(text.lines().next().unwrap_or_default().to_string());
                break;
            }
        }
    }
    Ok(SshStatus {
        installed,
        unit,
        active,
        port,
        version,
    })
}

/// 当前登录会话（who）
pub async fn sessions() -> AppResult<Vec<SshSession>> {
    let Ok(text) = run("who", &[]).await else {
        return Ok(vec![]);
    };
    Ok(text
        .lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 3 {
                return None;
            }
            Some(SshSession {
                user: cols[0].to_string(),
                tty: cols[1].to_string(),
                from: cols[2].to_string(),
                time: cols[3..].join(" "),
            })
        })
        .collect())
}

/// 最近登录记录（last）
pub async fn logins() -> AppResult<Vec<SshLogin>> {
    let Ok(text) = run("last", &["-n", "30", "-w", "-F"]).await else {
        return Ok(vec![]);
    };
    Ok(text
        .lines()
        .filter(|l| !l.starts_with("wtmp begins") && !l.trim().is_empty())
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.is_empty() {
                return None;
            }
            // 典型列：user tty ip ... 时间字段
            let user = cols[0].to_string();
            let from = cols.get(2).copied().unwrap_or_default().to_string();
            let time = if cols.len() > 4 {
                cols[4..].join(" ")
            } else {
                String::new()
            };
            Some(SshLogin { user, from, time })
        })
        .collect())
}

pub async fn restart() -> AppResult<()> {
    let unit = detect_unit()
        .await
        .ok_or_else(|| crate::error::AppError::BadRequest("未检测到 SSH 服务单元".into()))?;
    run("systemctl", &["restart", &unit]).await?;
    Ok(())
}
