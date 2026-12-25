use serde::{Deserialize, Serialize};

/// 网站
#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Website {
    pub id: i64,
    pub name: String,
    /// 主域名，多个用逗号分隔
    pub domain: String,
    /// static | proxy
    pub kind: String,
    pub root: String,
    pub proxy_pass: String,
    pub created_at: String,
    pub remarks: String,
    pub default_site: bool,
    pub force_https: bool,
    pub ssl_cert_id: Option<i64>,
    pub ssl_cert_name: Option<String>,
    /// 伪静态自定义规则（location 内指令）
    pub rewrite: String,
    /// 访问限制：IP 黑名单（每行一个）
    pub deny_ips: String,
    /// 是否监听 IPv6
    pub listen_ipv6: bool,
}

/// 网站更新请求（None 表示不修改）
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteUpdateRequest {
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub proxy_pass: Option<String>,
    #[serde(default)]
    pub remarks: Option<String>,
    #[serde(default)]
    pub force_https: Option<bool>,
    /// Some(None) 表示清除证书绑定
    #[serde(default)]
    pub ssl_cert_id: Option<Option<i64>>,
    #[serde(default)]
    pub rewrite: Option<String>,
    #[serde(default)]
    pub deny_ips: Option<String>,
    #[serde(default)]
    pub listen_ipv6: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteCreateRequest {
    pub name: String,
    pub domain: String,
    /// static | proxy
    pub kind: String,
    /// static 类型可选根目录（默认面板数据目录 www/<name>）
    #[serde(default)]
    pub root: Option<String>,
    /// proxy 类型的上游地址（http:// 或 https://）
    #[serde(default)]
    pub proxy_pass: Option<String>,
    /// 监听 IPv6
    #[serde(default)]
    pub listen_ipv6: bool,
    /// 创建时绑定证书（可选）
    #[serde(default)]
    pub ssl_cert_id: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxStatus {
    pub installed: bool,
    pub active: bool,
    pub version: Option<String>,
}

/// 上传的 SSL 证书
#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxCert {
    pub id: i64,
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CertCreateRequest {
    pub name: String,
    /// PEM 证书内容
    pub cert: String,
    /// PEM 私钥内容
    pub key: String,
}
