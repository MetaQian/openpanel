use std::process::Stdio;

use crate::dto::{DiskEntry, InterfaceDto, NetworkInfoDto, SystemInfo};
use crate::error::{AppError, AppResult};

/// 执行命令并返回 stdout（trim）
pub async fn run(program: &str, args: &[&str]) -> AppResult<String> {
    let out = tokio::process::Command::new(program)
        .args(args)
        .output()
        .await
        .map_err(|e| AppError::BadRequest(format!("执行 {program} 失败: {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::BadRequest(if err.is_empty() {
            format!("{program} 执行失败")
        } else {
            err
        }));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// 命令存在且可执行
pub async fn has_cmd(program: &str) -> bool {
    probe(program, "--version").await
}

/// 以指定参数探测命令是否存在
pub async fn probe(program: &str, flag: &str) -> bool {
    tokio::process::Command::new(program)
        .arg(flag)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false)
}

pub async fn hostname() -> AppResult<String> {
    Ok(run("hostname", &[]).await.unwrap_or_default())
}

pub async fn set_hostname(name: &str) -> AppResult<()> {
    let ok = name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
    if !ok || name.is_empty() {
        return Err(AppError::BadRequest(
            "主机名仅支持字母、数字、. - _，长度不超过 64".into(),
        ));
    }
    if has_cmd("hostnamectl").await {
        run("hostnamectl", &["set-hostname", name]).await?;
    } else {
        run("hostname", &[name]).await?;
        let _ = tokio::fs::write("/etc/hostname", format!("{name}\n")).await;
    }
    Ok(())
}

/// timedatectl show 的键值输出
async fn timedatectl_values() -> Vec<(String, String)> {
    let Ok(text) = run("timedatectl", &["show"]).await else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.to_string(), v.trim_matches('"').to_string()))
        .collect()
}

pub async fn system_info() -> AppResult<SystemInfo> {
    let values = timedatectl_values().await;
    let get = |key: &str| {
        values
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let mut sys = sysinfo::System::new_all()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("系统信息获取失败: {e}")))?;
    sys.refresh_cpu_usage();
    Ok(SystemInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        hostname: hostname().await.unwrap_or_default(),
        os_name: sysinfo::System::name().unwrap_or_default(),
        os_version: sysinfo::System::os_version().unwrap_or_default(),
        kernel: sysinfo::System::kernel_version().unwrap_or_default(),
        cpu_model: sys
            .cpus()
            .first()
            .map(|c| c.brand().to_string())
            .unwrap_or_default(),
        cpu_cores: sys.cpus().len(),
        timezone: get("Timezone"),
        ntp: get("NTP"),
    })
}

pub async fn set_timezone(timezone: &str) -> AppResult<()> {
    if timezone.is_empty() || !timezone.chars().all(|c| c.is_ascii_alphanumeric() || c == '/' || c == '_' || c == '-' || c == '+') {
        return Err(AppError::BadRequest("非法时区名称".into()));
    }
    if has_cmd("timedatectl").await {
        run("timedatectl", &["set-timezone", timezone]).await?;
    } else {
        return Err(AppError::BadRequest(
            "当前系统不支持 timedatectl，无法修改时区".into(),
        ));
    }
    Ok(())
}

/// 网络信息（仅 Linux：ip 命令；其他平台 supported=false）
pub async fn network_info() -> AppResult<NetworkInfoDto> {
    // 注意：iproute2 的 ip 不支持 --version，需用 -V
    if !probe("ip", "-V").await {
        return Ok(NetworkInfoDto {
            supported: false,
            gateway: String::new(),
            interfaces: vec![],
        });
    }
    let addr_text = run("ip", &["-j", "addr"]).await.unwrap_or_default();
    let route_text = run("ip", &["route"]).await.unwrap_or_default();

    let mut interfaces = Vec::new();
    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&addr_text) {
        if let Some(list) = parsed.as_array() {
            for iface in list {
                let name = iface["ifname"].as_str().unwrap_or_default().to_string();
                let mac = iface["address"].as_str().map(str::to_string);
                let mut ips = Vec::new();
                if let Some(addrs) = iface["addr_info"].as_array() {
                    for addr in addrs {
                        if let Some(local) = addr["local"].as_str() {
                            ips.push(local.to_string());
                        }
                    }
                }
                interfaces.push(InterfaceDto { name, ips, mac });
            }
        }
    }
    // 固定按接口名排序，避免 ip 命令返回顺序变化导致列表跳动
    interfaces.sort_by(|a, b| a.name.cmp(&b.name));

    // 默认网关：default via <ip> dev <dev>
    let gateway = route_text
        .lines()
        .find(|l| l.starts_with("default"))
        .and_then(|l| l.split("via ").nth(1))
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or_default()
        .to_string();

    Ok(NetworkInfoDto {
        supported: true,
        gateway,
        interfaces,
    })
}

/// 磁盘与分区列表（lsblk；无 lsblk 时回退 sysinfo）
pub async fn disk_list() -> AppResult<Vec<DiskEntry>> {
    if has_cmd("lsblk").await {
        let text = run(
            "lsblk",
            &[
                "-J",
                "-b",
                "-o",
                "NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT",
            ],
        )
        .await
        .unwrap_or_default();
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
            let mut entries = Vec::new();
            collect_lsblk(&parsed["blockdevices"], &mut entries);
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            return Ok(entries);
        }
    }
    // 回退：sysinfo 物理磁盘视图
    let disks = sysinfo::Disks::new_with_refreshed_list()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("磁盘信息获取失败: {e}")))?;
    let mut entries: Vec<DiskEntry> = disks
        .iter()
        .map(|d| DiskEntry {
            name: d.name().to_string_lossy().into_owned(),
            size: d.total_space(),
            kind: "disk".into(),
            fstype: d.file_system().to_string_lossy().into_owned(),
            mountpoint: d.mount_point().to_string_lossy().into_owned(),
        })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

fn collect_lsblk(list: &serde_json::Value, entries: &mut Vec<DiskEntry>) {
    let Some(arr) = list.as_array() else { return };
    for item in arr {
        let name = item["name"].as_str().unwrap_or_default().to_string();
        let size = item["size"].as_u64().unwrap_or(0);
        let kind = item["type"].as_str().unwrap_or_default().to_string();
        let fstype = item["fstype"].as_str().unwrap_or_default().to_string();
        let mountpoint = item["mountpoint"].as_str().unwrap_or_default().to_string();
        if !name.is_empty() && kind != "loop" {
            entries.push(DiskEntry {
                name,
                size,
                kind,
                fstype,
                mountpoint,
            });
        }
        if let Some(children) = item.get("children") {
            collect_lsblk(children, entries);
        }
    }
}
