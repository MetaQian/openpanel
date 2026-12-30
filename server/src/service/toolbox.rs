use std::path::{Path, PathBuf};

use sqlx::SqlitePool;

use crate::dto::{CacheCleanResult, CacheTarget, HostEntry};
use crate::error::{AppError, AppResult};

const DOWNLOADS_KEEP_DAYS: i64 = 1;
const CRON_EXEC_KEEP_DAYS: i64 = 30;
const OP_LOG_KEEP_DAYS: i64 = 90;

fn dir_stats(dir: &Path) -> (i64, i64) {
    let mut count = 0i64;
    let mut size = 0i64;
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return (0, 0),
    };
    for ent in rd.flatten() {
        if let Ok(meta) = ent.metadata() {
            if meta.is_file() {
                count += 1;
                size += meta.len() as i64;
            }
        }
    }
    (count, size)
}

/// 缓存项预览
pub async fn cache_preview(
    pool: &SqlitePool,
    data_dir: &Path,
) -> AppResult<Vec<CacheTarget>> {
    let (dl_count, dl_size) = dir_stats(&data_dir.join("downloads"));

    let cron: (i64, Option<i64>) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(length(output)), 0) FROM cron_executions
         WHERE started_at < datetime('now', ?)",
    )
    .bind(format!("-{CRON_EXEC_KEEP_DAYS} day"))
    .fetch_one(pool)
    .await?;

    let logs: (i64, Option<i64>) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(length(detail)), 0) FROM operation_logs
         WHERE created_at < datetime('now', ?)",
    )
    .bind(format!("-{OP_LOG_KEEP_DAYS} day"))
    .fetch_one(pool)
    .await?;

    Ok(vec![
        CacheTarget {
            key: "downloads".into(),
            label: format!("下载临时文件（{DOWNLOADS_KEEP_DAYS} 天前）"),
            count: dl_count,
            size_bytes: dl_size,
        },
        CacheTarget {
            key: "cron_executions".into(),
            label: format!("计划任务执行记录（{CRON_EXEC_KEEP_DAYS} 天前）"),
            count: cron.0,
            size_bytes: cron.1.unwrap_or(0),
        },
        CacheTarget {
            key: "operation_logs".into(),
            label: format!("操作日志（{OP_LOG_KEEP_DAYS} 天前）"),
            count: logs.0,
            size_bytes: logs.1.unwrap_or(0),
        },
    ])
}

/// 清理缓存，返回清理项与释放字节
pub async fn cache_clean(
    pool: &SqlitePool,
    data_dir: &Path,
    targets: &[String],
) -> AppResult<CacheCleanResult> {
    let mut cleaned = Vec::new();
    let mut freed = 0i64;

    if targets.iter().any(|t| t == "downloads") {
        let dir = data_dir.join("downloads");
        if dir.is_dir() {
            let cutoff = std::time::SystemTime::now()
                - std::time::Duration::from_secs((DOWNLOADS_KEEP_DAYS * 86400) as u64);
            let mut rd = tokio::fs::read_dir(&dir).await?;
            let mut removed = 0i64;
            while let Some(ent) = rd.next_entry().await? {
                let ok_old = ent
                    .metadata()
                    .await
                    .map(|m| {
                        m.modified()
                            .map(|t| t < cutoff)
                            .unwrap_or(false)
                    })
                    .unwrap_or(false);
                if ok_old {
                    if let Ok(meta) = ent.metadata().await {
                        freed += meta.len() as i64;
                    }
                    match tokio::fs::remove_file(ent.path()).await {
                        Ok(()) => removed += 1,
                        Err(e) => tracing::warn!(error = %e, "删除下载临时文件失败"),
                    }
                }
            }
            if removed > 0 {
                cleaned.push("downloads".into());
            }
        }
    }

    if targets.iter().any(|t| t == "cron_executions") {
        let r = sqlx::query(
            "DELETE FROM cron_executions WHERE started_at < datetime('now', ?)",
        )
        .bind(format!("-{CRON_EXEC_KEEP_DAYS} day"))
        .execute(pool)
        .await?;
        if r.rows_affected() > 0 {
            cleaned.push("cron_executions".into());
        }
    }

    if targets.iter().any(|t| t == "operation_logs") {
        let r = sqlx::query("DELETE FROM operation_logs WHERE created_at < datetime('now', ?)")
            .bind(format!("-{OP_LOG_KEEP_DAYS} day"))
            .execute(pool)
            .await?;
        if r.rows_affected() > 0 {
            cleaned.push("operation_logs".into());
        }
    }

    Ok(CacheCleanResult {
        cleaned,
        freed_bytes: freed,
    })
}

