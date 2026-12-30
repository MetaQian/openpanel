use std::sync::Arc;
use std::time::Duration;

use bollard::query_parameters::{
    CreateImageOptions, ListContainersOptions, ListImagesOptions, LogsOptions,
    RemoveContainerOptions, RemoveImageOptions,
};
use bollard::models::ContainerSummaryStateEnum;
use bollard::Docker;
use futures_util::StreamExt;
use futures_util::SinkExt;

use crate::dto::{
    ContainerDto, ContainerStatDto, DockerDaemonConfig, DockerStatus, ImageDto, NetworkDto,
    VolumeDto,
};
use crate::error::{AppError, AppResult};
use crate::service::tasks::TaskStore;

pub struct DockerService {
    docker: Arc<Docker>,
    tasks: Arc<TaskStore>,
}

impl DockerService {
    pub fn new(tasks: Arc<TaskStore>) -> AppResult<Self> {
        // 仅构建客户端对象，不产生网络请求；DOCKER_HOST 环境变量可覆盖默认 socket
        let docker = Docker::connect_with_defaults()
            .map_err(|e| AppError::Internal(anyhow::anyhow!("初始化 Docker 客户端失败: {e}")))?;
        Ok(Self {
            docker: Arc::new(docker),
            tasks,
        })
    }

    fn unavailable() -> AppError {
        AppError::BadRequest("无法连接 Docker，请确认 Docker 服务已安装并运行".into())
    }

    /// 总览状态；Docker 不可用时返回 available=false 而非报错
    pub async fn status(&self) -> AppResult<DockerStatus> {
        // docker.socket 可能处于 socket-activated 状态导致请求挂起，加超时保护
        let version = match tokio::time::timeout(Duration::from_secs(3), self.docker.version()).await {
            Ok(Ok(v)) => v,
            _ => {
                return Ok(DockerStatus {
                    available: false,
                    version: String::new(),
                    os: String::new(),
                    arch: String::new(),
                    containers_total: 0,
                    containers_running: 0,
                    images_count: 0,
                    networks_count: 0,
                    volumes_count: 0,
                })
            }
        };

        let containers = self
            .docker
            .list_containers(Some(ListContainersOptions {
                all: true,
                ..Default::default()
            }))
            .await
            .unwrap_or_default();
        let running = containers
            .iter()
            .filter(|c| matches!(c.state, Some(ContainerSummaryStateEnum::RUNNING)))
            .count() as u32;
        let images_count = self
            .docker
            .list_images(Some(ListImagesOptions {
                all: false,
                ..Default::default()
            }))
            .await
            .map(|v| v.len() as u32)
            .unwrap_or(0);
        let networks_count = self
            .docker
            .list_networks(None)
            .await
            .map(|v| v.len() as u32)
            .unwrap_or(0);
        let volumes_count = self
            .docker
            .list_volumes(Some(bollard::query_parameters::ListVolumesOptions::default()))
            .await
            .map(|v| v.volumes.map(|x| x.len() as u32).unwrap_or(0))
            .unwrap_or(0);

        Ok(DockerStatus {
            available: true,
            version: version.version.unwrap_or_default(),
            os: version.os.unwrap_or_default(),
            arch: version.arch.unwrap_or_default(),
            containers_total: containers.len() as u32,
            containers_running: running,
            images_count,
            networks_count,
            volumes_count,
        })
    }

    pub async fn containers(&self, keyword: Option<&str>) -> AppResult<Vec<ContainerDto>> {
        self.ensure_available().await?;
        let list = self
            .docker
            .list_containers(Some(ListContainersOptions {
                all: true,
                ..Default::default()
            }))
            .await
            .map_err(|_| Self::unavailable())?;

        let keyword = keyword.map(str::to_lowercase).filter(|k| !k.is_empty());
        let mut items: Vec<ContainerDto> = list
            .into_iter()
            .filter(|c| {
                let Some(k) = &keyword else { return true };
                c.names
                    .as_ref()
                    .map(|names| names.iter().any(|n| n.to_lowercase().contains(k)))
                    .unwrap_or(false)
                    || c.image
                        .as_deref()
                        .map(|img| img.to_lowercase().contains(k))
                        .unwrap_or(false)
            })
            .map(|c| ContainerDto {
                id: c.id.as_deref().unwrap_or_default().chars().take(12).collect(),
                names: c.names.unwrap_or_default(),
                image: c.image.unwrap_or_default(),
                state: state_label(&c.state),
                status: c.status.unwrap_or_default(),
                created: unix_to_rfc3339(c.created),
            })
            .collect();
        items.sort_by(|a, b| b.created.cmp(&a.created));
        Ok(items)
    }

