//! 面板自更新：检查 GitHub Release → 展示分类 changelog → 下载替换二进制与前端 → 重启

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::service::tasks::TaskStore;

const REPO: &str = "MetaQian/openpanel";
const API_LATEST: &str = "https://api.github.com/repos/MetaQian/openpanel/releases/latest";

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// 分类 changelog
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changelog {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub fixed: Vec<String>,
    pub other: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub url: String,
    pub published_at: String,
    pub changelog: Changelog,
}

fn arch() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    }
}

fn version_key(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split('.')
        .map(|p| p.split(['-', '+']).next().unwrap_or("0").parse().unwrap_or(0))
        .collect()
}

fn is_newer(latest: &str, current: &str) -> bool {
    let a = version_key(latest);
    let b = version_key(current);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// 解析 release body 为分类 changelog（## 新增/修改/修复 等标题分节）
pub fn parse_changelog(body: &str) -> Changelog {
    let mut out = Changelog {
        added: vec![],
        changed: vec![],
        fixed: vec![],
        other: vec![],
    };
    let mut section = "other";
    for line in body.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let heading = t.trim_start_matches('#').trim();
        if t.starts_with('#') {
            let h = heading.to_lowercase();
            if h.contains("新增") || h.contains("added") || h.contains("feature") {
                section = "added";
            } else if h.contains("修复") || h.contains("fixed") || h.contains("bug") {
                section = "fixed";
            } else if h.contains("修改") || h.contains("变更") || h.contains("changed") || h.contains("优化") || h.contains("improve") {
                section = "changed";
            } else {
                section = "other";
            }
            continue;
        }
        let item = t
            .trim_start_matches("- ")
            .trim_start_matches("* ")
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .trim_start_matches(". ")
            .trim_start_matches("- ")
            .to_string();
        if item.is_empty() {
            continue;
        }
        match section {
            "added" => out.added.push(item),
            "fixed" => out.fixed.push(item),
            "changed" => out.changed.push(item),
            _ => out.other.push(item),
        }
    }
    out
}

/// DoH 解析（系统 DNS 污染时的回退）
async fn doh_resolve(host: &str) -> Option<std::net::SocketAddr> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .ok()?;
    for url in [
        format!("https://doh.pub/dns-query?name={host}&type=A"),
        format!("https://dns.alidns.com/resolve?name={host}&type=A"),
    ] {
        let Ok(resp) = client
            .get(&url)
            .header("accept", "application/dns-json")
            .send()
            .await
        else {
            continue;
        };
        if let Ok(v) = resp.json::<Value>().await {
            if let Some(ans) = v["Answer"].as_array() {
                for a in ans {
                    if a["type"].as_u64() == Some(1) {
                        if let Some(ip) = a["data"].as_str() {
                            if let Ok(addr) = ip.parse() {
                                return Some(addr);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

async fn gh_client_with_fallback(hosts: &[&str]) -> AppResult<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("openpanel-updater");
    let direct_ok = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("openpanel-updater")
        .build()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("http 客户端创建失败: {e}")))?
        .get("https://api.github.com/zen")
        .send()
        .await
        .is_ok();
    if !direct_ok {
        for h in hosts {
            if let Some(addr) = doh_resolve(h).await {
                builder = builder.resolve(h, addr);
            }
        }
    }
    builder
        .build()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("http 客户端创建失败: {e}")))
}

/// 检查最新版本
pub async fn check() -> AppResult<UpdateCheck> {
    let client = gh_client_with_fallback(&["api.github.com", "github.com", "objects.githubusercontent.com"]).await?;
    let resp = client
        .get(API_LATEST)
        .header("accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("检查更新失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Internal(anyhow::anyhow!(
            "GitHub API 返回 {}",
            resp.status()
        )));
    }
    let v: Value = resp
        .json()
        .await
        .map_err(|_| AppError::Internal(anyhow::anyhow!("GitHub API 响应解析失败")))?;
    let tag = v["tag_name"]
        .as_str()
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("响应缺少 tag_name")))?;
    let body = v["body"].as_str().unwrap_or_default();
    Ok(UpdateCheck {
        current: current_version().to_string(),
        latest: tag.to_string(),
        available: is_newer(tag, current_version()),
        url: v["html_url"].as_str().unwrap_or_default().to_string(),
        published_at: v["published_at"].as_str().unwrap_or_default().to_string(),
        changelog: parse_changelog(body),
    })
}

