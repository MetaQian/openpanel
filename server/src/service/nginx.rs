use std::path::{Path, PathBuf};

use sqlx::SqlitePool;

use crate::dto::{
    CertCreateRequest, NginxCert, NginxStatus, Website, WebsiteCreateRequest,
    WebsiteUpdateRequest,
};
use crate::error::{AppError, AppResult};
use crate::service::system::{probe, run};
use crate::service::process;

/// 网站固定监听 80/443；若被非 nginx 进程（如 docker 端口映射）占用则拒绝，
/// 网站自身 nginx 的监听不算冲突（多站点共享同一端口）
async fn ensure_web_ports_free() -> AppResult<()> {
    for port in [80u16, 443u16] {
        if let Some(holder) = process::port_first(port) {
            if holder.process.as_deref() == Some("nginx") {
                continue;
            }
            return Err(AppError::BadRequest(format!(
                "端口 {port} 已被 {} 占用，网站无法监听",
                holder.process.unwrap_or("其他进程".into())
            )));
        }
    }
    Ok(())
}

const CONF_DIR: &str = "/etc/nginx/conf.d";
const CONF_PREFIX: &str = "openpanel-";
const CERT_DIR: &str = "nginx-certs";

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

const LIST_SITES_SQL: &str = "SELECT w.id, w.name, w.domain, w.kind, w.root, w.proxy_pass,
       w.created_at, w.remarks, w.default_site, w.force_https, w.ssl_cert_id,
       w.rewrite, w.deny_ips, w.listen_ipv6, w.runtime_id, c.name AS ssl_cert_name,
       r.name AS runtime_name
  FROM websites w
  LEFT JOIN nginx_certs c ON c.id = w.ssl_cert_id
  LEFT JOIN runtime_envs r ON r.id = w.runtime_id
 ORDER BY w.id";

const GET_SITE_SQL: &str = "SELECT w.id, w.name, w.domain, w.kind, w.root, w.proxy_pass,
       w.created_at, w.remarks, w.default_site, w.force_https, w.ssl_cert_id,
       w.rewrite, w.deny_ips, w.listen_ipv6, w.runtime_id, c.name AS ssl_cert_name,
       r.name AS runtime_name
  FROM websites w
  LEFT JOIN nginx_certs c ON c.id = w.ssl_cert_id
  LEFT JOIN runtime_envs r ON r.id = w.runtime_id
 WHERE w.id = ?";

pub async fn list_sites(pool: &SqlitePool) -> AppResult<Vec<Website>> {
    let sites = sqlx::query_as::<_, Website>(LIST_SITES_SQL).fetch_all(pool).await?;
    Ok(sites)
}

async fn get_site(pool: &SqlitePool, id: i64) -> AppResult<Website> {
    sqlx::query_as::<_, Website>(GET_SITE_SQL)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("站点不存在".into()))
}

/// 含证书路径的内部行类型
#[derive(sqlx::FromRow)]
#[allow(dead_code)]
struct NginxCertRow {
    id: i64,
    name: String,
    cert_path: String,
    key_path: String,
    created_at: String,
}

