//! SSL 证书 ACME 自动化接口：申请签发 / 手动续期（异步任务）

use std::path::Path;
use std::sync::Arc;

use axum::extract::{Path as AxumPath, State};
use axum::Json;
use sqlx::SqlitePool;

use crate::dto::AcmeApplyRequest;
use crate::error::{AppError, AppResult};
use crate::middleware::auth::AuthUser;
use crate::service::tasks::TaskStore;
use crate::service::{acme, nginx};
use crate::state::AppState;

/// 域名合法性（支持 *. 泛域名前缀）
fn valid_domain(d: &str) -> bool {
    let bare = d.strip_prefix("*.").unwrap_or(d);
    if bare.is_empty() || bare.len() > 253 {
        return false;
    }
    bare.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    })
}

/// 证书名称清洗：仅保留字母数字、- 和 .，小写
fn sanitize_name(s: &str) -> String {
    let cleaned: String = s
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches(|c| c == '-' || c == '.');
    if cleaned.is_empty() {
        return "cert".into();
    }
    cleaned.chars().take(64).collect()
}

/// POST /api/v1/nginx/certs/acme/apply —— 申请签发证书（异步任务）
pub async fn acme_apply(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(req): Json<AcmeApplyRequest>,
) -> AppResult<Json<String>> {
    let mut domains: Vec<String> = req
        .domains
        .iter()
        .map(|d| d.trim().to_lowercase())
        .filter(|d| !d.is_empty())
        .collect();
    domains.sort();
    domains.dedup();
    if domains.is_empty() || domains.len() > 10 {
        return Err(AppError::BadRequest("域名数量需在 1-10 个之间".into()));
    }
    for d in &domains {
        if !valid_domain(d) {
            return Err(AppError::BadRequest(format!("域名不合法: {d}")));
        }
    }
    let challenge = match req.challenge.as_str() {
        "http" => acme::Challenge::Http,
        "dns" => acme::Challenge::Dns,
        _ => return Err(AppError::BadRequest("验证方式仅支持 http 或 dns".into())),
    };
    if domains.iter().any(|d| d.starts_with("*.")) && challenge == acme::Challenge::Http {
        return Err(AppError::BadRequest("泛域名证书仅支持 DNS 验证".into()));
    }
    let name = sanitize_name(req.name.as_deref().unwrap_or(domains[0].trim_start_matches("*.")));
    let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM nginx_certs WHERE name = ?")
        .bind(&name)
        .fetch_one(&state.db)
        .await?;
    if exists.0 > 0 {
        return Err(AppError::BadRequest(format!("证书名称已存在: {name}")));
    }

    let task_id = state.tasks.create("ssl-apply");
    let db = state.db.clone();
    let data_dir = state.config.data_dir.clone();
    let tasks = state.tasks.clone();
    let staging = state.config.acme_staging;
    let email = req.email.clone();
    let tid = task_id.clone();
    tokio::spawn(async move {
        let outcome = acme::issue(
            &db,
            &data_dir,
            &domains,
            email.as_deref(),
            challenge,
            staging,
            |line| tasks.push(&tid, line),
        )
        .await;
        if let Err(e) = finish_issue(
            &db,
            &data_dir,
            &tasks,
            &tid,
            &name,
            &domains,
            challenge,
            None,
            outcome,
        )
        .await
        {
            tasks.push(&tid, format!("保存证书失败: {}", e.detail()));
            tasks.set_status(&tid, "failed");
        }
    });
    Ok(Json(task_id))
}

