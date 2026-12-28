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

use crate::dto::{ContainerDto, DockerStatus, ImageDto, NetworkDto, VolumeDto};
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

    /// 拉取镜像：后台任务执行，返回任务 id 供轮询进度
    pub fn pull_image(&self, reference: &str) -> AppResult<String> {
        let reference = reference.trim();
        if reference.is_empty() || reference.contains(' ') {
            return Err(AppError::BadRequest("镜像引用不合法".into()));
        }
        let task_id = self.tasks.create("pull");
        let docker = self.docker.clone();
        let store = self.tasks.clone();
        let id = task_id.clone();
        let reference = reference.to_string();
        tokio::spawn(async move {
            store.push(&id, format!("$ pull {reference}"));
            let options = CreateImageOptions {
                from_image: Some(reference.clone()),
                ..Default::default()
            };
            let stream = docker.create_image(Some(options), None, None);
            tokio::pin!(stream);
            let mut ok = true;
            while let Some(item) = stream.next().await {
                match item {
                    Ok(info) => {
                        let line = format!(
                            "{} {}",
                            info.id.as_deref().unwrap_or(""),
                            info.status.as_deref().unwrap_or("")
                        );
                        store.push(&id, line.trim().to_string());
                        if let Some(detail) = &info.error_detail {
                            ok = false;
                            store.push(&id, format!("错误: {:?}", detail.message));
                        }
                    }
                    Err(e) => {
                        ok = false;
                        store.push(&id, format!("拉取失败: {e}"));
                        break;
                    }
                }
            }
            store.set_status(&id, if ok { "success" } else { "failed" });
        });
        Ok(task_id)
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

    fn bollard_error(e: bollard::errors::Error) -> AppError {
        AppError::BadRequest(format!("Docker 操作失败: {e}"))
    }
}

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