fn parse_hosts(text: &str) -> Vec<HostEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut cols = line.split_whitespace();
        let Some(ip) = cols.next() else { continue };
        let hostnames = cols.collect::<Vec<_>>().join(" ");
        entries.push(HostEntry {
            index: entries.len(),
            ip: ip.to_string(),
            hostnames,
        });
    }
    entries
}

pub async fn hosts_list() -> AppResult<Vec<HostEntry>> {
    let text = tokio::fs::read_to_string("/etc/hosts").await?;
    Ok(parse_hosts(&text))
}

fn validate_host_line(ip: &str, hostnames: &str) -> AppResult<()> {
    if ip.parse::<std::net::IpAddr>().is_err() {
        return Err(AppError::BadRequest(format!("非法 IP 地址: {ip}")));
    }
    let names: Vec<&str> = hostnames.split_whitespace().collect();
    if names.is_empty() {
        return Err(AppError::BadRequest("至少填写一个主机名".into()));
    }
    if names
        .iter()
        .any(|n| !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_'))
    {
        return Err(AppError::BadRequest("主机名仅支持字母、数字、. - _".into()));
    }
    Ok(())
}

pub async fn hosts_add(ip: &str, hostnames: &str) -> AppResult<()> {
    validate_host_line(ip.trim(), hostnames)?;
    let mut text = tokio::fs::read_to_string("/etc/hosts").await?;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("{}\t{}\n", ip.trim(), hostnames.trim()));
    write_hosts(&text).await?;
    tracing::info!("hosts 添加: {ip} {hostnames}");
    Ok(())
}

pub async fn hosts_remove(index: usize) -> AppResult<()> {
    let text = tokio::fs::read_to_string("/etc/hosts").await?;
    let entries = parse_hosts(&text);
    let Some(entry) = entries.into_iter().nth(index) else {
        return Err(AppError::BadRequest("索引不存在".into()));
    };
    // 删除匹配的非注释行
    let kept: Vec<String> = text
        .lines()
        .filter(|line| {
            let t = line.trim();
            !(t.starts_with(entry.ip.as_str()) && t.contains(entry.hostnames.split_whitespace().next().unwrap_or("")))
        })
        .map(|l| l.to_string())
        .collect();
    let mut out = kept.join("\n");
    out.push('\n');
    write_hosts(&out).await?;
    tracing::info!("hosts 删除: {} {}", entry.ip, entry.hostnames);
    Ok(())
}

