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
    /// 绑定的运行环境（反代到其端口）
    pub runtime_id: Option<i64>,
    pub runtime_name: Option<String>,
}

/// 三态反序列化：缺省 → None（不修改）；null → Some(Value::Null)（解除）；值 → Some(v)
fn runtime_id_tristate<'de, D>(d: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Some(serde_json::Value::deserialize(d)?))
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
    /// 运行环境绑定三态：数字=绑定 / null=解除 / 缺省=不修改
    /// （serde 的 Option 无法区分 null 与缺省，故用 Value + 自定义反序列化承载）
    #[serde(default, deserialize_with = "runtime_id_tristate")]
    pub runtime_id: Option<serde_json::Value>,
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
    /// 绑定运行环境（可选；绑定后强制反向代理到其端口）
    #[serde(default)]
    pub runtime_id: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxStatus {
    pub installed: bool,
    pub active: bool,
    pub version: Option<String>,
}

/// SSL 证书（手动上传或 ACME 签发）
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxCert {
    pub id: i64,
    pub name: String,
    pub created_at: String,
    /// manual | acme
    pub source: String,
    /// ACME 证书覆盖的域名列表
    pub domains: Vec<String>,
    /// 签发机构（ACME 证书）
    pub issuer: String,
    /// 生效时间（UTC）
    pub not_before: String,
    /// 到期时间（UTC）
    pub not_after: String,
    /// 验证方式 http | dns（ACME 证书）
    pub challenge: String,
    /// 最近一次自动续期时间
    pub last_renewed_at: String,
}

/// ACME 证书申请请求
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcmeApplyRequest {
    /// 域名列表（支持 *.example.com 泛域名，泛域名仅支持 DNS 验证）
    pub domains: Vec<String>,
    /// 联系邮箱（可选，LE 账户用）
    #[serde(default)]
    pub email: Option<String>,
    /// 验证方式：http | dns
    pub challenge: String,
    /// 证书名称（可选，默认取主域名）
    #[serde(default)]
    pub name: Option<String>,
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
