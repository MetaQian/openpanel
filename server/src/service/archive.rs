use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, AppResult};

/// 打包为 tar.gz（支持多路径），返回归档路径
pub async fn compress(paths: &[PathBuf], dest: &Path) -> AppResult<PathBuf> {
    if paths.is_empty() {
        return Err(AppError::BadRequest("未选择要压缩的文件".into()));
    }
    if !dest.is_dir() {
        return Err(AppError::BadRequest(format!(
            "输出目录不存在: {}",
            dest.display()
        )));
    }
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let stem = if paths.len() == 1 {
        paths[0]
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archive".into())
    } else {
        format!("archive-{stamp}")
    };
    let archive = dest.join(format!("{stem}-{stamp}.tar.gz"));

    let out = archive.clone();
    let paths = paths.to_vec();
    tokio::task::spawn_blocking(move || -> AppResult<PathBuf> {
        let file = std::fs::File::create(&out)?;
        let gz = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        let mut builder = tar::Builder::new(gz);
        for path in &paths {
            let name = path
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_else(|| std::ffi::OsString::from("item"));
            let meta = std::fs::symlink_metadata(path)?;
            if meta.is_dir() {
                builder.append_dir_all(name, path)?;
            } else if meta.is_symlink() {
                let target = std::fs::read_link(path)?;
                let mut header = tar::Header::new_gnu();
                header.set_entry_type(tar::EntryType::Symlink);
                builder.append_link(&mut header, name, target)?;
            } else {
                builder.append_path_with_name(path, name)?;
            }
        }
        builder.finish()?;
        Ok(out)
    })
    .await
    .map_err(|e| AppError::Internal(anyhow::anyhow!("打包任务失败: {e}")))?
}

/// 解压 tar.gz / tar 到目标目录（默认归档所在目录）
pub async fn extract(archive: &Path, dest: Option<&Path>) -> AppResult<()> {
    if !archive.is_file() {
        return Err(AppError::BadRequest(format!(
            "归档不存在: {}",
            archive.display()
        )));
    }
    let head = read_head(archive).await?;
    let dest = dest
        .map(PathBuf::from)
        .unwrap_or_else(|| archive.parent().unwrap_or(Path::new("/")).to_path_buf());
    // 目标目录不存在时自动创建
    std::fs::create_dir_all(&dest)?;
    let gzipped = head.starts_with(&[0x1f, 0x8b]);
    if !gzipped && !is_tar(&head) {
        return Err(AppError::BadRequest(
            "仅支持 .tar / .tar.gz 归档（暂不支持 zip）".into(),
        ));
    }

    let file = archive.to_path_buf();
    let target = dest.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let f = std::fs::File::open(&file)?;
        let reader: Box<dyn std::io::Read> = if gzipped {
            Box::new(flate2::read::GzDecoder::new(std::io::BufReader::new(f)))
        } else {
            Box::new(std::io::BufReader::new(f))
        };
        let mut ar = tar::Archive::new(reader);
        for entry in ar.entries()? {
            let mut entry = entry?;
            let raw = entry.path()?.into_owned();
            // tar-slip 防护：拒绝绝对路径与 .. 组件
            if raw.is_absolute() || raw.components().any(|c| c == Component::ParentDir) {
                return Err(AppError::BadRequest(format!(
                    "归档包含不安全路径: {}",
                    raw.display()
                )));
            }
            let out = target.join(&raw);
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let kind = entry.header().entry_type();
            if kind.is_dir() {
                std::fs::create_dir_all(&out)?;
            } else if kind.is_symlink() {
                let Some(target_cow) = entry.link_name()? else {
                    continue;
                };
                let link_target = target_cow.into_owned();
                if link_target.is_absolute()
                    || link_target.components().any(|c| c == Component::ParentDir)
                {
                    return Err(AppError::BadRequest("归档包含不安全符号链接".into()));
                }
                let _ = std::fs::remove_file(&out);
                std::os::unix::fs::symlink(link_target, &out)?;
            } else {
                let mut dst = std::fs::File::create(&out)?;
                std::io::copy(&mut entry, &mut dst)?;
                if let Ok(mode) = entry.header().mode() {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode & 0o7777));
                }
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::Internal(anyhow::anyhow!("解压任务失败: {e}")))?
}

/// 读取文件头 512 字节（tar 的 ustar 魔数在偏移 257）
async fn read_head(path: &Path) -> AppResult<Vec<u8>> {
    use tokio::io::AsyncReadExt;
    let mut f = tokio::fs::File::open(path).await?;
    let mut buf = vec![0u8; 512];
    let mut read = 0;
    while read < buf.len() {
        match f.read(&mut buf[read..]).await? {
            0 => break,
            n => read += n,
        }
    }
    buf.truncate(read);
    Ok(buf)
}

fn is_tar(head: &[u8]) -> bool {
    head.len() >= 262 && &head[257..262] == b"ustar"
}
