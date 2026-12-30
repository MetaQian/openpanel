//! ACME（RFC 8555）客户端：Let's Encrypt 证书签发与续期
//!
//! - 账户密钥：P-256，持久化在 {data_dir}/nginx-certs/acme-account.key
//! - 证书密钥：rcgen 生成（CSR + PEM 私钥）
//! - 验证方式：HTTP-01（80 端口空闲时起内置应答服务，否则写网站根目录）
//!   与 DNS-01（手动添加 TXT 记录，面板轮询等待生效）

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use p256::ecdsa::signature::hazmat::PrehashSigner;
use p256::ecdsa::SigningKey;
use rand::Rng;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tokio::sync::Mutex;

use crate::error::{AppError, AppResult};
use crate::service::process;

const LE_DIR: &str = "https://acme-v02.api.letsencrypt.org/directory";
const LE_STAGING_DIR: &str = "https://acme-staging-v02.api.letsencrypt.org/directory";
const CERT_DIR: &str = "nginx-certs";
/// 单个授权/订单状态轮询间隔
const POLL_INTERVAL: Duration = Duration::from_secs(2);
/// 订单/授权最终等待超时
const POLL_TIMEOUT: Duration = Duration::from_secs(120);
/// 距到期多少天内自动续期
const RENEW_AHEAD_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Challenge {
    Http,
    Dns,
}

impl Challenge {
    pub fn as_str(&self) -> &'static str {
        match self {
            Challenge::Http => "http",
            Challenge::Dns => "dns",
        }
    }
}

/// 签发结果：证书链 PEM + 私钥 PEM + 有效期
pub struct IssuedCert {
    pub cert_pem: String,
    pub key_pem: String,
    pub not_before: String,
    pub not_after: String,
    pub issuer: String,
}

fn b64url(data: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data)
}

/// 通过 DoH（JSON API）查询记录；多解析商兜底（国内端点优先）
async fn query_doh(name: &str, rtype: &str) -> Option<Vec<String>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .ok()?;
    for url in [
        // 国内优先（国内网络通常无法访问 Cloudflare/Google DoH）
        "https://doh.pub/dns-query",
        "https://dns.alidns.com/resolve",
        "https://cloudflare-dns.com/dns-query",
        "https://dns.google/resolve",
    ] {
        let Ok(resp) = client
            .get(format!("{url}?name={name}&type={rtype}"))
            .header("accept", "application/dns-json")
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        if let Ok(v) = resp.json::<Value>().await {
            let mut out = Vec::new();
            if let Some(ans) = v["Answer"].as_array() {
                for a in ans {
                    if let Some(d) = a["data"].as_str() {
                        out.push(d.trim_matches('"').to_string());
                    }
                }
            }
            return Some(out);
        }
    }
    None
}

async fn query_txt_doh(name: &str) -> Option<Vec<String>> {
    query_doh(name, "TXT").await
}

/// 内网/保留地址判定（HTTP-01 预检用）
fn is_private_ip(ip: &str) -> bool {
    if let Ok(v4) = ip.parse::<std::net::Ipv4Addr>() {
        return v4.is_private()
            || v4.is_loopback()
            || v4.is_link_local()
            || v4.is_unspecified();
    }
    if let Ok(v6) = ip.parse::<std::net::Ipv6Addr>() {
        return v6.is_loopback() || v6.is_unspecified() || v6.is_unique_local() || v6.is_unicast_link_local();
    }
    false
}

/// HTTP-01 预检：域名必须能被公网解析且解析结果不是内网地址，
/// 否则 Let's Encrypt 根本抓不到验证内容，提前失败并给出指引
async fn check_http_reachable(
    domains: &[String],
    progress: &mut (dyn FnMut(String) + Send),
) -> AppResult<()> {
    progress("检查域名公网解析（HTTP-01 预检）...".into());
    for d in domains {
        let bare = d.trim_start_matches("*.");
        let records = query_doh(bare, "A").await.unwrap_or_default();
        if records.is_empty() {
            return Err(AppError::BadRequest(format!(
                "域名 {d} 没有公网 A 记录，HTTP-01 验证要求域名可被公网解析；内网环境请改用 DNS-01 验证"
            )));
        }
        let privates: Vec<&String> = records.iter().filter(|r| is_private_ip(r)).collect();
        if !privates.is_empty() && privates.len() == records.len() {
            return Err(AppError::BadRequest(format!(
                "域名 {d} 解析到内网地址（{}），Let's Encrypt 无法从公网访问；请添加公网 A 记录并做 80 端口映射，或改用 DNS-01 验证",
                records.join(", ")
            )));
        }
    }
    Ok(())
}

/// 校验 DNS-01 的 TXT 记录是否已生效（返回未生效的域名列表）
pub async fn check_dns_ready(challenges: &[DnsChallengeDto]) -> Vec<String> {
    let mut missing = Vec::new();
    for c in challenges {
        let ok = query_txt_doh(&c.txt_name)
            .await
            .unwrap_or_default()
            .iter()
            .any(|v| v == &c.txt_value);
        if !ok {
            missing.push(c.domain.clone());
        }
    }
    missing
}

/// 读取会话的 DNS 挑战信息（verify 端预校验用）
pub async fn dns_challenges(id: &str) -> Option<Vec<DnsChallengeDto>> {
    pending_store()
        .lock()
        .await
        .get(id)
        .map(|p| p.challenges.iter().map(|c| c.dto.clone()).collect())
}

// ---------------------------------------------------------------------------
// DNS-01 两段式流程：prepare（出解析记录）→ 用户添加 → verify（校验后继续签发）
// ---------------------------------------------------------------------------