    /// 容器实时指标快照：两次采样间隔 1 秒，计算 CPU / 网络速率
    pub async fn stats_snapshot(&self) -> AppResult<Vec<ContainerStatDto>> {
        let list = self
            .docker
            .list_containers(Some(ListContainersOptions {
                all: false,
                ..Default::default()
            }))
            .await
            .map_err(|_| Self::unavailable())?;

        let mut first: Vec<(String, String, bollard::models::ContainerStatsResponse)> = Vec::new();
        for c in &list {
            let id = c.id.clone().unwrap_or_default();
            if id.is_empty() {
                continue;
            }
            let name = c
                .names
                .clone()
                .and_then(|n| n.first().cloned())
                .unwrap_or_default();
            if let Some(Ok(s)) = self.docker.stats(&id, None).next().await {
                first.push((id, name, s));
            }
        }

        tokio::time::sleep(Duration::from_secs(1)).await;

        let net_sum = |s: &bollard::models::ContainerStatsResponse| -> (u64, u64) {
            let (mut rx, mut tx) = (0u64, 0u64);
            if let Some(m) = &s.networks {
                for n in m.values() {
                    rx += n.rx_bytes.unwrap_or(0);
                    tx += n.tx_bytes.unwrap_or(0);
                }
            }
            (rx, tx)
        };
        let blkio_sum = |s: &bollard::models::ContainerStatsResponse| -> (u64, u64) {
            let (mut r, mut w) = (0u64, 0u64);
            if let Some(entries) = s
                .blkio_stats
                .as_ref()
                .and_then(|b| b.io_service_bytes_recursive.as_ref())
            {
                for e in entries {
                    match e.op.as_deref() {
                        Some("Read") => r += e.value.unwrap_or(0),
                        Some("Write") => w += e.value.unwrap_or(0),
                        _ => {}
                    }
                }
            }
            (r, w)
        };

        let mut out = Vec::new();
        for (id, name, s1) in first {
            let Some(Ok(s2)) = self.docker.stats(&id, None).next().await else {
                continue;
            };
            let cpu = match (&s1.cpu_stats, &s2.cpu_stats) {
                (Some(c1), Some(c2)) => {
                    let t1 = c1.cpu_usage.as_ref().and_then(|u| u.total_usage).unwrap_or(0);
                    let t2 = c2.cpu_usage.as_ref().and_then(|u| u.total_usage).unwrap_or(0);
                    let sys1 = c1.system_cpu_usage.unwrap_or(0);
                    let sys2 = c2.system_cpu_usage.unwrap_or(0);
                    let cpus = c2.online_cpus.unwrap_or(1) as f64;
                    if sys2 > sys1 {
                        (t2 - t1) as f64 / (sys2 - sys1) as f64 * cpus * 100.0
                    } else {
                        0.0
                    }
                }
                _ => 0.0,
            };
            let (mem_usage, mem_limit) = match &s2.memory_stats {
                Some(m) => (m.usage.unwrap_or(0), m.limit.unwrap_or(0)),
                None => (0, 0),
            };
            let (rx1, tx1) = net_sum(&s1);
            let (rx2, tx2) = net_sum(&s2);
            let (br1, bw1) = blkio_sum(&s1);
            let (br2, bw2) = blkio_sum(&s2);
            out.push(ContainerStatDto {
                id: id.chars().take(12).collect(),
                name: name.trim_start_matches('/').to_string(),
                cpu_percent: (cpu * 10.0).round() / 10.0,
                mem_usage,
                mem_limit,
                mem_percent: if mem_limit > 0 {
                    (mem_usage as f64 / mem_limit as f64 * 1000.0).round() / 10.0
                } else {
                    0.0
                },
                net_rx_per_sec: rx2.saturating_sub(rx1),
                net_tx_per_sec: tx2.saturating_sub(tx1),
                blk_read_per_sec: br2.saturating_sub(br1),
                blk_write_per_sec: bw2.saturating_sub(bw1),
            });
        }
        Ok(out)
    }