async fn write_hosts(text: &str) -> AppResult<()> {
    let tmp = PathBuf::from("/etc/hosts.openpanel-tmp");
    tokio::fs::write(&tmp, text).await?;
    tokio::fs::rename(&tmp, "/etc/hosts").await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 快速设置：DNS / Swap / 时间
// ---------------------------------------------------------------------------

use crate::dto::{
    DnsInfo, DnsSetRequest, Fail2banActionRequest, Fail2banConfigRequest, Fail2banInfo,
    Fail2banUnbanRequest, NtpSetRequest, SwapCreateRequest, SwapInfo, TimeInfo, TimeSetRequest,
};
use crate::service::system::{has_cmd, run};

pub async fn dns_info() -> AppResult<DnsInfo> {
    let path = Path::new("/etc/resolv.conf");
    let symlink = tokio::fs::read_link(path)
        .await
        .ok()
        .map(|p| p.display().to_string());
    let resolved = symlink
        .as_deref()
        .map(|s| s.contains("systemd/resolve"))
        .unwrap_or(false);
    if resolved {
        // resolved 管理时 resolv.conf 只是 stub 地址，真实上游在 resolved.conf
        let conf =
            tokio::fs::read_to_string("/etc/systemd/resolved.conf").await.unwrap_or_default();
        let mut servers: Vec<String> = Vec::new();
        for line in conf.lines() {
            let t = line.trim();
            for key in ["DNS=", "FallbackDNS="] {
                if let Some(v) = t.strip_prefix(key) {
                    for s in v.split_whitespace() {
                        if !s.starts_with('#') && !servers.iter().any(|x| x == s) {
                            servers.push(s.to_string());
                        }
                    }
                }
            }
        }
        if servers.is_empty() && has_cmd("resolvectl").await {
            // 无显式配置时上游来自链路（DHCP 等），从 resolvectl 读取展示
            let out = run("resolvectl", &["dns"]).await.unwrap_or_default();
            for line in out.lines() {
                if let Some((_, v)) = line.split_once(':') {
                    for s in v.split_whitespace() {
                        if !servers.iter().any(|x| x == s) {
                            servers.push(s.to_string());
                        }
                    }
                }
            }
        }
        return Ok(DnsInfo {
            resolved,
            symlink,
            nameservers: servers,
        });
    }
    let raw = tokio::fs::read_to_string(path).await.unwrap_or_default();
    let nameservers = raw
        .lines()
        .filter_map(|l| l.trim().strip_prefix("nameserver").map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();
    Ok(DnsInfo {
        resolved,
        symlink,
        nameservers,
    })
}

/// [Resolve] 段内重写 DNS= 行
fn build_resolved_conf(old: &str, dns: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut inserted = false;
    let mut in_resolve = false;
    for line in old.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_resolve = t == "[Resolve]";
            if in_resolve && !inserted {
                out.push(format!("DNS={dns}"));
                inserted = true;
            }
            out.push(line.to_string());
            continue;
        }
        if in_resolve && t.to_ascii_lowercase().starts_with("dns=") {
            continue;
        }
        out.push(line.to_string());
    }
    if in_resolve && !inserted {
        out.push(format!("DNS={dns}"));
        inserted = true;
    }
    if !inserted {
        out.push(String::new());
        out.push("[Resolve]".into());
        out.push(format!("DNS={dns}"));
    }
    out.join("\n") + "\n"
}

pub async fn dns_set(req: &DnsSetRequest) -> AppResult<()> {
    if req.servers.is_empty() {
        return Err(AppError::BadRequest("至少需要一个 DNS 服务器".into()));
    }
    for s in &req.servers {
        if s.parse::<std::net::Ipv4Addr>().is_err() && s.parse::<std::net::Ipv6Addr>().is_err() {
            return Err(AppError::BadRequest(format!("非法的 DNS 地址: {s}")));
        }
    }
    let info = dns_info().await?;
    // 回环地址作为上游 DNS 会形成解析环路
    if info.resolved {
        for s in &req.servers {
            if s.starts_with("127.") || s == "::1" || s == "127.0.0.53" {
                return Err(AppError::BadRequest(format!(
                    "{s} 是 systemd-resolved 的本地存根地址，不能作为上游 DNS"
                )));
            }
        }
    }
    let dns = req.servers.join(" ");
    if info.resolved {
        let path = "/etc/systemd/resolved.conf";
        let old = tokio::fs::read_to_string(path).await.unwrap_or_default();
        let _ = tokio::fs::write(format!("{path}.openpanel.bak"), &old).await;
        tokio::fs::write(path, build_resolved_conf(&old, &dns)).await?;
        run("systemctl", &["restart", "systemd-resolved"]).await?;
    } else {
        let path = "/etc/resolv.conf";
        let old = tokio::fs::read_to_string(path).await.unwrap_or_default();
        let _ = tokio::fs::write(format!("{path}.openpanel.bak"), &old).await;
        let mut content = String::from("# 由 OpenPanel 管理\n");
        for s in &req.servers {
            content.push_str(&format!("nameserver {s}\n"));
        }
        tokio::fs::write(path, content).await?;
    }
    tracing::info!("DNS 已更新: {dns}");
    Ok(())
}