/// 单个域名的 DNS 验证信息
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsChallengeDto {
    pub domain: String,
    pub txt_name: String,
    pub txt_value: String,
}

/// prepare 的返回：待校验会话 id + 需添加的解析记录
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsPrepareResult {
    pub id: String,
    pub name: String,
    pub challenges: Vec<DnsChallengeDto>,
}

struct PendingChallenge {
    dto: DnsChallengeDto,
    challenge_url: String,
    authz_url: String,
}

struct PendingDns {
    client: AcmeClient,
    key_pem: String,
    csr_der_b64: String,
    order_url: String,
    domains: Vec<String>,
    challenges: Vec<PendingChallenge>,
    target: Option<(i64, String, String)>,
    name: String,
    staging: bool,
    created: std::time::Instant,
}

/// verify 完成后的产出：签发结果 + 入库所需信息
pub struct DnsCompleted {
    pub issued: IssuedCert,
    pub name: String,
    pub domains: Vec<String>,
    pub target: Option<(i64, String, String)>,
}

static PENDING_DNS: std::sync::OnceLock<Mutex<HashMap<String, std::sync::Arc<PendingDns>>>> =
    std::sync::OnceLock::new();

fn pending_store() -> &'static Mutex<HashMap<String, std::sync::Arc<PendingDns>>> {
    PENDING_DNS.get_or_init(Default::default)
}

/// 获取订单对象：LE 生产环境偶发"创建后立即可查却 404"（多区域 eventual consistency），
/// 对 404 做有限重试；其余错误直接抛出
async fn fetch_order(client: &AcmeClient, url: &str) -> AppResult<Value> {
    let mut last = None;
    for attempt in 1..=3 {
        let resp = client.jws_request(url, None, None).await?;
        if resp.ok() {
            return Ok(resp.body);
        }
        if resp.status == 404 {
            tracing::warn!("订单 GET 404（第 {attempt} 次），重试: {url}");
            last = Some(resp);
            tokio::time::sleep(Duration::from_millis(800)).await;
            continue;
        }
        return Err(acme_error(&resp));
    }
    Err(last
        .map(|r| acme_error(&r))
        .unwrap_or_else(|| AppError::Internal(anyhow::anyhow!("获取订单失败"))))
}

/// 生成证书私钥与 CSR（签发流程共用）
fn generate_csr(domains: &[String]) -> AppResult<(String, String)> {
    let mut params = rcgen::CertificateParams::new(domains.to_vec())
        .map_err(|e| AppError::BadRequest(format!("域名不合法: {e}")))?;
    // 空主题（标准做法）：rcgen 默认 CN "rcgen self signed cert" 会被 LE 拒绝
    params.distinguished_name = rcgen::DistinguishedName::new();
    params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![
        rcgen::ExtendedKeyUsagePurpose::ServerAuth,
        rcgen::ExtendedKeyUsagePurpose::ClientAuth,
    ];
    let key_pair = rcgen::KeyPair::generate()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("生成私钥失败: {e}")))?;
    let csr = params
        .serialize_request(&key_pair)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("生成 CSR 失败: {e}")))?;
    Ok((key_pair.serialize_pem(), b64url(csr.der().as_ref())))
}

