use std::path::{Component, Path, PathBuf};
use std::os::unix::fs::MetadataExt;

use crate::dto::{FileEntry, FileListResponse};
use crate::error::{AppError, AppResult};

/// 在线编辑的文件大小上限（2MB）
pub const MAX_EDIT_SIZE: u64 = 2 * 1024 * 1024;

/// 禁止删除/重命名/改权限的系统关键目录
const CRITICAL_DIRS: &[&str] = &[
    "/", "/bin", "/boot", "/dev", "/etc", "/lib", "/lib32", "/lib64", "/proc", "/sbin", "/sys", "/usr", "/var",
];

/// 校验并规范化路径：必须为绝对路径且不含 `..`
pub fn normalize_path(raw: &str) -> AppResult<PathBuf> {
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err(AppError::BadRequest(format!("路径必须为绝对路径: {raw}")));
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(AppError::BadRequest("路径不能包含 ..".into()));
    }
    let mut normalized = PathBuf::new();
    for comp in path.components() {
        normalized.push(comp.as_os_str());
    }
    Ok(normalized)
}

/// 关键目录保护
pub fn ensure_not_critical(path: &Path) -> AppResult<()> {
    let text = path.to_string_lossy().trim_end_matches('/').to_string();
    let text = if text.is_empty() { "/" } else { &text };
    if CRITICAL_DIRS.contains(&text) {
        return Err(AppError::BadRequest(format!("系统关键目录 {text} 禁止执行此操作")));
    }
    Ok(())
}

fn mode_str(is_dir: bool, is_symlink: bool, mode: u32) -> String {
    let mut s = String::new();
    s.push(if is_symlink { 'l' } else if is_dir { 'd' } else { '-' });
    for shift in [6u32, 3, 0] {
        let bits = (mode & (0o7 << shift)) >> shift;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        s.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    s
}

/// 列出目录内容（关键字过滤 + 目录优先排序 + 分页）
pub async fn list(dir: &Path, keyword: Option<&str>, page: u32, page_size: u32) -> AppResult<FileListResponse> {
    let meta = tokio::fs::metadata(dir)
        .await
        .map_err(|_| AppError::BadRequest(format!("目录不存在或无权限: {}", dir.display())))?;
    if !meta.is_dir() {
        return Err(AppError::BadRequest(format!("不是目录: {}", dir.display())));
    }

    let keyword_lower = keyword.map(|k| k.to_lowercase()).filter(|k| !k.is_empty());
    let mut entries: Vec<FileEntry> = Vec::new();
    let mut rd = tokio::fs::read_dir(dir).await?;
    while let Some(ent) = rd.next_entry().await? {
        let name = ent.file_name().to_string_lossy().into_owned();
        if let Some(k) = &keyword_lower {
            if !name.to_lowercase().contains(k) {
                continue;
            }
        }
        let symlink_meta = tokio::fs::symlink_metadata(&ent.path()).await?;
        let is_symlink = symlink_meta.file_type().is_symlink();
        // 跟随符号链接获取真实属性（大小/修改时间/权限）
        let meta = match tokio::fs::metadata(&ent.path()).await {
            Ok(m) => m,
            Err(_) => symlink_meta,
        };
        let is_dir = meta.is_dir();
        let mode = meta.mode();
        entries.push(FileEntry {
            name,
            path: ent.path().to_string_lossy().into_owned(),
            is_dir,
            is_symlink,
            size: meta.len(),
            mode: (mode & 0o7777) as u32,
            mode_str: mode_str(is_dir, is_symlink, (mode & 0o7777) as u32),
            modified_at: meta
                .modified()
                .ok()
                .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
                .unwrap_or_default(),
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let total = entries.len() as u32;
    let page = page.max(1);
    let start = ((page - 1) * page_size) as usize;
    let items = entries.into_iter().skip(start).take(page_size as usize).collect();

    // 根目录没有上级
    let parent_path = dir
        .parent()
        .map(|p| if p.as_os_str().is_empty() { "/".into() } else { p.to_string_lossy().into_owned() });
    Ok(FileListResponse {
        path: dir.to_string_lossy().into_owned(),
        parent_path,
        items,
        total,
        page,
        page_size,
    })
}

/// 读取文本文件（限制大小，拒绝二进制）
pub async fn read_text(path: &Path) -> AppResult<String> {
    let meta = tokio::fs::metadata(path)
        .await
        .map_err(|_| AppError::BadRequest(format!("文件不存在: {}", path.display())))?;
    if !meta.is_file() {
        return Err(AppError::BadRequest("不是普通文件".into()));
    }
    if meta.len() > MAX_EDIT_SIZE {
        return Err(AppError::BadRequest(format!(
            "文件超过在线编辑上限（{}），请下载后查看",
            human_size(meta.len())
        )));
    }
    let bytes = tokio::fs::read(path).await?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        return Err(AppError::BadRequest("二进制文件不支持在线编辑，请下载后查看".into()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// 写入文本文件（新建默认 0644）
pub async fn write_text(path: &Path, content: &str) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = path.parent() {
        if !parent.is_dir() {
            return Err(AppError::BadRequest(format!("父目录不存在: {}", parent.display())));
        }
    }
    let exists = path.is_file();
    tokio::fs::write(path, content.as_bytes()).await?;
    if !exists {
        let _ = tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).await;
    }
    Ok(())
}

pub async fn mkdir(path: &Path) -> AppResult<()> {
    ensure_not_critical(path)?;
    tokio::fs::create_dir_all(path).await?;
    Ok(())
}

pub async fn rename(from: &Path, to: &Path) -> AppResult<()> {
    ensure_not_critical(from)?;
    ensure_not_critical(to)?;
    tokio::fs::rename(from, to).await?;
    Ok(())
}

pub async fn remove(path: &Path) -> AppResult<()> {
    ensure_not_critical(path)?;
    let meta = tokio::fs::symlink_metadata(path)
        .await
        .map_err(|_| AppError::BadRequest(format!("路径不存在: {}", path.display())))?;
    if meta.is_dir() {
        tokio::fs::remove_dir_all(path).await?;
    } else {
        tokio::fs::remove_file(path).await?;
    }
    Ok(())
}

pub async fn chmod(path: &Path, mode_str: &str) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    ensure_not_critical(path)?;
    let mode = u32::from_str_radix(mode_str.trim(), 8)
        .map_err(|_| AppError::BadRequest(format!("非法权限值: {mode_str}（应为八进制，如 755）")))?;
    if mode > 0o7777 {
        return Err(AppError::BadRequest("权限值超出范围（最大 7777）".into()));
    }
    tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).await?;
    Ok(())
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut i = 0;
    while value >= 1024.0 && i < UNITS.len() - 1 {
        value /= 1024.0;
        i += 1;
    }
    format!("{value:.1} {}", UNITS[i])
}
