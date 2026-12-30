//! 面板快照备份：数据库一致性拷贝 + 数据目录内容打包
//!
//! 恢复采用两段式：暂存到 restore/pending，面板启动时应用（避免运行中替换数据库）。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use flate2::write::GzEncoder;
use flate2::Compression;
use sqlx::SqlitePool;

use crate::dto::Snapshot;
use crate::error::{AppError, AppResult};
use crate::service::tasks::TaskStore;

/// 快照不包含的目录（数据目录下相对路径）：备份自身/临时/可再生内容
const EXCLUDE_DIRS: [&str; 5] = [
    "snapshots",
    "restore-staging",
    "restore",
    "db-backups",
    "downloads",
];

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<Snapshot>> {
    let rows =
        sqlx::query_as::<_, Snapshot>("SELECT id, name, note, size, version, created_at FROM snapshots ORDER BY id DESC")
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

fn snap_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("snapshots")
}

/// 创建快照（异步任务）：VACUUM INTO 一致性拷贝数据库 → 打包数据目录
pub fn spawn_create(
    pool: SqlitePool,
    data_dir: PathBuf,
    tasks: Arc<TaskStore>,
    note: String,
) -> String {
    let task_id = tasks.create("snapshot");
    let tid = task_id.clone();
    tokio::spawn(async move {
        let name = format!(
            "snapshot-{}",
            chrono::Utc::now().format("%Y%m%d-%H%M%S")
        );
        let result = do_create(&pool, &data_dir, &name, &note, &tasks, &tid).await;
        match result {
            Ok(size) => {
                tasks.push(&tid, format!("快照已创建（{} MB）", size / 1024 / 1024));
                tasks.set_status(&tid, "success");
            }
            Err(e) => {
                tasks.push(&tid, format!("快照创建失败: {}", e.detail()));
                tasks.set_status(&tid, "failed");
            }
        }
    });
    task_id
}

async fn do_create(
    pool: &SqlitePool,
    data_dir: &Path,
    name: &str,
    note: &str,
    tasks: &Arc<TaskStore>,
    task_id: &str,
) -> AppResult<i64> {
    let dir = snap_dir(data_dir);
    tokio::fs::create_dir_all(&dir).await?;
    let tmp = dir.join(format!(".tmp-{name}"));
    tokio::fs::create_dir_all(&tmp).await?;

    // 1. 数据库一致性拷贝
    tasks.push(task_id, "备份数据库...".to_string());
    // 先落库（快照副本将包含本条记录），任一步失败则清理行与文件
    let final_path = dir.join(format!("{name}.tar.gz"));
    sqlx::query(
        "INSERT INTO snapshots (name, note, path, size, version) VALUES (?, ?, ?, 0, ?)",
    )
    .bind(name)
    .bind(note)
    .bind(final_path.to_string_lossy().to_string())
    .bind(env!("CARGO_PKG_VERSION"))
    .execute(pool)
    .await?;
    let row_id: (i64,) = sqlx::query_as("SELECT last_insert_rowid()")
        .fetch_one(pool)
        .await?;
    let cleanup_fail = |e: AppError| async {
        let _ = sqlx::query("DELETE FROM snapshots WHERE id = ?")
            .bind(row_id.0)
            .execute(pool)
            .await;
        let _ = tokio::fs::remove_file(&final_path).await;
        Err(e)
    };
    let db_tmp = tmp.join("openpanel.db");
    if let Err(e) = sqlx::query("VACUUM INTO ?")
        .bind(db_tmp.to_string_lossy().to_string())
        .execute(pool)
        .await
    {
        return cleanup_fail(AppError::Internal(anyhow::anyhow!("数据库备份失败: {e}"))).await;
    }

    // 2. 清单
    let manifest = serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "createdAt": chrono::Utc::now().to_rfc3339(),
        "note": note,
        "hostname": hostname(),
    });
    let manifest_bytes = match serde_json::to_vec_pretty(&manifest) {
        Ok(v) => v,
        Err(e) => return cleanup_fail(AppError::Internal(anyhow::anyhow!("清单序列化失败: {e}"))).await,
    };
    if let Err(e) = tokio::fs::write(tmp.join("manifest.json"), manifest_bytes).await {
        return cleanup_fail(AppError::Internal(anyhow::anyhow!("清单写入失败: {e}"))).await;
    }

    // 3. 打包数据目录内容
    tasks.push(task_id, "打包数据目录...".to_string());
    let (size, file_count) = {
        let data_dir = data_dir.to_path_buf();
        let final_path = final_path.clone();
        let tasks = tasks.clone();
        let task_id = task_id.to_string();
        let tmp = tmp.clone();
        let packed = tokio::task::spawn_blocking(move || -> anyhow::Result<(i64, u64)> {
            let file = std::fs::File::create(&final_path)?;
            let enc = GzEncoder::new(file, Compression::default());
            let mut builder = tar::Builder::new(enc);
            let mut count = 0u64;
            walk_and_append(&data_dir, &tmp, &mut builder, &mut count)?;
            let mut enc = builder.into_inner()?;
            enc.finish()?;
            let _ = std::fs::remove_dir_all(&tmp);
            let size = std::fs::metadata(&final_path)?.len() as i64;
            tasks.push(&task_id, format!("共 {count} 个文件"));
            Ok((size, count))
        })
        .await
        .map_err(|e| anyhow::anyhow!("打包任务异常: {e}"))?;
        match packed.map_err(AppError::from) {
            Ok(v) => v,
            Err(e) => return cleanup_fail(e).await,
        }
    };
    if let Err(e) = sqlx::query("UPDATE snapshots SET size = ? WHERE id = ?")
        .bind(size)
        .bind(row_id.0)
        .execute(pool)
        .await
    {
        return cleanup_fail(AppError::Internal(anyhow::anyhow!("快照记录更新失败: {e}"))).await;
    }
    tracing::info!("快照已创建: {name}（{} bytes, {file_count} 文件）", size);
    Ok(size)
}