/// DNS-01 第一段：建账户、生成 CSR、创建订单并算出各域名的 TXT 记录（不通知 LE 验证）
pub async fn prepare_dns(
    data_dir: &Path,
    domains: &[String],
    email: Option<&str>,
    staging: bool,
    name: &str,
    target: Option<(i64, String, String)>,
    mut progress: impl FnMut(String) + Send,
) -> AppResult<DnsPrepareResult> {
    // 清理超时会话（30 分钟）
    {
        let mut store = pending_store().lock().await;
        store.retain(|_, v| v.created.elapsed() < Duration::from_secs(1800));
    }
    progress("注册/确认 ACME 账户...".into());
    let client = AcmeClient::new(data_dir, staging, email, &mut progress).await?;
    let (key_pem, csr_der_b64) = generate_csr(domains)?;
    progress("创建 ACME 订单...".into());
    let identifiers: Vec<Value> = domains
        .iter()
        .map(|d| json!({ "type": "dns", "value": d }))
        .collect();
    let order = client
        .jws_request(
            client.directory["newOrder"].as_str().unwrap_or_default(),
            Some(json!({ "identifiers": identifiers })),
            None,
        )
        .await?;
    if !order.ok() {
        tracing::warn!("ACME 订单创建失败: {} {}", order.status, order.body);
        return Err(acme_error(&order));
    }
    let order_url = order
        .location
        .clone()
        .or_else(|| order.body["orderUrl"].as_str().map(|s| s.to_string()))
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("订单响应缺少 orderUrl")))?;
    let order_body = fetch_order(&client, &order_url).await?;
    // 逐授权项取出 dns-01 挑战并计算 TXT 值
    let mut challenges = Vec::new();
    let authz_urls: Vec<String> = order_body["authorizations"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    for url in &authz_urls {
        let authz = client.jws_request(url, None, None).await?;
        if !authz.ok() {
            return Err(acme_error(&authz));
        }
        let identifier = authz.body["identifier"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let challenge_obj = authz.body["challenges"]
            .as_array()
            .and_then(|arr| arr.iter().find(|c| c["type"].as_str() == Some("dns-01")))
            .cloned()
            .ok_or_else(|| {
                AppError::Internal(anyhow::anyhow!("域名 {identifier} 不支持 DNS 验证"))
            })?;
        let token = challenge_obj["token"].as_str().unwrap_or_default().to_string();
        let challenge_url = challenge_obj["url"].as_str().unwrap_or_default().to_string();
        let key_auth = format!("{token}.{}", client.thumbprint()?);
        let txt_value = b64url(&Sha256::digest(key_auth.as_bytes()));
        challenges.push(PendingChallenge {
            dto: DnsChallengeDto {
                domain: identifier.clone(),
                txt_name: format!("_acme-challenge.{identifier}"),
                txt_value,
            },
            challenge_url,
            authz_url: url.clone(),
        });
    }
    let id = format!(
        "dns-{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0),
        b64url(&{
            let mut b = [0u8; 6];
            rand::rng().fill_bytes(&mut b);
            b
        })
    );
    pending_store().lock().await.insert(
        id.clone(),
        std::sync::Arc::new(PendingDns {
            client,
            key_pem,
            csr_der_b64,
            order_url,
            domains: domains.to_vec(),
            challenges,
            target,
            name: name.to_string(),
            staging,
            created: std::time::Instant::now(),
        }),
    );
    let dtos: Vec<DnsChallengeDto> = pending_store()
        .lock()
        .await
        .get(&id)
        .map(|p| p.challenges.iter().map(|c| c.dto.clone()).collect())
        .unwrap_or_default();
    Ok(DnsPrepareResult {
        id,
        name: name.to_string(),
        challenges: dtos,
    })
}

/// DNS-01 第二段：用户确认已添加记录后调用——通知 LE 验证、等待生效、finalize、下载证书
pub async fn complete_dns(
    id: &str,
    mut progress: impl FnMut(String) + Send,
) -> AppResult<DnsCompleted> {
    let pending = pending_store()
        .lock()
        .await
        .get(id)
        .cloned()
        .ok_or_else(|| AppError::BadRequest("验证会话不存在或已过期，请重新发起申请".into()))?;
    let PendingDns {
        client,
        key_pem,
        csr_der_b64,
        order_url,
        domains,
        challenges,
        target,
        name,
        staging,
        ..
    } = &*pending;
    // 通知 LE 开始验证
    for c in challenges {
        let resp = client
            .jws_request(&c.challenge_url, Some(json!({})), None)
            .await?;
        if !resp.ok() {
            return Err(acme_error(&resp));
        }
        progress(format!("域名 {}: 已通知 Let's Encrypt 开始验证", c.dto.domain));
    }
    // 轮询各授权项直到 valid
    for c in challenges {
        let deadline = tokio::time::Instant::now() + POLL_TIMEOUT;
        let mut state = Value::Null;
        loop {
            let got = client.jws_request(&c.authz_url, None, None).await?;
            if got.ok() {
                state = got.body;
            }
            let st = state["status"].as_str().unwrap_or_default();
            if st == "valid" {
                progress(format!("域名 {}: 验证通过", c.dto.domain));
                break;
            }
            if st == "invalid" {
                return Err(AppError::Internal(anyhow::anyhow!(
                    "域名 {} 验证失败: {}",
                    c.dto.domain,
                    state["error"]
                )));
            }
            if tokio::time::Instant::now() > deadline {
                return Err(AppError::Internal(anyhow::anyhow!(
                    "域名 {} 验证超时：请确认 TXT 记录 {} 的值与上方完全一致",
                    c.dto.domain,
                    c.dto.txt_name
                )));
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }
    // finalize + 等待签发 + 下载
    progress("提交 CSR，等待证书签发...".into());
    let mut order_state = fetch_order(&client, &order_url).await?;
    let fin = client
        .jws_request(
            order_state["finalize"].as_str().unwrap_or_default(),
            Some(json!({ "csr": csr_der_b64 })),
            None,
        )
        .await?;
    if !fin.ok() {
        return Err(acme_error(&fin));
    }
    let deadline = tokio::time::Instant::now() + POLL_TIMEOUT;
    loop {
        let status = order_state["status"].as_str().unwrap_or_default();
        if status == "valid" {
            break;
        }
        if status == "invalid" {
            return Err(AppError::Internal(anyhow::anyhow!(
                "证书签发被拒绝: {}",
                order_state["error"]
            )));
        }
        if tokio::time::Instant::now() > deadline {
            return Err(AppError::Internal(anyhow::anyhow!("等待证书签发超时")));
        }
        tokio::time::sleep(POLL_INTERVAL).await;
        order_state = client.jws_request(&order_url, None, None).await?.body;
    }
    let cert_url = order_state["certificate"]
        .as_str()
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("订单缺少 certificate 地址")))?;
    let downloaded = client
        .jws_request(cert_url, None, Some("application/pem-certificate-chain"))
        .await?;
    let cert_pem = downloaded
        .pem
        .filter(|p| p.contains("BEGIN CERTIFICATE"))
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("证书下载失败")))?;
    let (not_before, not_after) = parse_validity(&cert_pem)?;
    // 成功后移除会话
    pending_store().lock().await.remove(id);
    let issuer = if *staging {
        "(Staging) Let's Encrypt"
    } else {
        "Let's Encrypt"
    };
    Ok(DnsCompleted {
        issued: IssuedCert {
            cert_pem,
            key_pem: key_pem.clone(),
            not_before,
            not_after,
            issuer: issuer.to_string(),
        },
        name: name.clone(),
        domains: domains.clone(),
        target: target.clone(),
    })
}

// ---------------------------------------------------------------------------
// 账户与 JWS
// ---------------------------------------------------------------------------

struct AcmeClient {
    http: reqwest::Client,
    directory: Value,
    kid: Option<String>,
    key: SigningKey,
}

