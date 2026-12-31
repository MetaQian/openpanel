//! 模型账号：LLM 供应商配置（OpenAI 兼容 / Ollama），供智能体引用

use sqlx::SqlitePool;

use crate::dto::{FetchModelsRequest, ModelAccount, ModelAccountUpsertRequest};
use crate::error::{AppError, AppResult};

#[derive(sqlx::FromRow)]
pub struct Row {
    pub id: i64,
    pub name: String,
    pub provider: String,
    pub base_url: String,
    pub api_key: String,
    pub models: String,
    pub created_at: String,
}

fn mask_key(key: &str) -> String {
    if key.len() <= 8 {
        "****".into()
    } else {
        format!("{}****{}", &key[..3], &key[key.len() - 4..])
    }
}

fn to_dto(r: Row) -> ModelAccount {
    ModelAccount {
        id: r.id,
        name: r.name,
        provider: r.provider,
        base_url: r.base_url,
        api_key_masked: mask_key(&r.api_key),
        models: serde_json::from_str(&r.models).unwrap_or_default(),
        created_at: r.created_at,
    }
}

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<ModelAccount>> {
    let rows = sqlx::query_as::<_, Row>(
        "SELECT id, name, provider, base_url, api_key, models, created_at FROM model_accounts ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(to_dto).collect())
}

pub async fn get(pool: &SqlitePool, id: i64) -> AppResult<Row> {
    sqlx::query_as::<_, Row>(
        "SELECT id, name, provider, base_url, api_key, models, created_at FROM model_accounts WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::BadRequest("模型账号不存在".into()))
}

pub async fn upsert(pool: &SqlitePool, req: &ModelAccountUpsertRequest) -> AppResult<()> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(AppError::BadRequest("名称不合法".into()));
    }
    if !req.base_url.starts_with("http://") && !req.base_url.starts_with("https://") {
        return Err(AppError::BadRequest("base_url 需以 http:// 或 https:// 开头".into()));
    }
    // 同名即更新，否则新增
    let old: Option<(i64, String)> =
        sqlx::query_as("SELECT id, api_key FROM model_accounts WHERE name = ?")
            .bind(name)
            .fetch_optional(pool)
            .await?;
    let models_json = serde_json::to_string(&req.models).unwrap_or_else(|_| "[]".into());
    match old {
        Some((id, cur_key)) => {
            let key = if req.api_key.trim().is_empty() {
                cur_key
            } else {
                req.api_key.trim().to_string()
            };
            sqlx::query(
                "UPDATE model_accounts SET provider = ?, base_url = ?, api_key = ?, models = ? WHERE id = ?",
            )
            .bind(&req.provider)
            .bind(req.base_url.trim())
            .bind(key)
            .bind(models_json)
            .bind(id)
            .execute(pool)
            .await?;
        }
        None => {
            if req.api_key.trim().is_empty() {
                return Err(AppError::BadRequest("API key 不能为空".into()));
            }
            sqlx::query(
                "INSERT INTO model_accounts (name, provider, base_url, api_key, models) VALUES (?, ?, ?, ?, ?)",
            )
            .bind(name)
            .bind(&req.provider)
            .bind(req.base_url.trim())
            .bind(req.api_key.trim())
            .bind(models_json)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

pub async fn remove(pool: &SqlitePool, id: i64) -> AppResult<()> {
    let used: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM agents WHERE model_account_id = ?")
            .bind(id)
            .fetch_one(pool)
            .await?;
    if used.0 > 0 {
        return Err(AppError::BadRequest(
            "该模型账号仍被智能体引用，请先解除引用".into(),
        ));
    }
    sqlx::query("DELETE FROM model_accounts WHERE id = ?").bind(id).execute(pool).await?;
    Ok(())
}

/// 从供应商接口拉取模型列表（OpenAI 兼容 /models 或 Ollama /api/tags）
pub async fn fetch_models(pool: &SqlitePool, req: &FetchModelsRequest) -> AppResult<Vec<String>> {
    let base = req.base_url.trim().trim_end_matches('/').to_string();
    if base.is_empty() || !(base.starts_with("http://") || base.starts_with("https://")) {
        return Err(AppError::BadRequest("base_url 需以 http:// 或 https:// 开头".into()));
    }
    let provider = if req.provider.trim().is_empty() {
        "openai"
    } else {
        req.provider.trim()
    };
    let mut key = req.api_key.trim().to_string();
    if key.is_empty() {
        if let Some(id) = req.account_id {
            let row = get(pool, id).await?;
            key = row.api_key;
        }
    }
    let url = if provider == "ollama" {
        format!("{base}/api/tags")
    } else {
        format!("{base}/models")
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("客户端创建失败: {e}")))?;
    let mut builder = client.get(&url);
    if !key.is_empty() {
        builder = builder.bearer_auth(&key);
    }
    let resp = builder
        .send()
        .await
        .map_err(|e| AppError::BadRequest(format!("请求模型列表失败: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(AppError::BadRequest(format!(
            "供应商返回 {status}，请检查地址与密钥"
        )));
    }
    let value: serde_json::Value = resp
        .json()
        .await
        .map_err(|_| AppError::BadRequest("供应商响应不是合法 JSON".into()))?;
    let mut models: Vec<String> = Vec::new();
    if provider == "ollama" {
        if let Some(arr) = value["models"].as_array() {
            for m in arr {
                if let Some(name) = m["name"].as_str() {
                    models.push(name.to_string());
                }
            }
        }
    } else if let Some(arr) = value["data"].as_array() {
        for m in arr {
            if let Some(id) = m["id"].as_str() {
                models.push(id.to_string());
            }
        }
    }
    models.sort();
    models.dedup();
    if models.is_empty() {
        return Err(AppError::BadRequest("供应商未返回任何模型".into()));
    }
    Ok(models)
}