/// 执行更新（异步任务）：下载 → 解包 → 替换 → 重启
pub fn spawn_run(
    data_dir: PathBuf,
    static_dir: Option<PathBuf>,
    tasks: Arc<TaskStore>,
    version: Option<String>,
) -> String {
    let task_id = tasks.create("update");
    let tid = task_id.clone();
    tokio::spawn(async move {
        let result = do_run(&data_dir, static_dir.as_deref(), &tasks, &tid, version).await;
        match result {
            Ok(()) => {
                tasks.set_status(&tid, "success");
            }
            Err(e) => {
                tasks.push(&tid, format!("更新失败: {}", e.detail()));
                tasks.set_status(&tid, "failed");
            }
        }
    });
    task_id
}

async fn do_run(
    data_dir: &Path,
    static_dir: Option<&Path>,
    tasks: &Arc<TaskStore>,
    task_id: &str,
    version: Option<String>,
) -> AppResult<()> {
    let target = match version {
        Some(v) => v.trim().to_string(),
        None => {
            let c = check().await?;
            if !c.available {
                return Err(AppError::BadRequest(format!(
                    "当前已是最新版本 v{}",
                    c.current
                )));
            }
            c.latest
        }
    };
    tasks.push(task_id, format!("目标版本 {target}，开始下载..."));
    let client =
        gh_client_with_fallback(&["github.com", "objects.githubusercontent.com", "api.github.com"]).await?;
    let fname = format!("openpanel-{target}-linux-{}.tar.gz", arch());
    let url = format!("https://github.com/MetaQian/openpanel/releases/download/{target}/{fname}");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("下载失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Internal(anyhow::anyhow!(
            "下载失败: {} ({})",
            resp.status(),
            url
        )));
    }
    let staging = data_dir.join("update-staging");
    let _ = tokio::fs::remove_dir_all(&staging).await;
    tokio::fs::create_dir_all(&staging).await?;
    let tar_path = staging.join(&fname);
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("下载中断: {e}")))?;
    tasks.push(task_id, format!("下载完成（{} MB）", bytes.len() / 1024 / 1024));
    tokio::fs::write(&tar_path, &bytes).await?;

    // 解包
    tasks.push(task_id, "解包...".to_string());
    let extract_dir = staging.join("extract");
    tokio::fs::create_dir_all(&extract_dir).await?;
    let file = std::fs::File::open(&tar_path)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("读取包失败: {e}")))?;
    let dec = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(dec);
    archive
        .unpack(&extract_dir)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("解包失败: {e}")))?;
    let new_bin = extract_dir.join("openpanel/bin/openpanel-server");
    let new_dist = extract_dir.join("openpanel/web/dist");
    if !new_bin.exists() {
        return Err(AppError::BadRequest("更新包结构不正确".into()));
    }

    // 替换二进制（rename 覆盖运行中文件，旧进程继续持有旧 inode）
    tasks.push(task_id, "替换文件...".to_string());
    let exe = std::env::current_exe()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("无法定位当前可执行文件: {e}")))?;
    let exe_dir = exe.parent().ok_or_else(|| {
        AppError::Internal(anyhow::anyhow!("可执行文件目录异常"))
    })?;
    let bin_tmp = exe_dir.join("openpanel-server.new");
    std::fs::copy(&new_bin, &bin_tmp)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("替换二进制失败: {e}")))?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&bin_tmp, std::fs::Permissions::from_mode(0o755))?;
    std::fs::rename(&bin_tmp, &exe)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("替换二进制失败: {e}")))?;

    // 替换前端静态目录
    if let Some(sd) = static_dir {
        if new_dist.exists() {
            let old = sd.with_extension("old");
            let _ = std::fs::remove_dir_all(&old);
            let _ = std::fs::rename(sd, &old);
            if std::fs::rename(&new_dist, sd).is_err() {
                let _ = std::fs::rename(&old, sd);
                return Err(AppError::Internal(anyhow::anyhow!("替换前端目录失败")));
            }
            let _ = std::fs::remove_dir_all(&old);
        }
    }
    let _ = std::fs::remove_dir_all(&staging);

    // 重启
    tasks.push(task_id, "文件已替换，准备重启面板...".to_string());
    let unit = Path::new("/etc/systemd/system/openpanel.service").exists();
    if unit {
        tokio::spawn(async {
            tokio::time::sleep(Duration::from_millis(800)).await;
            let _ = tokio::process::Command::new("systemctl")
                .args(["restart", "openpanel.service"])
                .status()
                .await;
        });
    } else {
        // 非 systemd 环境：重新 exec 新二进制
        tokio::spawn(async {
            tokio::time::sleep(Duration::from_millis(800)).await;
            let exe = std::env::current_exe().ok();
            if let Some(exe) = exe {
                let _ = std::process::Command::new(exe).spawn();
                std::process::exit(0);
            }
        });
    }
    Ok(())
}