/// ACME 目录文档缓存（目录内容极少变化，每次现取要 2s 左右）
static DIR_CACHE: std::sync::OnceLock<Mutex<HashMap<String, (std::time::Instant, Value)>>> =
    std::sync::OnceLock::new();
const DIR_CACHE_TTL: Duration = Duration::from_secs(24 * 3600);

async fn fetch_directory(http: &reqwest::Client, url: &str) -> AppResult<Value> {
    if let Some((at, doc)) = DIR_CACHE
        .get_or_init(Default::default)
        .lock()
        .await
        .get(url)
        .filter(|(at, _)| at.elapsed() < DIR_CACHE_TTL)
    {
        return Ok(doc.clone());
    }
    let doc: Value = http
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("无法访问 ACME 服务目录: {e}")))?
        .json()
        .await
        .map_err(|_| AppError::Internal(anyhow::anyhow!("ACME 服务目录格式错误")))?;
    DIR_CACHE
        .get_or_init(Default::default)
        .lock()
        .await
        .insert(url.to_string(), (std::time::Instant::now(), doc.clone()));
    Ok(doc)
}

/// 加载或生成 ACME 账户密钥（P-256 私钥标量，base64 持久化）
async fn load_account_key(data_dir: &Path) -> AppResult<SigningKey> {
    let dir = data_dir.join(CERT_DIR);
    tokio::fs::create_dir_all(&dir).await?;
    let key_path = dir.join("acme-account.key");
    if key_path.is_file() {
        let raw = tokio::fs::read_to_string(&key_path).await?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(raw.trim())
            .map_err(|_| AppError::Internal(anyhow::anyhow!("ACME 账户密钥文件损坏")))?;
        let mut fb = p256::FieldBytes::default();
        if bytes.len() != 32 {
            return Err(AppError::Internal(anyhow::anyhow!("ACME 账户密钥文件损坏")));
        }
        fb.as_mut_slice().copy_from_slice(&bytes);
        return SigningKey::from_bytes(&fb)
            .map_err(|_| AppError::Internal(anyhow::anyhow!("ACME 账户密钥不合法")));
    }
    // 拒绝采样生成合法标量
    let mut buf = [0u8; 32];
    let key = loop {
        rand::rng().fill_bytes(&mut buf);
        let mut fb = p256::FieldBytes::default();
        fb.as_mut_slice().copy_from_slice(&buf);
        if let Ok(sk) = SigningKey::from_bytes(&fb) {
            break sk;
        }
    };
    tokio::fs::write(&key_path, base64::engine::general_purpose::STANDARD.encode(key.to_bytes()))
        .await?;
    use std::os::unix::fs::PermissionsExt;
    let _ = tokio::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600)).await;
    tracing::info!("已生成 ACME 账户密钥");
    Ok(key)
}

impl AcmeClient {
    async fn new(
        data_dir: &Path,
        staging: bool,
        contact: Option<&str>,
        progress: &mut (dyn FnMut(String) + Send),
    ) -> AppResult<Self> {
        let dir_url = if staging { LE_STAGING_DIR } else { LE_DIR };
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| AppError::Internal(e.into()))?;
        let directory = fetch_directory(&http, dir_url).await?;
        let key = load_account_key(data_dir).await?;
        let mut client = Self {
            http,
            directory,
            kid: None,
            key,
        };
        // newAccount 对同一 JWK 幂等：已注册则直接返回现有账户
        let mut payload = json!({ "termsOfServiceAgreed": true });
        if let Some(email) = contact.map(|s| s.trim()).filter(|s| !s.is_empty()) {
            payload["contact"] = json!([format!("mailto:{email}")]);
        }
        progress("注册/确认 ACME 账户...".into());
        let resp = client
            .jws_request(client.directory["newAccount"].as_str().unwrap_or_default(), Some(payload), None)
            .await?;
        if !resp.ok() {
            tracing::warn!("ACME 账户注册失败: {} {}", resp.status, resp.body);
            return Err(acme_error(&resp));
        }
        if let Some(kid) = resp.location {
            client.kid = Some(kid);
        }
        Ok(client)
    }

    /// RFC 7638 JWK 指纹（ACME keyAuthorization 使用账户公钥指纹）
    fn thumbprint(&self) -> AppResult<String> {
        let bytes = self.key.verifying_key().to_sec1_bytes();
        if bytes.len() != 65 || bytes[0] != 0x04 {
            return Err(AppError::Internal(anyhow::anyhow!("账户公钥格式错误")));
        }
        let x = b64url(&bytes[1..33]);
        let y = b64url(&bytes[33..65]);
        let canonical = format!("{{\"crv\":\"P-256\",\"kty\":\"EC\",\"x\":\"{x}\",\"y\":\"{y}\"}}");
        Ok(b64url(&Sha256::digest(canonical.as_bytes())))
    }

    fn jwk(&self) -> AppResult<Value> {
        let bytes = self.key.verifying_key().to_sec1_bytes();
        if bytes.len() != 65 || bytes[0] != 0x04 {
            return Err(AppError::Internal(anyhow::anyhow!("账户公钥格式错误")));
        }
        Ok(json!({
            "kty": "EC",
            "crv": "P-256",
            "x": b64url(&bytes[1..33]),
            "y": b64url(&bytes[33..65]),
        }))
    }

    async fn nonce(&self) -> AppResult<String> {
        let url = self
            .directory["newNonce"]
            .as_str()
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("目录缺少 newNonce")))?;
        let resp = self
            .http
            .head(url)
            .send()
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("获取 nonce 失败: {e}")))?;
        resp.headers()
            .get("replay-nonce")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("响应缺少 Replay-Nonce")))
    }

    /// ES256 JWS 请求。payload=None 表示 POST-as-GET；accept_pem=true 时按 PEM 文本读响应体
    async fn jws_request(
        &self,
        url: &str,
        payload: Option<Value>,
        accept_pem: Option<&str>,
    ) -> AppResult<JwsResponse> {
        if url.is_empty() {
            return Err(AppError::Internal(anyhow::anyhow!("ACME 请求地址为空")));
        }
        let nonce = self.nonce().await?;
        let mut protected = json!({ "alg": "ES256", "url": url, "nonce": nonce });
        match &self.kid {
            Some(kid) => protected["kid"] = json!(kid),
            None => protected["jwk"] = self.jwk()?,
        }
        let protected_b64 = b64url(serde_json::to_string(&protected)?.as_bytes());
        let payload_b64 = match &payload {
            Some(v) => b64url(serde_json::to_string(v)?.as_bytes()),
            None => String::new(),
        };
        let signing_input = format!("{protected_b64}.{payload_b64}");
        let digest = Sha256::digest(signing_input.as_bytes());
        let sig: p256::ecdsa::DerSignature = self
            .key
            .sign_prehash(&digest)
            .map_err(|e| AppError::Internal(anyhow::anyhow!("JWS 签名失败: {e}")))?;
        let raw = ecdsa_raw(sig.to_bytes().as_ref())?;
        let body = json!({
            "protected": protected_b64,
            "payload": payload_b64,
            "signature": b64url(&raw),
        });
        let mut req = self.http.post(url).header("content-type", "application/jose+json");
        if let Some(accept) = accept_pem {
            req = req.header("accept", accept);
        }
        let resp = req
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("ACME 请求失败: {e}")))?;
        let status = resp.status().as_u16();
        let location = resp
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let out = if accept_pem.is_some() {
            let text = resp
                .text()
                .await
                .map_err(|e| AppError::Internal(anyhow::anyhow!("读取证书响应失败: {e}")))?;
            JwsResponse {
                status,
                body: Value::Null,
                pem: Some(text),
                location,
            }
        } else {
            let text = resp.text().await.unwrap_or_default();
            let body: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
            JwsResponse {
                status,
                body,
                pem: None,
                location,
            }
        };
        Ok(out)
    }
}