async fn cert_for(pool: &SqlitePool, site: &Website) -> AppResult<Option<NginxCertRow>> {
    match site.ssl_cert_id {
        Some(id) => {
            let cert = sqlx::query_as::<_, NginxCertRow>(
                "SELECT id, name, cert_path, key_path, created_at FROM nginx_certs WHERE id = ?",
            )
            .bind(id)
            .fetch_optional(pool)
            .await?;
            Ok(cert)
        }
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// 配置生成
// ---------------------------------------------------------------------------

fn server_names(domain: &str) -> String {
    domain
        .split(',')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn log_lines(name: &str, indent: &str) -> String {
    format!(
        "{indent}access_log /var/log/nginx/{prefix}{name}.access.log;\n{indent}error_log /var/log/nginx/{prefix}{name}.error.log;\n",
        prefix = CONF_PREFIX,
    )
}

fn deny_lines(site: &Website, indent: &str) -> String {
    let mut out = String::new();
    for line in site.deny_ips.lines() {
        let ip = line.trim();
        if ip.is_empty() || ip.starts_with('#') {
            continue;
        }
        out.push_str(&format!("{indent}deny {ip};\n"));
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

fn location_block(site: &Website) -> String {
    let mut loc = String::from("    location / {\n");
    match site.kind.as_str() {
        "proxy" => {
            loc.push_str(&format!(
                "        proxy_pass {};\n        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n        proxy_set_header X-Forwarded-Proto $scheme;\n",
                site.proxy_pass
            ));
        }
        _ => {
            loc.push_str(&format!(
                "        root {};\n        index index.html index.htm;\n",
                site.root
            ));
            if !site.rewrite.contains("try_files") {
                loc.push_str("        try_files $uri $uri/ =404;\n");
            }
        }
    }
    for line in site.rewrite.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        loc.push_str(&format!("        {line}\n"));
    }
    loc.push_str("    }\n");
    loc
}

fn generate_conf(site: &Website, cert: Option<&NginxCertRow>) -> String {
    let names = server_names(&site.domain);
    let default_listen = if site.default_site { " default_server" } else { "" };
    let v6 = if site.listen_ipv6 {
        "    listen [::]:80;\n"
    } else {
        ""
    };
    let mut out = String::new();

    // 80 端口 server
    out.push_str(&format!(
        "server {{\n    listen 80{default_listen};\n{v6}    server_name {names};\n\n"
    ));
    out.push_str(&log_lines(&site.name, "    "));
    out.push('\n');
    out.push_str(&deny_lines(site, "    "));
    let ssl_on = site.ssl_cert_id.is_some();
    if ssl_on && site.force_https {
        out.push_str("    # 强制 HTTPS 跳转\n    location / {\n        return 301 https://$host$request_uri;\n    }\n");
    } else {
        out.push_str(&location_block(site));
    }
    out.push_str("}\n");

    // 443 端口 server（绑定证书时）
    if let Some(cert) = cert {
        out.push_str(&format!(
            "\nserver {{\n    listen 443 ssl;\n{v6_443}    server_name {names};\n\n    ssl_certificate {cert};\n    ssl_certificate_key {key};\n    ssl_protocols TLSv1.2 TLSv1.3;\n\n",
            cert = cert.cert_path,
            key = cert.key_path,
            v6_443 = if site.listen_ipv6 {
                "    listen [::]:443 ssl;\n"
            } else {
                ""
            },
        ));
        out.push_str(&log_lines(&site.name, "    "));
        out.push('\n');
        out.push_str(&deny_lines(site, "    "));
        out.push_str(&location_block(site));
        out.push_str("}\n");
    }
    out
}

async fn write_site_conf(pool: &SqlitePool, site: &Website) -> AppResult<()> {
    let cert = cert_for(pool, site).await?;
    let content = generate_conf(site, cert.as_ref());
    let path = conf_path(&site.name)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&path, content).await?;
    Ok(())
}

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

/// nginx 是否正在运行
pub async fn is_active() -> bool {
    status().await.map(|s| s.active).unwrap_or(false)
}

pub(crate) async fn reload() -> AppResult<()> {
    run("systemctl", &["reload", "nginx"]).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 站点 CRUD
// ---------------------------------------------------------------------------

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
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == ',' || c == ' ');
    if !domain_ok {
        return Err(AppError::BadRequest("域名格式不合法".into()));
    }
    ensure_web_ports_free().await?;

    // 绑定运行环境：强制反向代理并生成上游地址
    let mut kind = req.kind.clone();
    let mut runtime_target: Option<String> = None;
    if let Some(rid) = req.runtime_id {
        let (port,): (i64,) = sqlx::query_as("SELECT port FROM runtime_envs WHERE id = ?")
            .bind(rid)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AppError::BadRequest("运行环境不存在".into()))?;
        kind = "proxy".to_string();
        runtime_target = Some(format!("http://127.0.0.1:{port}"));
    }

    let (root, proxy_pass) = match kind.as_str() {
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
            let target = runtime_target
                .as_deref()
                .or(req
                .proxy_pass
                .as_deref()
                .map(str::trim)
                .filter(|p| p.starts_with("http://") || p.starts_with("https://"))
                )
                .ok_or_else(|| {
                    AppError::BadRequest("反向代理目标需以 http:// 或 https:// 开头".into())
                })?;
            (String::new(), target.to_string())
        }
        other => return Err(AppError::BadRequest(format!("不支持的类型: {other}"))),
    };

    let id = sqlx::query(
        "INSERT INTO websites (name, domain, kind, root, proxy_pass, listen_ipv6, ssl_cert_id, runtime_id)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&req.name)
    .bind(&req.domain)
    .bind(&kind)
    .bind(&root)
    .bind(&proxy_pass)
    .bind(req.listen_ipv6)
    .bind(req.ssl_cert_id)
    .bind(req.runtime_id)
    .execute(pool)
    .await
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            AppError::BadRequest("站点名称已存在".into())
        } else {
            AppError::Internal(e.into())
        }
    })?
    .last_insert_rowid();

    let site = get_site(pool, id).await?;
    // 创建时绑定的证书必须存在
    if let Some(cert_id) = site.ssl_cert_id {
        let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM nginx_certs WHERE id = ?")
            .bind(cert_id)
            .fetch_one(pool)
            .await?;
        if exists.0 == 0 {
            let _ = sqlx::query("DELETE FROM websites WHERE id = ?")
                .bind(id)
                .execute(pool)
                .await;
            let _ = tokio::fs::remove_file(&conf).await;
            return Err(AppError::BadRequest("证书不存在".into()));
        }
    }
    let conf_err = match write_site_conf(pool, &site).await {
        Ok(()) => config_test().await.err(),
        Err(e) => Some(e),
    };
    if let Some(e) = conf_err {
        let _ = sqlx::query("DELETE FROM websites WHERE id = ?")
            .bind(id)
            .execute(pool)
            .await;
        let _ = tokio::fs::remove_file(&conf).await;
        return Err(e);
    }
    reload().await?;
    tracing::info!("创建网站: {} ({})", site.name, site.domain);
    Ok(site)
}

