//! 面板自更新：检查 GitHub Release → 展示分类 changelog → 下载替换二进制与前端 → 重启

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::service::tasks::TaskStore;

const REPO: &str = "MetaQian/openpanel";
const API_LATEST: &str = "https://api.github.com/repos/MetaQian/openpanel/releases/latest";

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// 分类 changelog
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
    build_gh_client(hosts, Some(60)).await
}

async fn build_gh_client(hosts: &[&str], timeout: Option<u64>) -> AppResult<reqwest::Client> {
    let mut builder = reqwest::Client::builder().user_agent("openpanel-updater");
    if let Some(t) = timeout {
        builder = builder.timeout(Duration::from_secs(t));
    } else {
        builder = builder.connect_timeout(Duration::from_secs(20));
    }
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

/// 本地持久化的更新状态（UI 直接读取，查看 changelog 不联网）
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub url: String,
    pub published_at: String,
    pub checked_at: String,
    pub changelog: Changelog,
}

/// 联网检查一次并落库（后台周期任务与手动重检共用）
pub async fn refresh_state(pool: &SqlitePool) -> AppResult<UpdateState> {
    let info = check().await?;
    let changelog_json = serde_json::to_string(&info.changelog)
        .unwrap_or_else(|_| "{}".to_string());
    sqlx::query(
        "INSERT INTO update_state (id, latest_version, available, changelog, url, published_at, checked_at)
         VALUES (1, ?, ?, ?, ?, ?, datetime('now'))
         ON CONFLICT(id) DO UPDATE SET
           latest_version = excluded.latest_version,
           available = excluded.available,
           changelog = excluded.changelog,
           url = excluded.url,
           published_at = excluded.published_at,
           checked_at = excluded.checked_at",
    )
    .bind(&info.latest)
    .bind(info.available as i64)
    .bind(&changelog_json)
    .bind(&info.url)
    .bind(&info.published_at)
    .execute(pool)
    .await?;
    Ok(UpdateState {
        current: info.current,
        latest: info.latest,
        available: info.available,
        url: info.url,
        published_at: info.published_at,
        checked_at: chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        changelog: info.changelog,
    })
}

/// 读取本地持久化状态（无记录时返回"已是最新"且未检查过）
pub async fn load_state(pool: &SqlitePool) -> AppResult<UpdateState> {
    #[derive(sqlx::FromRow)]
    struct Row {
        latest_version: String,
        available: i64,
        changelog: String,
        url: String,
        published_at: String,
        checked_at: String,
    }
    let row = sqlx::query_as::<_, Row>(
        "SELECT latest_version, available, changelog, url, published_at, checked_at FROM update_state WHERE id = 1",
    )
    .fetch_optional(pool)
    .await?;
    Ok(match row {
        Some(r) => UpdateState {
            current: current_version().to_string(),
            latest: r.latest_version,
            available: r.available != 0,
            url: r.url,
            published_at: r.published_at,
            checked_at: r.checked_at,
            changelog: serde_json::from_str(&r.changelog).unwrap_or(Changelog {
                added: vec![],
                changed: vec![],
                fixed: vec![],
                other: vec![],
            }),
        },
        None => UpdateState {
            current: current_version().to_string(),
            latest: String::new(),
            available: false,
            url: String::new(),
            published_at: String::new(),
            checked_at: String::new(),
            changelog: Changelog {
                added: vec![],
                changed: vec![],
                fixed: vec![],
                other: vec![],
            },
        },
    })
}

/// 后台周期检查：启动即查一次，之后每 6 小时一次
pub fn spawn_periodic_check(pool: SqlitePool) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(6 * 3600));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            match refresh_state(&pool).await {
                Ok(s) => {
                    if s.available {
                        tracing::info!("检测到新版本 {}（当前 v{}），changelog 已本地持久化", s.latest, s.current);
                    }
                }
                Err(e) => tracing::debug!("周期检查更新失败: {}", e.detail()),
            }
        }
    });
}