struct JwsResponse {
    status: u16,
    body: Value,
    pem: Option<String>,
    location: Option<String>,
}

impl JwsResponse {
    fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// ECDSA 签名转 JWS 需要的 64 字节裸格式（r||s，各 32 字节）
fn ecdsa_raw(der: &[u8]) -> AppResult<Vec<u8>> {
    // DER: SEQUENCE { INTEGER r, INTEGER s }
    if der.first() != Some(&0x30) {
        return Err(AppError::Internal(anyhow::anyhow!("签名 DER 格式错误")));
    }
    let mut idx = 2; // 跳过 SEQUENCE tag + 长度（短格式）
    let read_int = |der: &[u8], idx: &mut usize| -> AppResult<Vec<u8>> {
        if der.get(*idx) != Some(&0x02) {
            return Err(AppError::Internal(anyhow::anyhow!("签名整数格式错误")));
        }
        *idx += 1;
        let len = der.get(*idx).copied().ok_or_else(|| {
            AppError::Internal(anyhow::anyhow!("签名长度缺失"))
        })?;
        *idx += 1;
        if len & 0x80 != 0 {
            return Err(AppError::Internal(anyhow::anyhow!("不支持长整数编码")));
        }
        let end = *idx + len as usize;
        let bytes = der
            .get(*idx..end)
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("签名内容缺失")))?
            .to_vec();
        *idx = end;
        Ok(bytes)
    };
    let mut r = read_int(der, &mut idx)?;
    let mut s = read_int(der, &mut idx)?;
    // 去掉前导零并补齐 32 字节
    while r.len() > 1 && r[0] == 0 {
        r.remove(0);
    }
    while s.len() > 1 && s[0] == 0 {
        s.remove(0);
    }
    if r.len() > 32 || s.len() > 32 {
        return Err(AppError::Internal(anyhow::anyhow!("签名分量过长")));
    }
    let mut out = vec![0u8; 64];
    out[32 - r.len()..32].copy_from_slice(&r);
    out[64 - s.len()..64].copy_from_slice(&s);
    Ok(out)
}

// ---------------------------------------------------------------------------
// HTTP-01 应答：内置 80 端口服务 或 网站根目录文件
// ---------------------------------------------------------------------------

enum Sink {
    /// 内置服务：token → keyAuthorization
    Embedded {
        tokens: Arc<Mutex<HashMap<String, String>>>,
        shutdown: tokio::sync::watch::Sender<bool>,
    },
    /// 文件模式：写入某网站根目录的 .well-known/acme-challenge/
    Files { dir: PathBuf },
}

impl Sink {
    async fn put(&self, token: &str, key_auth: &str) -> AppResult<()> {
        match self {
            Sink::Embedded { tokens, .. } => {
                tokens.lock().await.insert(token.to_string(), key_auth.to_string());
                Ok(())
            }
            Sink::Files { dir } => {
                let path = dir.join(token);
                tokio::fs::create_dir_all(dir).await?;
                tokio::fs::write(&path, key_auth).await?;
                Ok(())
            }
        }
    }