pub async fn update_site(
    pool: &SqlitePool,
    id: i64,
    req: &WebsiteUpdateRequest,
) -> AppResult<Website> {
    let before = get_site(pool, id).await?;
    let before_conf = tokio::fs::read_to_string(conf_path(&before.name)?)
        .await
        .ok();

    if let Some(domain) = &req.domain {
        let ok = !domain.is_empty()
            && domain.len() <= 253
            && domain
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == ',' || c == ' ');
        if !ok {
            return Err(AppError::BadRequest("域名格式不合法".into()));
        }
    }
    if let Some(ssl) = &req.ssl_cert_id {
        if let Some(cert_id) = ssl {
            let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM nginx_certs WHERE id = ?")
                .bind(cert_id)
                .fetch_one(pool)
                .await?;
            if exists.0 == 0 {
                return Err(AppError::BadRequest("证书不存在".into()));
            }
        }
    }
    ensure_web_ports_free().await?;

    let mut site = before.clone();
    if let Some(domain) = &req.domain {
        site.domain = domain.trim().to_string();
    }
    if let Some(root) = &req.root {
        site.root = root.trim().to_string();
    }
    if let Some(proxy) = &req.proxy_pass {
        let p = proxy.trim();
        if !p.starts_with("http://") && !p.starts_with("https://") {
            return Err(AppError::BadRequest(
                "反向代理目标需以 http:// 或 https:// 开头".into(),
            ));
        }
        site.proxy_pass = p.to_string();
    }
    if let Some(remarks) = &req.remarks {
        site.remarks = remarks.clone();
    }
    if let Some(force) = req.force_https {
        site.force_https = force;
    }
    if let Some(ssl) = &req.ssl_cert_id {
        site.ssl_cert_id = *ssl;
        site.ssl_cert_name = match ssl {
            Some(cid) => sqlx::query_as::<_, (String,)>("SELECT name FROM nginx_certs WHERE id = ?")
                .bind(cid)
                .fetch_optional(pool)
                .await?
                .map(|(n,)| n),
            None => None,
        };
    }
    if let Some(rewrite) = &req.rewrite {
        site.rewrite = rewrite.clone();
    }
    if let Some(deny) = &req.deny_ips {
        site.deny_ips = deny.clone();
    }
    if let Some(v6) = req.listen_ipv6 {
        site.listen_ipv6 = v6;
    }
    // 运行环境绑定：数字=绑定 / null=解除 / 缺省=不修改
    if let Some(val) = &req.runtime_id {
        match val {
            serde_json::Value::Null => {
                site.runtime_id = None;
            }
            serde_json::Value::Number(n) => {
                let runtime_id = n
                    .as_i64()
                    .ok_or_else(|| AppError::BadRequest("运行环境 ID 不合法".into()))?;
                let (port,): (i64,) = sqlx::query_as("SELECT port FROM runtime_envs WHERE id = ?")
                    .bind(runtime_id)
                    .fetch_optional(pool)
                    .await?
                    .ok_or_else(|| AppError::BadRequest("运行环境不存在".into()))?;
                site.runtime_id = Some(runtime_id);
                site.kind = "proxy".to_string();
                site.proxy_pass = format!("http://127.0.0.1:{port}");
            }
            _ => return Err(AppError::BadRequest("运行环境参数不合法".into())),
        }
    }

    sqlx::query(
        "UPDATE websites SET domain = ?, root = ?, proxy_pass = ?, remarks = ?,
         force_https = ?, ssl_cert_id = ?, rewrite = ?, deny_ips = ?, listen_ipv6 = ?, runtime_id = ?
         WHERE id = ?",
    )
    .bind(&site.domain)
    .bind(&site.root)
    .bind(&site.proxy_pass)
    .bind(&site.remarks)
    .bind(site.force_https)
    .bind(site.ssl_cert_id)
    .bind(&site.rewrite)
    .bind(&site.deny_ips)
    .bind(site.listen_ipv6)
    .bind(site.runtime_id)
    .bind(id)
    .execute(pool)
    .await?;

    let conf_err = match write_site_conf(pool, &site).await {
        Ok(()) => config_test().await.err(),
        Err(e) => Some(e),
    };
    if let Some(e) = conf_err {
        // 回滚：恢复数据库与配置
        sqlx::query(
            "UPDATE websites SET domain = ?, root = ?, proxy_pass = ?, remarks = ?,
             force_https = ?, ssl_cert_id = ?, rewrite = ?, deny_ips = ?, listen_ipv6 = ?, runtime_id = ?
             WHERE id = ?",
        )
        .bind(&before.domain)
        .bind(&before.root)
        .bind(&before.proxy_pass)
        .bind(&before.remarks)
        .bind(before.force_https)
        .bind(before.ssl_cert_id)
        .bind(&before.rewrite)
        .bind(&before.deny_ips)
        .bind(before.listen_ipv6)
        .bind(before.runtime_id)
        .bind(id)
        .execute(pool)
        .await?;
        if let Some(content) = before_conf {
            let _ = tokio::fs::write(conf_path(&before.name)?, content).await;
        }
        return Err(e);
    }
    reload().await?;
    tracing::info!("更新网站设置: {}", site.name);
    Ok(get_site(pool, id).await?)
}