/// 执行更新（异步任务）：下载 → 解包 → 替换 → 重启
pub fn spawn_run(
    pool: SqlitePool,
    data_dir: PathBuf,
    static_dir: Option<PathBuf>,
    tasks: Arc<TaskStore>,
    version: Option<String>,
) -> String {
    let task_id = tasks.create("update");
    let tid = task_id.clone();
    tokio::spawn(async move {
        let result = do_run(&pool, &data_dir, static_dir.as_deref(), &tasks, &tid, version).await;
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
    pool: &SqlitePool,
    data_dir: &Path,
    static_dir: Option<&Path>,
    tasks: &Arc<TaskStore>,
    task_id: &str,
    version: Option<String>,
) -> AppResult<()> {
    let target = match version {
        Some(v) => v.trim().to_string(),
        None => {
            let st = load_state(pool).await?;
            if !st.available {
                // 本地无可用更新记录：联网重检一次
                let st = refresh_state(pool).await?;
                if !st.available {
                    return Err(AppError::BadRequest(format!(
                        "当前已是最新版本 v{}",
                        st.current
                    )));
                }
                st.latest
            } else {
                st.latest
            }
        }
    };
    tasks.push(task_id, format!("目标版本 {target}，开始下载..."));
    let dl_client = build_gh_client(&["github.com", "objects.githubusercontent.com", "api.github.com"], None).await?;
    let staging = data_dir.join("update-staging");
    let _ = tokio::fs::remove_dir_all(&staging).await;
    tokio::fs::create_dir_all(&staging).await?;
    let fname = format!("openpanel-{target}-linux-{}.tar.gz", arch());
    let tar_path = staging.join(&fname);
    let _ = tokio::fs::remove_file(&tar_path).await;
    let url = format!("https://github.com/MetaQian/openpanel/releases/download/{target}/{fname}");
    let mut offset = 0u64;
    let mut total: Option<u64> = None;
    let mut ok = false;
    let mut last_push = 0u64;
    // 直连客户端 + DoH 回退客户端（连接失败时切换）
    let mut dl_fallback: Option<reqwest::Client> = None;
    for attempt in 1..=8 {
        let cli: &reqwest::Client = match dl_fallback.as_ref() {
            Some(c) => c,
            None => &dl_client,
        };
        let mut req = cli.get(&url);
        if offset > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                if dl_fallback.is_none() {
                    // 直连不通：切到 DoH 解析客户端重试（从断点续传）
                    match build_gh_client(
                        &["github.com", "objects.githubusercontent.com", "api.github.com"],
                        None,
                    )
                    .await
                    {
                        Ok(c) => {
                            dl_fallback = Some(c);
                            tasks.push(
                                task_id,
                                format!("直连失败（{e}），切换 DoH 解析从 {offset} 字节续传"),
                            );
                            continue;
                        }
                        Err(_) => {}
                    }
                }
                tasks.push(task_id, format!("第 {attempt} 次连接失败: {e}"));
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
        };
        let status = resp.status().as_u16();
        if status == 416 {
            ok = true;
            break;
        }
        if status != 200 && status != 206 {
            return Err(AppError::Internal(anyhow::anyhow!(
                "下载失败: HTTP {status}"
            )));
        }
        if status == 200 {
            offset = 0;
        }
        if let Some(cl) = resp.content_length() {
            total = Some(cl);
        }
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&tar_path)
            .await?;
        let mut stream = resp.bytes_stream();
        let mut broken = false;
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(c) => {
                    use tokio::io::AsyncWriteExt;
                    if let Err(e) = file.write_all(&c).await {
                        tasks.push(task_id, format!("写入失败: {e}"));
                        broken = true;
                        break;
                    }
                    offset += c.len() as u64;
                    if offset - last_push > 1024 * 1024 {
                        last_push = offset;
                        tasks.push(
                            task_id,
                            format!(
                                "已下载 {} MB{}",
                                offset / 1024 / 1024,
                                total.map(|t| format!(" / {} MB", t / 1024 / 1024)).unwrap_or_default()
                            ),
                        );
                    }
                }
                Err(e) => {
                    broken = true;
                    tasks.push(task_id, format!("下载中断（{e}），从 {offset} 字节续传"));
                    break;
                }
            }
        }
        drop(file);
        if broken {
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        if let Some(t) = total {
            if offset >= t {
                ok = true;
                break;
            }
        } else {
            ok = true;
            break;
        }
    }
    if !ok {
        let _ = tokio::fs::remove_file(&tar_path).await;
        return Err(AppError::Internal(anyhow::anyhow!(
            "下载失败（已重试 6 次）"
        )));
    }
    tasks.push(task_id, format!("下载完成（{} MB）", offset / 1024 / 1024));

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