    async fn cleanup(&self) {
        match self {
            Sink::Files { dir, .. } => {
            let _ = tokio::fs::remove_dir_all(dir.parent().unwrap_or(dir)).await;
            }
            // 关闭内置 80 端口应答服务，避免端口一直被占用
            Sink::Embedded { shutdown, .. } => {
                let _ = shutdown.send(true);
            }
        }
    }
}

/// 选择 HTTP-01 应答方式：80 空闲 → 内置服务；被 nginx 占用 → 写入匹配网站根目录
async fn prepare_sink(
    db: &SqlitePool,
    domains: &[String],
) -> AppResult<Sink> {
    if process::port_conflict(80, "0.0.0.0").is_none() {
        return start_embedded_sink().await;
    }
    // 80 被占用（通常是网站 nginx）：找域名匹配或默认站点的根目录
    #[derive(sqlx::FromRow)]
    struct Row {
        root: String,
        domain: String,
        default_site: bool,
    }
    let rows = sqlx::query_as::<_, Row>(
        "SELECT root, domain, default_site FROM websites WHERE root <> '' ORDER BY default_site DESC, id",
    )
    .fetch_all(db)
    .await
    .map_err(|e| AppError::Internal(e.into()))?;
    for row in &rows {
        let site_domains: Vec<&str> = row.domain.split(',').map(|s| s.trim()).collect();
        let matched = domains.iter().any(|d| {
            let bare = d.trim_start_matches("*.");
            site_domains.iter().any(|sd| *sd == d || *sd == bare || sd.ends_with(&format!(".{bare}")))
        });
        if matched || row.default_site {
            let dir = PathBuf::from(&row.root).join(".well-known/acme-challenge");
            return Ok(Sink::Files {
                dir,
            });
        }
    }
    Err(AppError::BadRequest(
        "80 端口已被占用且没有匹配的网站，无法使用 HTTP-01 验证；请改用 DNS 验证或先创建网站".into(),
    ))
}

async fn start_embedded_sink() -> AppResult<Sink> {
    let listener = tokio::net::TcpListener::bind("0.0.0.0:80")
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("绑定 80 端口失败: {e}")))?;
    let tokens: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
    let (tx, mut rx) = tokio::sync::watch::channel(false);
    let route_tokens = tokens.clone();
    let app = axum::Router::new().route(
        "/.well-known/acme-challenge/{token}",
        axum::routing::get(move |axum::extract::Path(token): axum::extract::Path<String>| {
            let tokens = route_tokens.clone();
            async move {
                let value = tokens.lock().await.get(&token).cloned();
                match value {
                    Some(v) => (
                        axum::http::StatusCode::OK,
                        [(axum::http::header::CONTENT_TYPE, "text/plain")],
                        v,
                    ),
                    None => (
                        axum::http::StatusCode::NOT_FOUND,
                        [(axum::http::header::CONTENT_TYPE, "text/plain")],
                        String::new(),
                    ),
                }
            }
        }),
    );
    tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = rx.changed().await;
            })
            .await;
    });
    tracing::info!("ACME HTTP-01 内置应答服务已启动（0.0.0.0:80）");
    Ok(Sink::Embedded { tokens, shutdown: tx })
}

// ---------------------------------------------------------------------------
// 签发流程
// ---------------------------------------------------------------------------