    pub async fn container_action(&self, id: &str, action: &str, force: bool) -> AppResult<()> {
        self.ensure_available().await?;
        match action {
            "start" => {
                self.docker
                    .start_container(id, None)
                    .await
                    .map_err(|e| Self::bollard_error(e))?;
            }
            "stop" => {
                self.docker
                    .stop_container(id, None)
                    .await
                    .map_err(|e| Self::bollard_error(e))?;
            }
            "restart" => {
                self.docker
                    .restart_container(id, None)
                    .await
                    .map_err(|e| Self::bollard_error(e))?;
            }
            "remove" => {
                self.docker
                    .remove_container(
                        id,
                        Some(RemoveContainerOptions {
                            force,
                            ..Default::default()
                        }),
                    )
                    .await
                    .map_err(|e| Self::bollard_error(e))?;
            }
            other => return Err(AppError::BadRequest(format!("不支持的操作: {other}"))),
        }
        Ok(())
    }

    /// 容器日志（非 follow，限制大小与时长）
    pub async fn logs(&self, id: &str, tail: &str) -> AppResult<String> {
        self.ensure_available().await?;
        let tail = match tail.parse::<i32>() {
            Ok(n) if n > 0 => n.to_string(),
            _ => "200".to_string(),
        };
        let stream = self.docker.logs(
            id,
            Some(LogsOptions {
                stdout: true,
                stderr: true,
                tail,
                ..Default::default()
            }),
        );
        let collect = async {
            let mut out = String::new();
            tokio::pin!(stream);
            while let Some(item) = stream.next().await {
                let line = item.map_err(|e| Self::bollard_error(e))?;
                out.push_str(&line.to_string());
                if out.len() > 200_000 {
                    break;
                }
            }
            Ok::<String, AppError>(out)
        };
        match tokio::time::timeout(Duration::from_secs(10), collect).await {
            Ok(result) => result,
            Err(_) => Err(AppError::BadRequest("读取日志超时".into())),
        }
    }

    pub async fn images(&self) -> AppResult<Vec<ImageDto>> {
        self.ensure_available().await?;
        let list = self
            .docker
            .list_images(Some(ListImagesOptions {
                all: false,
                ..Default::default()
            }))
            .await
            .map_err(|_| Self::unavailable())?;
        let mut items: Vec<ImageDto> = list
            .into_iter()
            .map(|img| ImageDto {
                id: img.id.trim_start_matches("sha256:").chars().take(12).collect(),
                repo_tags: img.repo_tags,
                size: img.size,
                created: unix_to_rfc3339(img.created),
            })
            .collect();
        // 固定按创建时间倒序，避免 docker API 返回顺序变化导致列表跳动
        items.sort_by(|a, b| b.created.cmp(&a.created));
        Ok(items)
    }

    /// 拉取镜像：走 docker CLI（继承 ~/.docker/config.json 的仓库凭证），后台任务执行
    pub fn pull_image(&self, reference: &str) -> AppResult<String> {
        let reference = reference.trim();
        if reference.is_empty() || reference.contains(' ') {
            return Err(AppError::BadRequest("镜像引用不合法".into()));
        }
        let task_id = self.tasks.create("pull");
        let store = self.tasks.clone();
        let id = task_id.clone();
        let reference = reference.to_string();
        tokio::spawn(async move {
            store.push(&id, format!("$ pull {reference}"));
            let mut child = match tokio::process::Command::new("docker")
                .arg("pull")
                .arg(&reference)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
            {
                Ok(c) => c,
                Err(e) => {
                    store.push(&id, format!("启动 docker 失败: {e}"));
                    store.set_status(&id, "failed");
                    return;
                }
            };
            let mut handles = Vec::new();
            if let Some(out) = child.stdout.take() {
                let (st, id2) = (store.clone(), id.clone());
                handles.push(tokio::spawn(async move { Self::pump_output(st, id2, out).await; }));
            }
            if let Some(err) = child.stderr.take() {
                let (st, id2) = (store.clone(), id.clone());
                handles.push(tokio::spawn(async move { Self::pump_output(st, id2, err).await; }));
            }
            for h in handles {
                let _ = h.await;
            }
            let ok = child.wait().await.map(|s| s.success()).unwrap_or(false);
            store.set_status(&id, if ok { "success" } else { "failed" });
        });
        Ok(task_id)
    }