fn parse_kb(s: &str) -> u64 {
    s.trim()
        .split_whitespace()
        .next()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

pub async fn swap_info() -> AppResult<SwapInfo> {
    let mem = tokio::fs::read_to_string("/proc/meminfo").await.unwrap_or_default();
    let mut total = 0u64;
    let mut free = 0u64;
    for line in mem.lines() {
        if let Some(rest) = line.strip_prefix("SwapTotal:") {
            total = parse_kb(rest);
        } else if let Some(rest) = line.strip_prefix("SwapFree:") {
            free = parse_kb(rest);
        }
    }
    // 直接读 /proc/swaps，避免 swapon 各版本参数差异
    let devices: Vec<String> = tokio::fs::read_to_string("/proc/swaps")
        .await
        .unwrap_or_default()
        .lines()
        .skip(1)
        .filter_map(|l| l.split_whitespace().next().map(|s| s.to_string()))
        .collect();
    Ok(SwapInfo {
        enabled: total > 0,
        total_bytes: total * 1024,
        free_bytes: free * 1024,
        devices,
    })
}

pub async fn swap_create(req: &SwapCreateRequest) -> AppResult<()> {
    if !(1..=128).contains(&req.size_gb) {
        return Err(AppError::BadRequest("Swap 大小需在 1-128 GB 之间".into()));
    }
    let path = "/swapfile";
    if Path::new(path).exists() {
        return Err(AppError::BadRequest("/swapfile 已存在，如需重建请先删除".into()));
    }
    if run("fallocate", &["-l", &format!("{}G", req.size_gb), path])
        .await
        .is_err()
    {
        run(
            "dd",
            &[
                "if=/dev/zero",
                &format!("of={path}"),
                "bs=1M",
                &format!("count={}", req.size_gb * 1024),
            ],
        )
        .await?;
    }
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    run("mkswap", &[path]).await?;
    run("swapon", &[path]).await?;
    tracing::info!("已创建并启用 {}GB swap", req.size_gb);
    Ok(())
}

pub async fn swap_disable() -> AppResult<()> {
    run("swapoff", &["-a"]).await?;
    Ok(())
}

pub async fn swap_enable() -> AppResult<()> {
    run("swapon", &["-a"]).await?;
    Ok(())
}

pub async fn swap_remove() -> AppResult<()> {
    let info = swap_info().await?;
    if info.devices.is_empty() {
        return Err(AppError::BadRequest("当前没有启用的 swap".into()));
    }
    for dev in &info.devices {
        run("swapoff", &[dev.as_str()]).await?;
        if dev.starts_with('/') {
            let _ = tokio::fs::remove_file(dev).await;
        }
    }
    Ok(())
}

pub async fn time_info() -> AppResult<TimeInfo> {
    let out = run("timedatectl", &["show"]).await.unwrap_or_default();
    let get = |key: &str| {
        out.lines()
            .find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.trim().to_string()))
    };
    let now = run("date", &["+%Y-%m-%d %H:%M:%S"]).await.unwrap_or_default();
    let conf = tokio::fs::read_to_string("/etc/systemd/timesyncd.conf")
        .await
        .unwrap_or_default();
    let mut servers: Vec<String> = Vec::new();
    for line in conf.lines() {
        let t = line.trim();
        for key in ["NTP=", "FallbackNTP="] {
            if let Some(v) = t.strip_prefix(key) {
                for s in v.split_whitespace() {
                    if !s.contains('#') && !servers.contains(&s.to_string()) && s != "#" {
                        servers.push(s.to_string());
                    }
                }
            }
        }
    }
    Ok(TimeInfo {
        now,
        ntp: get("NTP").map(|v| v == "yes").unwrap_or(false),
        synchronized: get("NTPSynchronized").map(|v| v == "yes").unwrap_or(false),
        servers,
        timezone: get("Timezone").unwrap_or_default(),
    })
}