fn hostname() -> String {
    std::fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// 递归打包 data_dir（排除 EXCLUDE_DIRS 与临时目录），manifest/db 以 tmp 内版本为准
fn walk_and_append(
    data_dir: &Path,
    tmp: &Path,
    builder: &mut tar::Builder<impl std::io::Write>,
    count: &mut u64,
) -> AppResult<()> {
    // tmp 内容已写入：db 与 manifest 直接追加
    for entry in ["openpanel.db", "manifest.json"] {
        let p = tmp.join(entry);
        if p.exists() {
            builder.append_path_with_name(&p, entry)?;
            *count += 1;
        }
    }
    let mut stack = vec![data_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        for ent in rd.flatten() {
            let path = ent.path();
            let rel = match path.strip_prefix(data_dir) {
                Ok(r) => r.to_path_buf(),
                Err(_) => continue,
            };
            let is_top = rel.components().count() == 1;
            if is_top {
                if let Some(n) = rel.file_name().and_then(|s| s.to_str()) {
                    if EXCLUDE_DIRS.contains(&n) {
                        continue;
                    }
                }
            }
            let meta = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                if builder.append_path_with_name(&path, &rel).is_ok() {
                    *count += 1;
                }
            }
        }
    }
    Ok(())
}

pub async fn remove(pool: &SqlitePool, id: i64) -> AppResult<()> {
    let row: (String,) = sqlx::query_as("SELECT path FROM snapshots WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("快照不存在".into()))?;
    let _ = tokio::fs::remove_file(&row.0).await;
    sqlx::query("DELETE FROM snapshots WHERE id = ?").bind(id).execute(pool).await?;
    tracing::info!("快照已删除: {id}");
    Ok(())
}

pub async fn path_of(pool: &SqlitePool, id: i64) -> AppResult<String> {
    let row: (String,) = sqlx::query_as("SELECT path FROM snapshots WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("快照不存在".into()))?;
    Ok(row.0)
}

/// 恢复第一段：校验快照并暂存到 restore/pending，重启后生效
pub async fn stage_restore(pool: &SqlitePool, data_dir: &Path, id: i64) -> AppResult<()> {
    let path = path_of(pool, id).await?;
    let file = std::fs::File::open(&path)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("快照文件不可读: {e}")))?;
    let dec = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(dec);

    let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let staging = data_dir.join(format!("restore-staging/{ts}"));
    tokio::fs::create_dir_all(&staging).await?;
    archive
        .unpack(&staging)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("快照解压失败: {e}")))?;

    if !staging.join("openpanel.db").exists() || !staging.join("manifest.json").exists() {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(AppError::BadRequest(
            "快照内容不完整（缺少数据库或清单），已中止".into(),
        ));
    }

    let restore_dir = data_dir.join("restore");
    let pending = restore_dir.join("pending");
    if pending.exists() {
        let _ = tokio::fs::remove_dir_all(&pending).await;
    }
    tokio::fs::create_dir_all(&restore_dir).await?;
    tokio::fs::rename(&staging, &pending).await?;
    tracing::info!("快照 {id} 已暂存，重启后应用");
    Ok(())
}

/// 面板启动时调用：应用待恢复的快照（数据库替换 + 目录合并），然后清除暂存
pub fn apply_pending_restore(data_dir: &Path) {
    let pending = data_dir.join("restore/pending");
    if !pending.is_dir() {
        return;
    }
    let db_path = data_dir.join("openpanel.db");
    let staged_db = pending.join("openpanel.db");
    if !staged_db.exists() {
        let failed = data_dir.join(format!(
            "restore/failed-{}",
            chrono::Utc::now().format("%Y%m%d-%H%M%S")
        ));
        let _ = tokio::fs::rename(&pending, &failed);
        tracing::error!("待恢复快照缺少数据库，已移至 {failed:?}");
        return;
    }
    // 数据库替换（连同 wal/shm 一并清除）
    let _ = std::fs::remove_file(format!("{}-wal", db_path.display()));
    let _ = std::fs::remove_file(format!("{}-shm", db_path.display()));
    if let Err(e) = std::fs::remove_file(&db_path) {
        tracing::error!("恢复失败（移除旧数据库）: {e}");
        return;
    }
    if let Err(e) = std::fs::rename(&staged_db, &db_path) {
        tracing::error!("恢复失败（替换数据库）: {e}");
        return;
    }
    // 其余内容合并进数据目录
    if let Ok(rd) = std::fs::read_dir(&pending) {
        for ent in rd.flatten() {
            let name = ent.file_name();
            let name_str = name.to_string_lossy().to_string();
            if name_str == "manifest.json" {
                continue;
            }
            let src = ent.path();
            let dst = data_dir.join(&name);
            if src.is_dir() {
                let _ = std::fs::remove_dir_all(&dst);
                let _ = std::fs::rename(&src, &dst);
            } else if src.is_file() {
                let _ = std::fs::copy(&src, &dst);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&pending);
    tracing::info!("待恢复快照已应用");
}