    /// 读取子进程输出流并逐行推送任务进度
    async fn pump_output(store: Arc<TaskStore>, id: String, stream: impl tokio::io::AsyncRead + Unpin) {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let t = line.trim();
            if !t.is_empty() {
                store.push(&id, t.to_string());
            }
        }
    }

    pub async fn remove_image(&self, id: &str, force: bool) -> AppResult<()> {
        self.ensure_available().await?;
        self.docker
            .remove_image(
                id,
                Some(RemoveImageOptions {
                    force,
                    ..Default::default()
                }),
                None,
            )
            .await
            .map_err(|e| Self::bollard_error(e))?;
        Ok(())
    }

    pub async fn networks(&self) -> AppResult<Vec<NetworkDto>> {
        self.ensure_available().await?;
        let list = self
            .docker
            .list_networks(None)
            .await
            .map_err(|_| Self::unavailable())?;
        Ok(list
            .into_iter()
            .map(|n| NetworkDto {
                name: n.name.unwrap_or_default(),
                id: n.id.unwrap_or_default().chars().take(12).collect(),
                driver: n.driver.unwrap_or_default(),
                scope: n.scope.unwrap_or_default(),
            })
            .collect())
    }

    pub async fn volumes(&self) -> AppResult<Vec<VolumeDto>> {
        self.ensure_available().await?;
        let list = self
            .docker
            .list_volumes(Some(bollard::query_parameters::ListVolumesOptions::default()))
            .await
            .map_err(|_| Self::unavailable())?;
        Ok(list
            .volumes
            .unwrap_or_default()
            .into_iter()
            .map(|v| VolumeDto {
                name: v.name,
                driver: v.driver,
                mountpoint: v.mountpoint,
            })
            .collect())
    }

    pub async fn create_volume(&self, name: &str) -> AppResult<()> {
        self.ensure_available().await?;
        let name = name.trim();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') {
            return Err(AppError::BadRequest("卷名称仅支持字母、数字、-、_、.".into()));
        }
        self.docker
            .create_volume(bollard::models::VolumeCreateRequest {
                name: Some(name.into()),
                ..Default::default()
            })
            .await
            .map_err(|e| Self::bollard_error(e))?;
        Ok(())
    }

    pub async fn remove_volume(&self, name: &str, force: bool) -> AppResult<()> {
        self.ensure_available().await?;
        self.docker
            .remove_volume(
                name,
                Some(bollard::query_parameters::RemoveVolumeOptions {
                    force,
                    ..Default::default()
                }),
            )
            .await
            .map_err(|e| Self::bollard_error(e))?;
        Ok(())
    }

    async fn ensure_available(&self) -> AppResult<()> {
        match tokio::time::timeout(Duration::from_secs(3), self.docker.ping()).await {
            Ok(Ok(_)) => Ok(()),
            _ => Err(Self::unavailable()),
        }
    }

    /// 容器是否存在且可访问
    pub async fn ensure_exists(&self, id: &str) -> AppResult<()> {
        self.ensure_available().await?;
        self.docker
            .inspect_container(id, None)
            .await
            .map_err(|e| Self::bollard_error(e))?;
        Ok(())
    }

    pub fn client(&self) -> Arc<Docker> {
        self.docker.clone()
    }

    // ---------- Docker 守护进程配置（/etc/docker/daemon.json） ----------

    fn daemon_str_list(v: &serde_json::Value, key: &str) -> Vec<String> {
        v.get(key)
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 读取当前守护进程配置（daemon.json 缺失时给默认值）
    pub async fn daemon_config(&self) -> AppResult<DockerDaemonConfig> {
        let raw =
            tokio::fs::read_to_string(DAEMON_JSON_PATH).await.unwrap_or_else(|_| "{}".into());
        let v: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!({}));
        let log_opts = v.get("log-opts").and_then(|x| x.as_object());
        let cgroup_systemd = v
            .get("exec-opts")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str())
                    .any(|s| s.contains("native.cgroupdriver=systemd"))
            })
            .unwrap_or(false);
        let nvidia = std::path::Path::new("/usr/bin/nvidia-container-runtime").exists()
            || std::path::Path::new("/usr/local/bin/nvidia-container-runtime").exists()
            || v.get("runtimes")
                .and_then(|x| x.as_object())
                .map(|m| m.contains_key("nvidia"))
                .unwrap_or(false);
        Ok(DockerDaemonConfig {
            registry_mirrors: Self::daemon_str_list(&v, "registry-mirrors"),
            insecure_registries: Self::daemon_str_list(&v, "insecure-registries"),
            ipv6: v.get("ipv6").and_then(|x| x.as_bool()).unwrap_or(false),
            log_rotation: v.get("log-opts").is_some(),
            log_max_size: log_opts
                .and_then(|o| o.get("max-size"))
                .and_then(|s| s.as_str())
                .unwrap_or("50m")
                .to_string(),
            log_max_file: log_opts
                .and_then(|o| o.get("max-file"))
                .and_then(|s| s.as_str())
                .and_then(|s| s.parse().ok())
                .unwrap_or(3),
            iptables: v.get("iptables").and_then(|x| x.as_bool()).unwrap_or(true),
            live_restore: v.get("live-restore").and_then(|x| x.as_bool()).unwrap_or(false),
            cgroup_driver: if cgroup_systemd {
                "systemd".into()
            } else {
                "cgroupfs".into()
            },
            socket_path: std::env::var("DOCKER_HOST")
                .unwrap_or_else(|_| "unix:///var/run/docker.sock".into()),
            nvidia_runtime: nvidia,
            daemon_json_path: DAEMON_JSON_PATH.into(),
        })
    }

    /// 写回 daemon.json（保留文件中的未知字段）
    pub async fn write_daemon_config(&self, cfg: &DockerDaemonConfig) -> AppResult<()> {
        let raw =
            tokio::fs::read_to_string(DAEMON_JSON_PATH).await.unwrap_or_else(|_| "{}".into());
        let mut v: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!({}));
        let obj = v
            .as_object_mut()
            .ok_or_else(|| AppError::BadRequest("daemon.json 顶层不是对象".into()))?;
        obj.insert("registry-mirrors".into(), serde_json::json!(cfg.registry_mirrors));
        obj.insert(
            "insecure-registries".into(),
            serde_json::json!(cfg.insecure_registries),
        );
        obj.insert("ipv6".into(), serde_json::json!(cfg.ipv6));
        obj.insert("iptables".into(), serde_json::json!(cfg.iptables));
        obj.insert("live-restore".into(), serde_json::json!(cfg.live_restore));
        if cfg.log_rotation {
            obj.insert("log-driver".into(), serde_json::json!("json-file"));
            obj.insert(
                "log-opts".into(),
                serde_json::json!({ "max-size": cfg.log_max_size, "max-file": cfg.log_max_file }),
            );
        } else {
            obj.remove("log-driver");
            obj.remove("log-opts");
        }
        if cfg.cgroup_driver == "systemd" {
            obj.insert(
                "exec-opts".into(),
                serde_json::json!(["native.cgroupdriver=systemd"]),
            );
        } else {
            obj.remove("exec-opts");
        }
        let pretty = serde_json::to_string_pretty(&v)
            .map_err(|e| AppError::BadRequest(format!("序列化 daemon.json 失败: {e}")))?;
        tokio::fs::write(DAEMON_JSON_PATH, pretty)
            .await
            .map_err(|e| AppError::BadRequest(format!("写入 daemon.json 失败: {e}")))?;
        Ok(())
    }

    /// 重启 Docker 守护进程使配置生效
    pub async fn restart_docker(&self) -> AppResult<()> {
        let out = tokio::process::Command::new("systemctl")
            .args(["restart", "docker"])
            .output()
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("执行 systemctl 失败: {e}")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(AppError::BadRequest(if err.is_empty() {
                "重启 Docker 失败".into()
            } else {
                err
            }));
        }
        Ok(())
    }

    /// 读取 daemon.json 原文（全部配置 tab 用）
    pub async fn daemon_raw(&self) -> AppResult<String> {
        Ok(tokio::fs::read_to_string(DAEMON_JSON_PATH)
            .await
            .unwrap_or_else(|_| "{}".into()))
    }

    /// 校验并写回 daemon.json 原文
    pub async fn write_daemon_raw(&self, raw: &str) -> AppResult<()> {
        let v: serde_json::Value = serde_json::from_str(raw)
            .map_err(|e| AppError::BadRequest(format!("JSON 解析失败: {e}")))?;
        if !v.is_object() {
            return Err(AppError::BadRequest("daemon.json 顶层必须是 JSON 对象".into()));
        }
        let pretty = serde_json::to_string_pretty(&v)
            .map_err(|e| AppError::BadRequest(format!("序列化失败: {e}")))?;
        tokio::fs::write(DAEMON_JSON_PATH, pretty)
            .await
            .map_err(|e| AppError::BadRequest(format!("写入 daemon.json 失败: {e}")))?;
        Ok(())
    }

    fn bollard_error(e: bollard::errors::Error) -> AppError {
        AppError::BadRequest(format!("Docker 操作失败: {e}"))
    }
}