/// [Time] 段内重写 NTP=/FallbackNTP=
fn build_timesyncd_conf(old: &str, servers: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut inserted = false;
    let mut in_time = false;
    for line in old.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_time = t == "[Time]";
            if in_time && !inserted {
                out.push(format!("NTP={servers}"));
                out.push(format!("FallbackNTP={servers}"));
                inserted = true;
            }
            out.push(line.to_string());
            continue;
        }
        if in_time
            && (t.to_ascii_lowercase().starts_with("ntp=")
                || t.to_ascii_lowercase().starts_with("fallbackntp="))
        {
            continue;
        }
        out.push(line.to_string());
    }
    if in_time && !inserted {
        out.push(format!("NTP={servers}"));
        out.push(format!("FallbackNTP={servers}"));
        inserted = true;
    }
    if !inserted {
        out.push(String::new());
        out.push("[Time]".into());
        out.push(format!("NTP={servers}"));
        out.push(format!("FallbackNTP={servers}"));
    }
    out.join("\n") + "\n"
}

pub async fn time_set_ntp(req: &NtpSetRequest) -> AppResult<()> {
    run(
        "timedatectl",
        &["set-ntp", if req.enabled { "true" } else { "false" }],
    )
    .await?;
    if req.enabled && !req.servers.is_empty() {
        let path = "/etc/systemd/timesyncd.conf";
        let old = tokio::fs::read_to_string(path).await.unwrap_or_default();
        let _ = tokio::fs::write(format!("{path}.openpanel.bak"), &old).await;
        tokio::fs::write(path, build_timesyncd_conf(&old, &req.servers.join(" "))).await?;
        let _ = run("systemctl", &["restart", "systemd-timesyncd"]).await;
    }
    Ok(())
}

pub async fn time_set(req: &TimeSetRequest) -> AppResult<()> {
    let dt = req.datetime.trim();
    chrono::NaiveDateTime::parse_from_str(dt, "%Y-%m-%d %H:%M:%S")
        .map_err(|_| AppError::BadRequest("时间格式应为 YYYY-MM-DD HH:MM:SS".into()))?;
    run("timedatectl", &["set-time", dt]).await?;
    tracing::info!("系统时间已手动设置为 {dt}");
    Ok(())
}

// ---------------------------------------------------------------------------
// Fail2ban
// ---------------------------------------------------------------------------

const F2B_JAIL: &str = "/etc/fail2ban/jail.d/openpanel.conf";

fn build_f2b_jail(maxretry: u32, bantime: u64) -> String {
    format!(
        "[sshd]\nenabled = true\nport = ssh\nmaxretry = {maxretry}\nfindtime = 600\nbantime = {bantime}\n"
    )
}

