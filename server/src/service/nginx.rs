use std::path::{Path, PathBuf};

use sqlx::SqlitePool;

use crate::dto::{NginxStatus, Website, WebsiteCreateRequest};
use crate::error::{AppError, AppResult};
use crate::service::system::{probe, run};

const CONF_DIR: &str = "/etc/nginx/conf.d";
const CONF_PREFIX: &str = "openpanel-";

fn conf_path(name: &str) -> AppResult<PathBuf> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !ok {
        return Err(AppError::BadRequest(
            "站点名称仅支持小写字母、数字与 -（不超过 64 位）".into(),
        ));
    }
    Ok(PathBuf::from(format!("{CONF_DIR}/{CONF_PREFIX}{name}.conf")))
}

pub async fn status() -> AppResult<NginxStatus> {
    // nginx 不支持 --version 长选项
    let installed = probe("nginx", "-v").await;
    if !installed {
        return Ok(NginxStatus {
            installed: false,
            active: false,
            version: None,
        });
    }
    let active = run("systemctl", &["is-active", "nginx"])
        .await
        .map(|s| s == "active")
        .unwrap_or(false);
    // nginx -v 输出版本到 stderr
    let version = tokio::process::Command::new("nginx")
        .arg("-v")
        .output()
        .await
        .ok()
        .map(|out| {
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .to_string()
        })
        .filter(|v| !v.is_empty());
    Ok(NginxStatus {
        installed: true,
        active,
        version,
    })
}

/// 生成站点 server 块配置
fn generate_conf(site: &Website) -> String {
    match site.kind.as_str() {
        "proxy" => format!(
            "server {{\n    listen 80;\n    server_name {domain};\n\n    location / {{\n        proxy_pass {proxy};\n        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n        proxy_set_header X-Forwarded-Proto $scheme;\n    }}\n}}\n",
            domain = site.domain,
            proxy = site.proxy_pass,
        ),
        _ => format!(
            "server {{\n    listen 80;\n    server_name {domain};\n\n    root {root};\n    index index.html index.htm;\n\n    location / {{\n        try_files $uri $uri/ =404;\n    }}\n}}\n",
            domain = site.domain,
            root = site.root,
        ),
    }
}

async fn write_conf(site: &Website) -> AppResult<()> {
    let path = conf_path(&site.name)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&path, generate_conf(site)).await?;
    Ok(())
}

/// nginx -t 语法检查
async fn config_test() -> AppResult<()> {
    let out = tokio::process::Command::new("nginx")
        .arg("-t")
        .output()
        .await
        .map_err(|e| AppError::BadRequest(format!("执行 nginx 失败: {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::BadRequest(if err.is_empty() {
            "nginx 配置语法检查失败".into()
        } else {
            err
        }));
    }
    Ok(())
}

async fn reload() -> AppResult<()> {
    run("systemctl", &["reload", "nginx"]).await?;
    Ok(())
}

pub async fn list_sites(pool: &SqlitePool) -> AppResult<Vec<Website>> {
    let sites = sqlx::query_as::<_, Website>(
        "SELECT id, name, domain, kind, root, proxy_pass, created_at FROM websites ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    Ok(sites)
}

pub async fn create_site(
    pool: &SqlitePool,
    data_dir: &Path,
    req: &WebsiteCreateRequest,
) -> AppResult<Website> {
    let conf = conf_path(&req.name)?;
    if conf.exists() {
        return Err(AppError::BadRequest(format!(
            "配置文件已存在: {}",
            conf.display()
        )));
    }
    let domain_ok = !req.domain.is_empty()
        && req.domain.len() <= 253
        && req
            .domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
    if !domain_ok {
        return Err(AppError::BadRequest("域名格式不合法".into()));
    }

    let (root, proxy_pass) = match req.kind.as_str() {
        "static" => {
            let root = match req.root.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
                Some(r) => PathBuf::from(r),
                None => data_dir.join("www").join(&req.name),
            };
            tokio::fs::create_dir_all(&root).await?;
            let index = root.join("index.html");
            if !index.exists() {
                tokio::fs::write(
                    &index,
                    format!("<h1>{}</h1>\n<p>Served by OpenPanel.</p>\n", req.name).as_bytes(),
                )
                .await?;
            }
            (root.to_string_lossy().into_owned(), String::new())
        }
        "proxy" => {
            let target = req
                .proxy_pass
                .as_deref()
                .map(str::trim)
                .filter(|p| p.starts_with("http://") || p.starts_with("https://"))
                .ok_or_else(|| {
                    AppError::BadRequest("反向代理目标需以 http:// 或 https:// 开头".into())
                })?;
            (String::new(), target.to_string())
        }
        other => return Err(AppError::BadRequest(format!("不支持的类型: {other}"))),
    };

    let site = sqlx::query_as::<_, Website>(
        "INSERT INTO websites (name, domain, kind, root, proxy_pass) VALUES (?, ?, ?, ?, ?)
         RETURNING id, name, domain, kind, root, proxy_pass, created_at",
    )
    .bind(&req.name)
    .bind(&req.domain)
    .bind(&req.kind)
    .bind(&root)
    .bind(&proxy_pass)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            AppError::BadRequest("站点名称已存在".into())
        } else {
            AppError::Internal(e.into())
        }
    })?;

    // 写配置并校验，失败回滚
    let conf_err = match write_conf(&site).await {
        Ok(()) => config_test().await.err(),
        Err(e) => Some(e),
    };
    if let Some(e) = conf_err {
        let _ = sqlx::query("DELETE FROM websites WHERE id = ?")
            .bind(site.id)
            .execute(pool)
            .await;
        let _ = tokio::fs::remove_file(&conf).await;
        return Err(e);
    }
    reload().await?;
    tracing::info!("创建网站: {} ({})", site.name, site.domain);
    Ok(site)
}

pub async fn delete_site(pool: &SqlitePool, id: i64) -> AppResult<()> {
    let site = sqlx::query_as::<_, Website>(
        "SELECT id, name, domain, kind, root, proxy_pass, created_at FROM websites WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("站点不存在".into()))?;

    let conf = conf_path(&site.name)?;
    let backup = tokio::fs::read_to_string(&conf).await.ok();

    // 先删库再删配置并校验，失败则整体回滚
    sqlx::query("DELETE FROM websites WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    let _ = tokio::fs::remove_file(&conf).await;

    if let Err(e) = config_test().await {
        if let Some(content) = backup {
            let _ = tokio::fs::write(&conf, content).await;
        }
        let _ = sqlx::query(
            "INSERT INTO websites (id, name, domain, kind, root, proxy_pass, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(site.id)
        .bind(&site.name)
        .bind(&site.domain)
        .bind(&site.kind)
        .bind(&site.root)
        .bind(&site.proxy_pass)
        .bind(&site.created_at)
        .execute(pool)
        .await;
        return Err(e);
    }
    reload().await?;
    tracing::info!("删除网站: {}", site.name);
    Ok(())
}