const DAEMON_JSON_PATH: &str = "/etc/docker/daemon.json";

/// 容器终端桥接：WebSocket <-> exec 的 stdin/stdout
pub async fn terminal_bridge(
    docker: Arc<Docker>,
    id: String,
    mut socket: axum::extract::ws::WebSocket,
) {
    use axum::extract::ws::Message;
    use bollard::exec::StartExecOptions;
    use bollard::models::ExecConfig;
    use bollard::exec::StartExecResults;
    use tokio::io::AsyncWriteExt;

    let config = ExecConfig {
        attach_stdin: Some(true),
        attach_stdout: Some(true),
        attach_stderr: Some(true),
        tty: Some(true),
        cmd: Some(vec!["/bin/sh".into()]),
        ..Default::default()
    };
    let created = match docker.create_exec(&id, config).await {
        Ok(c) => c,
        Err(e) => {
            let _ = socket
                .send(Message::Text(format!("创建 exec 失败: {e}\n").into()))
                .await;
            let _ = socket.close().await;
            return;
        }
    };

    let (mut output, mut input) = match docker
        .start_exec(
            &created.id,
            Some(StartExecOptions {
                detach: false,
                tty: true,
                ..Default::default()
            }),
        )
        .await
    {
        Ok(StartExecResults::Attached { output, input }) => (output, input),
        Ok(_) => return,
        Err(e) => {
            let _ = socket
                .send(Message::Text(format!("启动 exec 失败: {e}\n").into()))
                .await;
            let _ = socket.close().await;
            return;
        }
    };

    let (mut sink, mut stream) = socket.split();

    // stdin: WebSocket 消息写入 exec 输入
    let stdin_task = tokio::spawn(async move {
        while let Some(msg) = stream.next().await {
            let bytes = match msg {
                Ok(Message::Text(t)) => t.as_str().as_bytes().to_vec(),
                Ok(Message::Binary(b)) => b.to_vec(),
                Ok(Message::Close(_)) | Err(_) => break,
                Ok(_) => continue,
            };
            if input.write_all(&bytes).await.is_err() {
                break;
            }
        }
    });

    // stdout: exec 输出回写 WebSocket
    while let Some(item) = output.next().await {
        match item {
            Ok(line) => {
                if sink.send(Message::Text(line.to_string().into())).await.is_err() {
                    break;
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "容器 exec 输出流结束");
                break;
            }
        }
    }
    stdin_task.abort();
}

fn unix_to_rfc3339(ts: impl Into<Option<i64>>) -> String {
    let Some(ts) = ts.into() else {
        return String::new();
    };
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|t| t.to_rfc3339())
        .unwrap_or_default()
}

fn state_label(state: &Option<ContainerSummaryStateEnum>) -> String {
    match state {
        Some(ContainerSummaryStateEnum::RUNNING) => "running".into(),
        Some(ContainerSummaryStateEnum::CREATED) => "created".into(),
        Some(ContainerSummaryStateEnum::EXITED) => "exited".into(),
        Some(ContainerSummaryStateEnum::PAUSED) => "paused".into(),
        Some(ContainerSummaryStateEnum::RESTARTING) => "restarting".into(),
        _ => "unknown".into(),
    }
}
