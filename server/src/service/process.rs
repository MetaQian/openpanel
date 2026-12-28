use std::sync::Mutex;

use sysinfo::{ProcessesToUpdate, System, Users};

use crate::dto::{PortInfo, PortsResponse, ProcessInfo, ProcessListQuery, ProcessListResponse};
use crate::error::{AppError, AppResult};

pub struct ProcessService {
    sys: Mutex<System>,
}

impl ProcessService {
    pub fn new() -> AppResult<Self> {
        Ok(Self {
            sys: Mutex::new(
                System::new_all()
                    .map_err(|e| AppError::Internal(anyhow::anyhow!("系统信息初始化失败: {e}")))?,
            ),
        })
    }

    /// 进程列表：过滤 + 排序 + 分页（同步实现，由调用方放入阻塞线程池）
    pub fn list(&self, q: &ProcessListQuery) -> AppResult<ProcessListResponse> {
        let mut sys = self
            .sys
            .lock()
            .map_err(|_| AppError::Internal(anyhow::anyhow!("进程服务锁中毒")))?;
        sys.refresh_processes(ProcessesToUpdate::All, true);
        let users = Users::new_with_refreshed_list().ok();

        let keyword = q
            .keyword
            .as_deref()
            .map(str::to_lowercase)
            .filter(|k| !k.is_empty());

        let mut items: Vec<ProcessInfo> = Vec::new();
        for (pid, proc) in sys.processes() {
            let name = proc.name().to_string_lossy().into_owned();
            let cmd = proc
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ");
            if let Some(k) = &keyword {
                if !name.to_lowercase().contains(k) && !cmd.to_lowercase().contains(k) {
                    continue;
                }
            }
            let user = proc
                .user_id()
                .and_then(|uid| users.as_ref().and_then(|u| u.get_user_by_id(uid)))
                .map(|u| u.name().to_string())
                .unwrap_or_default();
            items.push(ProcessInfo {
                pid: pid.as_u32(),
                name,
                cmd,
                user,
                cpu_percent: proc.cpu_usage(),
                mem_bytes: proc.memory(),
                run_seconds: proc.run_time(),
                status: status_label(proc.status()).to_string(),
            });
        }
        drop(sys);

        let desc = !matches!(q.order.as_deref(), Some("asc"));
        match q.sort_by.as_deref() {
            Some("name") => items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            Some("pid") => items.sort_by(|a, b| a.pid.cmp(&b.pid)),
            Some("mem") => items.sort_by(|a, b| a.mem_bytes.cmp(&b.mem_bytes)),
            _ => items.sort_by(|a, b| {
                a.cpu_percent
                    .partial_cmp(&b.cpu_percent)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
        }
        if desc {
            items.reverse();
        }

        let total = items.len() as u32;
        let page = q.page.max(1);
        let page_size = q.page_size.clamp(1, 500);
        let start = ((page - 1) * page_size) as usize;
        let items = items.into_iter().skip(start).take(page_size as usize).collect();

        Ok(ProcessListResponse {
            items,
            total,
            page,
            page_size,
        })
    }
}

fn status_label(status: sysinfo::ProcessStatus) -> &'static str {
    match status {
        sysinfo::ProcessStatus::Run => "运行中",
        sysinfo::ProcessStatus::Sleep => "睡眠",
        sysinfo::ProcessStatus::Zombie => "僵尸",
        sysinfo::ProcessStatus::Idle => "空闲",
        _ => "其他",
    }
}

/// 结束进程：默认 SIGTERM，force 时 SIGKILL
pub fn kill(pid: u32, force: bool) -> AppResult<()> {
    if pid == 1 {
        return Err(AppError::BadRequest("拒绝操作 init 进程（PID 1）".into()));
    }
    if pid == std::process::id() {
        return Err(AppError::BadRequest("拒绝结束面板自身进程".into()));
    }
    let sig: i32 = if force { libc::SIGKILL } else { libc::SIGTERM };
    let rc = unsafe { libc::kill(pid as i32, sig) };
    if rc != 0 {
        return Err(AppError::BadRequest(format!(
            "发送信号失败: {}",
            std::io::Error::last_os_error()
        )));
    }
    Ok(())
}

/// 监听端口探测（仅 Linux 支持，其余平台返回 supported=false）
pub fn list_ports() -> PortsResponse {
    #[cfg(target_os = "linux")]
    {
        list_ports_linux()
    }
    #[cfg(not(target_os = "linux"))]
    {
        PortsResponse {
            supported: false,
            items: vec![],
        }
    }
}

/// 指定端口的第一个监听者（不区分地址，网站端口预检用）
pub fn port_first(port: u16) -> Option<PortInfo> {
    list_ports().items.into_iter().find(|i| i.port == port)
}

/// 监听地址归一化：只区分 回环 / 通配 / 其他
fn normalize_listen_addr(addr: &str) -> &'static str {
    if addr.starts_with("00000000") || addr == "::" || addr == "0.0.0.0" {
        "0.0.0.0"
    } else if addr == "127.0.0.1" {
        "127.0.0.1"
    } else {
        "other"
    }
}