/// 签发（或续期）证书。progress 用于向前端任务推送进度行
pub async fn issue(
    db: &SqlitePool,
    data_dir: &Path,
    domains: &[String],
    email: Option<&str>,
    challenge: Challenge,
    staging: bool,
    mut progress: impl FnMut(String) + Send,
) -> AppResult<IssuedCert> {
    if challenge == Challenge::Dns {
        return Err(AppError::BadRequest(
            "DNS-01 已改为两段式流程：先 prepare 获取解析记录，用户添加后 verify 继续签发".into(),
        ));
    }
    let issuer = if staging {
        "(Staging) Let's Encrypt"
    } else {
        "Let's Encrypt"
    };
    let mut client = AcmeClient::new(data_dir, staging, email, &mut progress).await?;
    let thumbprint = client.thumbprint()?;

    // 1. 生成证书密钥与 CSR
    progress("生成证书私钥与 CSR...".into());
    let mut params = rcgen::CertificateParams::new(domains.to_vec())
        .map_err(|e| AppError::BadRequest(format!("域名不合法: {e}")))?;
    // 空主题（标准做法）：rcgen 默认 CN "rcgen self signed cert" 会被 LE 拒绝
    params.distinguished_name = rcgen::DistinguishedName::new();
    params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![
        rcgen::ExtendedKeyUsagePurpose::ServerAuth,
        rcgen::ExtendedKeyUsagePurpose::ClientAuth,
    ];
    let key_pair = rcgen::KeyPair::generate()
        .map_err(|e| AppError::Internal(anyhow::anyhow!("生成私钥失败: {e}")))?;
    let csr = params
        .serialize_request(&key_pair)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("生成 CSR 失败: {e}")))?;
    let key_pem = key_pair.serialize_pem();
    let csr_der_b64 = b64url(csr.der().as_ref());

    // 2. 创建订单
    let identifiers: Vec<Value> = domains
        .iter()
        .map(|d| json!({ "type": "dns", "value": d }))
        .collect();
    progress("创建 ACME 订单...".into());
    let order = client
        .jws_request(
            client.directory["newOrder"].as_str().unwrap_or_default(),
            Some(json!({ "identifiers": identifiers })),
            None,
        )
        .await?;
    if !order.ok() {
        tracing::warn!("ACME 订单创建失败: {} {}", order.status, order.body);
        return Err(acme_error(&order));
    }
    let order_url = order
        .location
        .clone()
        .or_else(|| order.body["orderUrl"].as_str().map(|s| s.to_string()))
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("订单响应缺少 orderUrl")))?;
    // newOrder 响应体通常为空，授权项与 finalize 地址要再取一次订单对象
    let order = fetch_order(&client, &order_url).await?;

    // 3. 逐个完成授权
    let sink = if challenge == Challenge::Http {
        check_http_reachable(domains, &mut progress).await?;
        Some(prepare_sink(db, domains).await?)
    } else {
        None
    };
    let result = run_challenges(
        &mut client,
        &order,
        &thumbprint,
        sink.as_ref(),
        &mut progress,
    )
    .await;
    if let Some(s) = &sink {
        s.cleanup().await;
    }
    result?;

    // 4. finalize：提交 CSR
    progress("提交 CSR，等待证书签发...".into());
    let fin = client
        .jws_request(
            order["finalize"].as_str().unwrap_or_default(),
            Some(json!({ "csr": csr_der_b64 })),
            None,
        )
        .await?;
    if !fin.ok() {
        return Err(acme_error(&fin));
    }
    // 轮询订单直到 valid
    let mut order_state = order.clone();
    let deadline = tokio::time::Instant::now() + POLL_TIMEOUT;
    loop {
        let status = order_state["status"].as_str().unwrap_or_default();
        if status == "valid" {
            break;
        }
        if status == "invalid" {
            return Err(AppError::Internal(anyhow::anyhow!(
                "证书签发被拒绝: {}",
                order_state["error"]
            )));
        }
        if tokio::time::Instant::now() > deadline {
            return Err(AppError::Internal(anyhow::anyhow!("等待证书签发超时")));
        }
        tokio::time::sleep(POLL_INTERVAL).await;
        let got = client
            .jws_request(&order_url, None, None)
            .await?;
        order_state = got.body;
    }

    // 5. 下载证书链
    let cert_url = order_state["certificate"]
        .as_str()
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("订单缺少 certificate 地址")))?;
    let downloaded = client.jws_request(cert_url, None, Some("application/pem-certificate-chain")).await?;
    let cert_pem = downloaded
        .pem
        .filter(|p| p.contains("BEGIN CERTIFICATE"))
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("证书下载失败")))?;

    // 6. 解析有效期
    let (not_before, not_after) = parse_validity(&cert_pem)?;
    progress("证书签发成功".into());
    Ok(IssuedCert {
        cert_pem,
        key_pem,
        not_before,
        not_after,
        issuer: issuer.to_string(),
    })
}

async fn run_challenges(
    client: &mut AcmeClient,
    order: &Value,
    thumbprint: &str,
    sink: Option<&Sink>,
    progress: &mut (dyn FnMut(String) + Send),
) -> AppResult<()> {
    let authz_urls: Vec<String> = order["authorizations"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    if authz_urls.is_empty() {
        return Err(AppError::Internal(anyhow::anyhow!("订单没有授权项")));
    }
    let want = "http-01";
    for url in &authz_urls {
        let state = client.jws_request(url, None, None).await?;
        if !state.ok() {
            return Err(acme_error(&state));
        }
        if state.body["status"].as_str() == Some("valid") {
            continue;
        }
        let identifier = state.body["identifier"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let challenge_obj = state.body["challenges"]
            .as_array()
            .and_then(|arr| arr.iter().find(|c| c["type"].as_str() == Some(want)))
            .cloned()
            .ok_or_else(|| {
                AppError::Internal(anyhow::anyhow!("域名 {identifier} 不支持 {want} 验证"))
            })?;
        let token = challenge_obj["token"].as_str().unwrap_or_default().to_string();
        let challenge_url = challenge_obj["url"].as_str().unwrap_or_default().to_string();
        let key_auth = format!("{token}.{thumbprint}");
        // HTTP-01：放置验证内容（DNS-01 走 prepare/verify 两段式流程）
        let s = sink
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("缺少验证应答服务")))?;
        s.put(&token, &key_auth).await?;
        progress(format!("域名 {identifier}: 验证内容已就绪，等待 Let's Encrypt 抓取..."));
        // 通知 ACME 服务器开始验证
        let resp = client
            .jws_request(&challenge_url, Some(json!({})), None)
            .await?;
        if !resp.ok() {
            return Err(acme_error(&resp));
        }
        let mut state = resp.body.clone();
        let deadline = tokio::time::Instant::now() + POLL_TIMEOUT;
        loop {
            let st = state["status"].as_str().unwrap_or_default();
            if st == "valid" {
                progress(format!("域名 {identifier}: 验证通过"));
                break;
            }
            if st == "invalid" {
                let detail = state["error"]["detail"]
                    .as_str()
                    .or_else(|| state["error"].as_str())
                    .unwrap_or("未知原因");
                let hint = "（HTTP-01 要求域名有公网 A 记录且 80 端口公网可达；内网环境请用 DNS-01）";
                return Err(AppError::Internal(anyhow::anyhow!(
                    "域名 {identifier} 验证失败: {detail}{hint}"
                )));
            }
            if tokio::time::Instant::now() > deadline {
                let hint = "请确认该域名可从公网通过 80 端口访问本机";
                return Err(AppError::Internal(anyhow::anyhow!(
                    "域名 {identifier} 验证超时：{hint}"
                )));
            }
            tokio::time::sleep(POLL_INTERVAL).await;
            let got = client.jws_request(url, None, None).await?;
            if got.ok() {
                state = got.body;
            }
        }
    }
    Ok(())
}

