use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;

use chrono::Utc;
use serde::Serialize;

/// 异步任务状态（安装、镜像拉取等长耗时操作）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskState {
    pub id: String,
    /// running | success | failed
    pub status: String,
    pub lines: Vec<String>,
    pub created_at: String,
}

const MAX_LINES: usize = 500;

/// 异步任务存储：TaskStore 由 AppState 以 Arc 持有，
/// 后台任务通过 `self: Arc<Self>` 方法克隆引用写入进度
#[derive(Default)]
pub struct TaskStore {
    tasks: Mutex<HashMap<String, TaskState>>,
}

impl TaskStore {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// 创建任务占位并返回 id
    pub fn create(&self, prefix: &str) -> String {
        let id = format!("{prefix}-{}", Utc::now().timestamp_millis());
        self.tasks.lock().unwrap().insert(
            id.clone(),
            TaskState {
                id: id.clone(),
                status: "running".into(),
                lines: Vec::new(),
                created_at: Utc::now().to_rfc3339(),
            },
        );
        id
    }

    pub fn push(&self, id: &str, line: impl Into<String>) {
        if let Some(task) = self.tasks.lock().unwrap().get_mut(id) {
            if task.lines.len() < MAX_LINES {
                task.lines.push(line.into());
            }
        }
    }

    pub fn set_status(&self, id: &str, status: &str) {
        if let Some(task) = self.tasks.lock().unwrap().get_mut(id) {
            task.status = status.into();
        }
    }

    pub fn get(&self, id: &str) -> Option<TaskState> {
        self.tasks.lock().unwrap().get(id).cloned()
    }

    /// 后台顺序执行命令列表（如一键安装），输出逐行写入任务日志
    pub fn run_commands(self: Arc<Self>, prefix: &str, commands: Vec<Vec<String>>) -> String {
        let id = self.create(prefix);
        let store = self;
        let task_id = id.clone();
        tokio::spawn(async move {
            let mut ok = true;
            for cmd in commands {
                if cmd.is_empty() {
                    continue;
                }
                store.push(&task_id, format!("$ {}", cmd.join(" ")));
                let mut command = tokio::process::Command::new(&cmd[0]);
                command.args(&cmd[1..]);
                if cmd[0] == "apt-get" || cmd[0] == "apt" {
                    command.env("DEBIAN_FRONTEND", "noninteractive");
                }
                match command.output().await {
                    Ok(out) => {
                        let stdout = String::from_utf8_lossy(&out.stdout);
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        for line in stdout.lines().take(40) {
                            store.push(&task_id, line.to_string());
                        }
                        for line in stderr.lines().take(20) {
                            store.push(&task_id, line.to_string());
                        }
                        if !out.status.success() {
                            ok = false;
                            store.push(&task_id, format!("命令失败，退出码 {:?}", out.status.code()));
                            break;
                        }
                    }
                    Err(e) => {
                        ok = false;
                        store.push(&task_id, format!("执行失败: {e}"));
                        break;
                    }
                }
            }
            store.set_status(&task_id, if ok { "success" } else { "failed" });
        });
        id
    }
}