/// 端口冲突判定（对齐 Docker 实际行为）：
/// - 回环绑定（127.0.0.1）与已有回环或通配监听冲突；
/// - 通配绑定（0.0.0.0）与通配或其他特定地址冲突，但允许与纯回环共存
///   （Docker 的 iptables DNAT 按目标地址分流，二者可并存）
pub fn port_conflict(port: u16, bind_addr: &str) -> Option<PortInfo> {
    let bind = normalize_listen_addr(bind_addr);
    list_ports()
        .items
        .into_iter()
        .filter(|i| i.port == port)
        .find(|i| {
            let existing = normalize_listen_addr(&i.local_address);
            match bind {
                "127.0.0.1" => existing == "127.0.0.1" || existing == "0.0.0.0",
                _ => existing != "127.0.0.1",
            }
        })
}

#[cfg(target_os = "linux")]
fn list_ports_linux() -> PortsResponse {
    use std::collections::HashMap;

    // socket inode -> (pid, 进程名)
    let mut socket_inodes: HashMap<u64, (u32, String)> = HashMap::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for ent in entries.flatten() {
            let pid: u32 = match ent.file_name().to_string_lossy().parse() {
                Ok(pid) => pid,
                Err(_) => continue,
            };
            let comm = std::fs::read_to_string(format!("/proc/{pid}/comm"))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            if let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) {
                for fd in fds.flatten() {
                    let target = match std::fs::read_link(fd.path()) {
                        Ok(t) => t.to_string_lossy().into_owned(),
                        Err(_) => continue,
                    };
                    if let Some(inode) = target
                        .strip_prefix("socket:[")
                        .and_then(|s| s.strip_suffix(']'))
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        socket_inodes.entry(inode).or_insert((pid, comm.clone()));
                    }
                }
            }
        }
    }

    // uid -> 用户名（/etc/passwd）
    let mut uid_names: HashMap<u32, String> = HashMap::new();
    if let Ok(content) = std::fs::read_to_string("/etc/passwd") {
        for line in content.lines() {
            let cols: Vec<&str> = line.split(':').collect();
            if cols.len() >= 3 {
                if let Ok(uid) = cols[2].parse::<u32>() {
                    uid_names.insert(uid, cols[0].to_string());
                }
            }
        }
    }

    let mut items = Vec::new();
    for (proto, file, state) in [
        ("tcp", "/proc/net/tcp", "0A"),
        ("tcp6", "/proc/net/tcp6", "0A"),
        ("udp", "/proc/net/udp", "07"),
        ("udp6", "/proc/net/udp6", "07"),
    ] {
        let Ok(content) = std::fs::read_to_string(file) else {
            continue;
        };
        for line in content.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 10 || cols[3] != state {
                continue;
            }
            let local = cols[1];
            let (addr_hex, port_hex) = local.split_once(':').unwrap_or((local, "0"));
            let port = u16::from_str_radix(port_hex, 16).unwrap_or(0);
            let uid: u32 = cols[7].parse().unwrap_or(u32::MAX);
            let inode: u64 = cols[9].parse().unwrap_or(0);
            let (pid, process) = socket_inodes
                .get(&inode)
                .map(|(p, n)| (Some(*p), Some(n.clone())))
                .unwrap_or((None, None));
            items.push(PortInfo {
                proto: proto.to_string(),
                local_address: parse_hex_addr(addr_hex),
                port,
                state: if proto.starts_with("tcp") { "LISTEN" } else { "UNCONN" }.to_string(),
                user: uid_names.get(&uid).cloned().unwrap_or_default(),
                pid,
                process,
            });
        }
    }

    items.sort_by(|a, b| {
        a.proto
            .cmp(&b.proto)
            .then_with(|| a.port.cmp(&b.port))
            .then_with(|| a.local_address.cmp(&b.local_address))
    });

    PortsResponse {
        supported: true,
        items,
    }
}

/// /proc/net/* 中的十六进制地址：IPv4 为小端 4 字节，IPv6 原样展示
#[cfg(target_os = "linux")]
fn parse_hex_addr(hex: &str) -> String {
    if hex.len() == 8 {
        let mut bytes = [0u8; 4];
        for i in 0..4 {
            bytes[i] = u8::from_str_radix(&hex[6 - 2 * i..8 - 2 * i], 16).unwrap_or(0);
        }
        format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3])
    } else {
        hex.to_string()
    }
}