/// 从证书链 PEM 解析叶子证书有效期（UTC，"YYYY-MM-DD HH:MM:SS"）
fn parse_validity(cert_pem: &str) -> AppResult<(String, String)> {
    use x509_parser::prelude::*;
    // 取第一段 PEM 的 base64 内容转 DER
    let begin = "-----BEGIN CERTIFICATE-----";
    let end = "-----END CERTIFICATE-----";
    let start = cert_pem
        .find(begin)
        .map(|i| i + begin.len())
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("证书内容不是 PEM 格式")))?;
    let stop = cert_pem
        .find(end)
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("证书 PEM 不完整")))?;
    let b64: String = cert_pem[start..stop].chars().filter(|c| !c.is_whitespace()).collect();
    let der = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("证书解码失败: {e}")))?;
    let (_, cert) = X509Certificate::from_der(&der)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("解析证书失败: {e}")))?;
    let fmt = |t: ASN1Time| -> String {
        let dt = t.to_datetime();
        // time::Month 是枚举（Display 为英文月名），转数字再格式化
        let month: u8 = dt.month().into();
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            dt.year(),
            month,
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second()
        )
    };
    Ok((
        fmt(cert.validity().not_before),
        fmt(cert.validity().not_after),
    ))
}

fn acme_error(resp: &JwsResponse) -> AppError {
    let title = resp.body["title"].as_str().unwrap_or("ACME 错误");
    let detail = resp.body["detail"].as_str().unwrap_or("");
    AppError::Internal(anyhow::anyhow!("{} {}", title, detail.trim()))
}

// ---------------------------------------------------------------------------
// 到期解析与自动续期
// ---------------------------------------------------------------------------

/// "YYYY-MM-DD HH:MM:SS"（UTC）→ Unix 秒
fn parse_utc(s: &str) -> Option<i64> {
    let mut it = s.split(['-', ' ', ':']);
    let y: i64 = it.next()?.parse().ok()?;
    let mo: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.parse().ok()?;
    let h: i64 = it.next()?.parse().ok()?;
    let mi: i64 = it.next()?.parse().ok()?;
    let se: i64 = it.next()?.parse().ok()?;
    Some(days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se)
}

/// Howard Hinnant 日期算法：civil → 距 1970-01-01 天数
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// 距到期天数（负数表示已过期）
pub fn days_until(not_after: &str) -> Option<i64> {
    let ts = parse_utc(not_after)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    Some((ts - now) / 86400)
}

/// 后台自动续期：每 24 小时检查一次，HTTP-01 证书到期前 30 天自动续期
pub fn spawn_renewal(db: SqlitePool, data_dir: PathBuf, staging: bool) {
    tokio::spawn(async move {
        // 启动后立即检查一次，之后每 24 小时
        loop {
            if let Err(e) = renew_due(&db, &data_dir, staging).await {
                tracing::warn!("证书自动续期检查失败: {}", e.detail());
            }
            tokio::time::sleep(Duration::from_secs(24 * 3600)).await;
        }
    });
}

async fn renew_due(db: &SqlitePool, data_dir: &Path, staging: bool) -> AppResult<usize> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: i64,
        name: String,
        cert_path: String,
        key_path: String,
        domains: String,
        not_after: String,
    }
    let rows = sqlx::query_as::<_, Row>(
        "SELECT id, name, cert_path, key_path, domains, not_after FROM nginx_certs
         WHERE source = 'acme' AND challenge = 'http' AND not_after <> ''",
    )
    .fetch_all(db)
    .await?;
    let mut renewed = 0;
    for row in rows {
        let Some(left) = days_until(&row.not_after) else {
            continue;
        };
        if left > RENEW_AHEAD_DAYS {
            continue;
        }
        let domains: Vec<String> =
            serde_json::from_str(&row.domains).unwrap_or_else(|_| vec![row.name.clone()]);
        if domains.is_empty() {
            continue;
        }
        tracing::info!("证书 {} 剩余 {left} 天，开始自动续期", row.name);
        match issue(
            db,
            data_dir,
            &domains,
            None,
            Challenge::Http,
            staging,
            |line| tracing::info!("[续期 {}] {line}", row.name),
        )
        .await
        {
            Ok(issued) => {
                write_cert_files(data_dir, &row.cert_path, &row.key_path, &issued).await?;
                sqlx::query(
                    "UPDATE nginx_certs SET issuer = ?, not_before = ?, not_after = ?, last_renewed_at = datetime('now') WHERE id = ?",
                )
                .bind(&issued.issuer)
                .bind(&issued.not_before)
                .bind(&issued.not_after)
                .bind(row.id)
                .execute(db)
                .await?;
                if crate::service::nginx::is_active().await {
                    let _ = crate::service::nginx::reload().await;
                }
                renewed += 1;
                tracing::info!("证书 {} 续期成功，新到期时间: {}", row.name, issued.not_after);
            }
            Err(e) => tracing::warn!("证书 {} 自动续期失败: {}", row.name, e.detail()),
        }
    }
    Ok(renewed)
}

/// 写入证书文件（私钥 0600）
pub async fn write_cert_files(
    _data_dir: &Path,
    cert_path: &str,
    key_path: &str,
    issued: &IssuedCert,
) -> AppResult<()> {
    tokio::fs::write(cert_path, issued.cert_pem.as_bytes()).await?;
    tokio::fs::write(key_path, issued.key_pem.as_bytes()).await?;
    use std::os::unix::fs::PermissionsExt;
    let _ = tokio::fs::set_permissions(key_path, std::fs::Permissions::from_mode(0o600)).await;
    Ok(())
}