pub async fn delete_site(pool: &SqlitePool, id: i64) -> AppResult<()> {
    let site = get_site(pool, id).await?;
    let conf = conf_path(&site.name)?;
    let backup = tokio::fs::read_to_string(&conf).await.ok();

    sqlx::query("DELETE FROM websites WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    let _ = tokio::fs::remove_file(&conf).await;

    if let Err(e) = config_test().await {
        if let Some(content) = backup {
            let _ = tokio::fs::write(&conf, content).await;
        }
        sqlx::query(
            "INSERT INTO websites (id, name, domain, kind, root, proxy_pass, created_at, remarks, default_site, force_https, ssl_cert_id, rewrite, deny_ips, listen_ipv6)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(site.id)
        .bind(&site.name)
        .bind(&site.domain)
        .bind(&site.kind)
        .bind(&site.root)
        .bind(&site.proxy_pass)
        .bind(&site.created_at)
        .bind(&site.remarks)
        .bind(site.default_site)
        .bind(site.force_https)
        .bind(site.ssl_cert_id)
        .bind(&site.rewrite)
        .bind(&site.deny_ips)
        .bind(site.listen_ipv6)
        .execute(pool)
        .await?;
        return Err(e);
    }
    reload().await?;
    tracing::info!("删除网站: {}", site.name);
    Ok(())
}

/// 设置默认站点（唯一），并重写全部配置
/// 设置默认站点（唯一），并重写全部配置；失败整体回滚
pub async fn set_default(pool: &SqlitePool, id: i64) -> AppResult<()> {
    let site = get_site(pool, id).await?;
    let snapshot: Vec<(i64, bool)> =
        sqlx::query_as("SELECT id, default_site FROM websites")
            .fetch_all(pool)
            .await?;

    sqlx::query("UPDATE websites SET default_site = 0")
        .execute(pool)
        .await?;
    sqlx::query("UPDATE websites SET default_site = 1 WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    // 发行版默认站点（Ubuntu sites-enabled/default）会占用 default_server，需停用
    disable_distro_default();

    if let Err(e) = regenerate_all(pool).await {
        // 回滚：恢复标记与磁盘配置
        for (sid, flag) in snapshot {
            let _ = sqlx::query("UPDATE websites SET default_site = ? WHERE id = ?")
                .bind(flag)
                .bind(sid)
                .execute(pool)
                .await;
        }
        let _ = write_all_confs(pool).await;
        return Err(e);
    }
    tracing::info!("设置默认站点: {}", site.name);
    Ok(())
}

fn disable_distro_default() {
    let src = Path::new("/etc/nginx/sites-enabled/default");
    if src.exists() {
        // 必须移出 sites-enabled/（nginx.conf 以通配符包含该目录）
        let dst = Path::new("/etc/nginx/openpanel-disabled-default.conf");
        match std::fs::rename(src, dst) {
            Ok(()) => tracing::info!("已停用发行版默认站点（移出 sites-enabled）"),
            Err(e) => tracing::warn!(error = %e, "停用发行版默认站点失败"),
        }
    }
}

async fn write_all_confs(pool: &SqlitePool) -> AppResult<()> {
    let sites = list_sites(pool).await?;
    for site in &sites {
        write_site_conf(pool, site).await?;
    }
    Ok(())
}

pub async fn regenerate_all(pool: &SqlitePool) -> AppResult<()> {
    write_all_confs(pool).await?;
    config_test().await?;
    reload().await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 日志 / 配置文件
// ---------------------------------------------------------------------------

/// 读取文件尾部 n 行
pub async fn tail_file(path: &Path, n: u32) -> AppResult<String> {
    use std::io::SeekFrom;
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|_| AppError::BadRequest(format!("日志不存在: {}", path.display())))?;
    let size = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        return Ok(String::new());
    }
    // 从尾部向前读最多 256KB
    let mut buf = vec![0u8; size.min(256 * 1024) as usize];
    file.seek(SeekFrom::End(-(buf.len() as i64))).await?;
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    file.read_exact(&mut buf).await?;
    let text = String::from_utf8_lossy(&buf);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(n as usize);
    Ok(lines[start..].join("\n"))
}

pub async fn site_logs(pool: &SqlitePool, id: i64, tail: u32) -> AppResult<String> {
    let site = get_site(pool, id).await?;
    let path = PathBuf::from(format!(
        "/var/log/nginx/{CONF_PREFIX}{}.access.log",
        site.name
    ));
    tail_file(&path, tail).await
}

pub async fn get_conf(name: &str) -> AppResult<String> {
    let path = conf_path(name)?;
    Ok(tokio::fs::read_to_string(&path).await.unwrap_or_default())
}

pub async fn put_conf(name: &str, content: &str) -> AppResult<()> {
    let path = conf_path(name)?;
    let backup = tokio::fs::read_to_string(&path).await.ok();
    tokio::fs::write(&path, content).await?;
    if let Err(e) = config_test().await {
        if let Some(old) = backup {
            let _ = tokio::fs::write(&path, old).await;
        }
        return Err(e);
    }
    reload().await?;
    tracing::info!("手动编辑配置文件: {}", path.display());
    Ok(())
}

// ---------------------------------------------------------------------------
// 证书
// ---------------------------------------------------------------------------

#[derive(sqlx::FromRow)]
struct CertRow {
    id: i64,
    name: String,
    created_at: String,
    source: String,
    domains: String,
    issuer: String,
    not_before: String,
    not_after: String,
    challenge: String,
    last_renewed_at: String,
}

fn cert_row_to_dto(r: CertRow) -> NginxCert {
    NginxCert {
        id: r.id,
        name: r.name,
        created_at: r.created_at,
        source: r.source,
        domains: serde_json::from_str(&r.domains).unwrap_or_default(),
        issuer: r.issuer,
        not_before: r.not_before,
        not_after: r.not_after,
        challenge: r.challenge,
        last_renewed_at: r.last_renewed_at,
    }
}

pub async fn list_certs(pool: &SqlitePool) -> AppResult<Vec<NginxCert>> {
    let rows = sqlx::query_as::<_, CertRow>(
        "SELECT id, name, created_at, source, domains, issuer, not_before, not_after, challenge, last_renewed_at FROM nginx_certs ORDER BY id",
    )
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(cert_row_to_dto).collect())
}

/// 按 id 读取证书（ACME 续期/绑定用）
pub async fn find_cert(pool: &SqlitePool, id: i64) -> AppResult<Option<NginxCert>> {
    let row = sqlx::query_as::<_, CertRow>(
        "SELECT id, name, created_at, source, domains, issuer, not_before, not_after, challenge, last_renewed_at FROM nginx_certs WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(cert_row_to_dto))
}

pub async fn create_cert(
    pool: &SqlitePool,
    data_dir: &Path,
    req: &CertCreateRequest,
) -> AppResult<NginxCert> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(AppError::BadRequest("证书名称不合法".into()));
    }
    if !req.cert.contains("BEGIN CERTIFICATE") {
        return Err(AppError::BadRequest("证书内容不是 PEM 格式".into()));
    }
    if !req.key.contains("PRIVATE KEY") {
        return Err(AppError::BadRequest("私钥内容不是 PEM 格式".into()));
    }
    let dir = data_dir.join(CERT_DIR);
    tokio::fs::create_dir_all(&dir).await?;
    let cert_path = dir.join(format!("{name}.pem"));
    let key_path = dir.join(format!("{name}.key"));
    tokio::fs::write(&cert_path, req.cert.as_bytes()).await?;
    tokio::fs::write(&key_path, req.key.as_bytes()).await?;
    use std::os::unix::fs::PermissionsExt;
    let _ = tokio::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600)).await;

    let row = sqlx::query_as::<_, CertRow>(
        "INSERT INTO nginx_certs (name, cert_path, key_path) VALUES (?, ?, ?)
         RETURNING id, name, created_at, source, domains, issuer, not_before, not_after, challenge, last_renewed_at",
    )
    .bind(name)
    .bind(cert_path.to_string_lossy().to_string())
    .bind(key_path.to_string_lossy().to_string())
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            AppError::BadRequest("证书名称已存在".into())
        } else {
            AppError::Internal(e.into())
        }
    })?;
    let cert = cert_row_to_dto(row);
    tracing::info!("上传证书: {name}");
    Ok(cert)
}

pub async fn delete_cert(pool: &SqlitePool, id: i64) -> AppResult<()> {
    let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM websites WHERE ssl_cert_id = ?")
        .bind(id)
        .fetch_one(pool)
        .await?;
    if used.0 > 0 {
        return Err(AppError::BadRequest("该证书仍被站点使用，请先解绑".into()));
    }
    let cert = sqlx::query_as::<_, NginxCertRow>(
        "SELECT id, name, cert_path, key_path, created_at FROM nginx_certs WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("证书不存在".into()))?;
    sqlx::query("DELETE FROM nginx_certs WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    let _ = tokio::fs::remove_file(&cert.cert_path).await;
    let _ = tokio::fs::remove_file(&cert.key_path).await;
    tracing::info!("删除证书: {}", cert.name);
    Ok(())
}
