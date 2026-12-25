use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use sysinfo::{Disks, Networks, System};
use tokio::sync::RwLock;

use crate::dto::{
    CpuInfo, DiskInfo, HostInfo, MemoryInfo, NetworkInfo, NetworkInterface, Overview,
};

const COLLECT_INTERVAL: Duration = Duration::from_secs(5);

/// 系统监控服务：后台周期采集，API 读取最新快照
pub struct Monitor {
    overview: Arc<RwLock<Overview>>,
}

impl Monitor {
    /// 启动监控：预热 CPU 采样后生成首个快照，并启动后台采集任务
    pub async fn start() -> anyhow::Result<Self> {
        let mut sys = System::new_all()?;
        // CPU 使用率基于两次采样差值，先预热一次
        sys.refresh_cpu_usage();
        tokio::time::sleep(Duration::from_millis(500)).await;

        let overview = collect(&mut sys)?;
        let monitor = Self {
            overview: Arc::new(RwLock::new(overview)),
        };

        let store = monitor.overview.clone();
        tokio::spawn(async move {
            let mut sys = match System::new_all() {
                Ok(sys) => sys,
                Err(e) => {
                    tracing::error!(error = %e, "监控任务初始化失败，采集线程退出");
                    return;
                }
            };
            let mut ticker = tokio::time::interval(COLLECT_INTERVAL);
            loop {
                ticker.tick().await;
                match collect(&mut sys) {
                    Ok(overview) => {
                        *store.write().await = overview;
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "采集系统监控数据失败");
                    }
                }
            }
        });

        Ok(monitor)
    }

    /// 读取最新快照
    pub async fn snapshot(&self) -> Overview {
        self.overview.read().await.clone()
    }
}

fn collect(sys: &mut System) -> anyhow::Result<Overview> {
    sys.refresh_cpu_usage();
    sys.refresh_memory();

    let hostname = System::host_name().unwrap_or_default();
    let os_name = System::name().unwrap_or_default();
    let os_version = System::os_version().unwrap_or_else(|_| "-".to_string());
    let kernel_version = System::kernel_version().unwrap_or_default();
    let uptime_seconds = System::uptime().unwrap_or(0);
    let boot_time = Utc::now()
        .checked_sub_signed(chrono::Duration::seconds(uptime_seconds as i64))
        .map(|t| t.to_rfc3339())
        .unwrap_or_default();

    let load_avg = System::load_average()
        .map(|l| [l.one, l.five, l.fifteen])
        .unwrap_or([0.0; 3]);

    let cpu = CpuInfo {
        cores: sys.cpus().len(),
        model: sys
            .cpus()
            .first()
            .map(|c| c.brand().to_string())
            .unwrap_or_default(),
        usage_percent: (sys.global_cpu_usage() as f64 * 10.0).round() / 10.0,
        load_avg,
    };

    let total = sys.total_memory();
    let used = sys.used_memory();
    let memory = MemoryInfo {
        total,
        used,
        free: total.saturating_sub(used),
        usage_percent: percent(used, total),
        swap_total: sys.total_swap(),
        swap_used: sys.used_swap(),
    };

    let disks = Disks::new_with_refreshed_list()
        .map(|disks| {
            disks
                .iter()
                .filter(|d| d.total_space() > 0)
                .map(|d| {
                    let total = d.total_space();
                    let available = d.available_space();
                    let used = total.saturating_sub(available);
                    DiskInfo {
                        name: d.name().to_string_lossy().into_owned(),
                        mount_point: d.mount_point().to_string_lossy().into_owned(),
                        file_system: d.file_system().to_string_lossy().into_owned(),
                        total,
                        used,
                        usage_percent: percent(used, total),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let network = Networks::new_with_refreshed_list()
        .map(|networks| {
            let mut total_received = 0u64;
            let mut total_transmitted = 0u64;
            let interfaces = networks
                .iter()
                .map(|(name, data)| {
                    let received = data.total_received();
                    let transmitted = data.total_transmitted();
                    total_received += received;
                    total_transmitted += transmitted;
                    NetworkInterface {
                        name: name.to_string_lossy().into_owned(),
                        received,
                        transmitted,
                    }
                })
                .collect();
            NetworkInfo {
                total_received,
                total_transmitted,
                interfaces,
            }
        })
        .unwrap_or(NetworkInfo {
            total_received: 0,
            total_transmitted: 0,
            interfaces: vec![],
        });

    Ok(Overview {
        host: HostInfo {
            hostname,
            os_name,
            os_version,
            kernel_version,
            boot_time,
            uptime_seconds,
        },
        cpu,
        memory,
        disks,
        network,
        collected_at: Utc::now().to_rfc3339(),
    })
}

fn percent(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        ((part as f64 * 1000.0) / total as f64).round() / 10.0
    }
}