/// POST /api/v1/nginx/certs/{id}/renew —— 续期 ACME 证书（异步任务）
pub async fn acme_renew(
    State(state): State<AppState>,
    _user: AuthUser,
    AxumPath(id): AxumPath<i64>,
) -> AppResult<Json<String>> {
    let cert = nginx::find_cert(&state.db, id)
        .await?
        .ok_or_else(|| AppError::BadRequest("证书不存在".into()))?;
    if cert.source != "acme" {
        return Err(AppError::BadRequest("仅 ACME 签发的证书支持续期".into()));
    }
    if cert.domains.is_empty() {
        return Err(AppError::BadRequest("证书缺少域名信息，无法续期".into()));
    }
    let challenge = match cert.challenge.as_str() {
        "dns" => acme::Challenge::Dns,
        _ => acme::Challenge::Http,
    };
    let (cert_path, key_path): (String, String) =
        sqlx::query_as("SELECT cert_path, key_path FROM nginx_certs WHERE id = ?")
            .bind(id)
            .fetch_one(&state.db)
            .await?;

    let task_id = state.tasks.create("ssl-renew");
    let db = state.db.clone();
    let data_dir = state.config.data_dir.clone();
    let tasks = state.tasks.clone();
    let staging = state.config.acme_staging;
    let domains = cert.domains.clone();
    let name = cert.name.clone();
    let tid = task_id.clone();
    tokio::spawn(async move {
        let outcome = acme::issue(
            &db,
            &data_dir,
            &domains,
            None,
            challenge,
            staging,
            |line| tasks.push(&tid, line),
        )
        .await;
        if let Err(e) = finish_issue(
            &db,
            &data_dir,
            &tasks,
            &tid,
            &name,
            &domains,
            challenge,
            Some((id, cert_path, key_path)),
            outcome,
        )
        .await
        {
            tasks.push(&tid, format!("保存证书失败: {}", e.detail()));
            tasks.set_status(&tid, "failed");
        }
    });
    Ok(Json(task_id))
}

/// 签发成功后：写文件 → 入库/更新 → reload nginx → 任务收尾
async fn finish_issue(
    db: &SqlitePool,
    data_dir: &Path,
    tasks: &Arc<TaskStore>,
    task_id: &str,
    name: &str,
    domains: &[String],
    challenge: acme::Challenge,
    existing: Option<(i64, String, String)>,
    outcome: AppResult<acme::IssuedCert>,
) -> AppResult<()> {
    let issued = match outcome {
        Ok(i) => i,
        Err(e) => {
            tasks.push(task_id, format!("签发失败: {}", e.detail()));
            tasks.set_status(task_id, "failed");
            return Ok(());
        }
    };
    let cert_dir = data_dir.join("nginx-certs");
    tokio::fs::create_dir_all(&cert_dir).await?;
    let (cert_path, key_path) = match &existing {
        Some((_, c, k)) => (c.clone(), k.clone()),
        None => (
            cert_dir.join(format!("{name}.pem")).to_string_lossy().to_string(),
            cert_dir.join(format!("{name}.key")).to_string_lossy().to_string(),
        ),
    };
    acme::write_cert_files(data_dir, &cert_path, &key_path, &issued).await?;
    match existing {
        Some((id, _, _)) => {
            sqlx::query(
                "UPDATE nginx_certs SET issuer = ?, not_before = ?, not_after = ?, last_renewed_at = datetime('now') WHERE id = ?",
            )
            .bind(&issued.issuer)
            .bind(&issued.not_before)
            .bind(&issued.not_after)
            .bind(id)
            .execute(db)
            .await?;
        }
        None => {
            let domains_json = serde_json::to_string(domains).unwrap_or_else(|_| "[]".into());
            sqlx::query(
                "INSERT INTO nginx_certs (name, cert_path, key_path, source, domains, issuer, not_before, not_after, challenge)
                 VALUES (?, ?, ?, 'acme', ?, ?, ?, ?, ?)",
            )
            .bind(name)
            .bind(&cert_path)
            .bind(&key_path)
            .bind(&domains_json)
            .bind(&issued.issuer)
            .bind(&issued.not_before)
            .bind(&issued.not_after)
            .bind(challenge.as_str())
            .execute(db)
            .await?;
        }
    }
    if nginx::is_active().await {
        let _ = nginx::reload().await;
    }
    tasks.push(
        task_id,
        format!("证书 {name} 已就绪，到期时间: {}", issued.not_after),
    );
    tasks.set_status(task_id, "success");
    Ok(())
}