pub async fn f2b_info() -> AppResult<Fail2banInfo> {
    let installed = has_cmd("fail2ban-client").await;
    let mut info = Fail2banInfo {
        installed,
        active: false,
        boot: false,
        jail_configured: Path::new(F2B_JAIL).exists(),
        maxretry: 5,
        bantime: 600,
        banned: Vec::new(),
        total_banned: 0,
    };
    if !installed {
        return Ok(info);
    }
    info.active = run("systemctl", &["is-active", "fail2ban"])
        .await
        .map(|s| s.contains("active"))
        .unwrap_or(false);
    info.boot = run("systemctl", &["is-enabled", "fail2ban"])
        .await
        .map(|s| s.contains("enabled"))
        .unwrap_or(false);
    if let Ok(conf) = tokio::fs::read_to_string(F2B_JAIL).await {
        for line in conf.lines() {
            let t = line.trim();
            if let Some((k, v)) = t.split_once('=') {
                match k.trim() {
                    "maxretry" => info.maxretry = v.trim().parse().unwrap_or(5),
                    "bantime" => info.bantime = v.trim().parse().unwrap_or(600),
                    _ => {}
                }
            }
        }
    }
    if info.active {
        let st = run("fail2ban-client", &["status", "sshd"])
            .await
            .unwrap_or_default();
        for line in st.lines() {
            if let Some(v) = line.split_once("Banned IP list:") {
                info.banned = v
                    .1
                    .split_whitespace()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
                    .into_iter()
                    .collect();
            } else if let Some(v) = line.split_once("Total banned:") {
                info.total_banned = v.1.trim().parse().unwrap_or(0);
            }
        }
    }
    Ok(info)
}

pub async fn f2b_install() -> AppResult<()> {
    if !has_cmd("fail2ban-client").await {
        if has_cmd("apt-get").await {
            run("apt-get", &["install", "-y", "fail2ban"]).await?;
        } else if has_cmd("dnf").await {
            run("dnf", &["-y", "install", "fail2ban"]).await?;
        } else {
            return Err(AppError::BadRequest(
                "未识别的包管理器，请手动安装 fail2ban".into(),
            ));
        }
    }
    let _ = tokio::fs::write(F2B_JAIL, build_f2b_jail(5, 600)).await;
    run("systemctl", &["enable", "--now", "fail2ban"]).await?;
    tracing::info!("Fail2ban 已安装并启动");
    Ok(())
}

pub async fn f2b_action(req: &Fail2banActionRequest) -> AppResult<()> {
    let unit = match req.action.as_str() {
        "start" | "stop" | "restart" | "enable" | "disable" => req.action.as_str(),
        other => return Err(AppError::BadRequest(format!("不支持的操作: {other}"))),
    };
    let mut args = vec!["fail2ban"];
    match unit {
        "enable" => args = vec!["enable", "--now", "fail2ban"],
        "disable" => args = vec!["disable", "fail2ban"],
        _ => args = vec![unit, "fail2ban"],
    }
    run("systemctl", &args).await?;
    Ok(())
}

pub async fn f2b_config(req: &Fail2banConfigRequest) -> AppResult<()> {
    if req.maxretry < 1 || req.maxretry > 100 {
        return Err(AppError::BadRequest("最大失败次数需在 1-100 之间".into()));
    }
    if req.bantime < 60 || req.bantime > 2_592_000 {
        return Err(AppError::BadRequest("封禁时长需在 60 秒 - 30 天之间".into()));
    }
    let _ = tokio::fs::write(F2B_JAIL, build_f2b_jail(req.maxretry, req.bantime)).await;
    let active = run("systemctl", &["is-active", "fail2ban"])
        .await
        .map(|s| s.contains("active"))
        .unwrap_or(false);
    if active {
        run("systemctl", &["restart", "fail2ban"]).await?;
    }
    tracing::info!("Fail2ban 配置已更新: maxretry={} bantime={}", req.maxretry, req.bantime);
    Ok(())
}

pub async fn f2b_unban(req: &Fail2banUnbanRequest) -> AppResult<()> {
    let ip = req.ip.trim();
    if ip.parse::<std::net::Ipv4Addr>().is_err() && ip.parse::<std::net::Ipv6Addr>().is_err() {
        return Err(AppError::BadRequest(format!("非法的 IP 地址: {ip}")));
    }
    run("fail2ban-client", &["set", "sshd", "unbanip", ip]).await?;
    tracing::info!("Fail2ban 已解封 {ip}");
    Ok(())
}
