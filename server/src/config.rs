use std::path::PathBuf;

use anyhow::Context;
use serde::Deserialize;

/// 面板配置。加载优先级：环境变量 > 配置文件 > 默认值。
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// 监听地址
    pub host: String,
    /// 监听端口
    pub port: u16,
    /// 数据目录（SQLite 数据库、JWT 密钥等）
    pub data_dir: PathBuf,
    /// 前端静态资源目录；目录不存在时仅提供 API
    pub static_dir: Option<PathBuf>,
    /// 会话有效期（小时）
    pub session_ttl_hours: u64,
    /// 应用商店线上仓库地址（如 Cloudflare Worker）；为空时使用内置模板
    pub apps_registry_url: Option<String>,
    /// 监控历史保留天数
    pub monitor_retention_days: u64,
    /// JWT 签名密钥；为空时自动生成并保存到 {data_dir}/secret.key
    pub jwt_secret: Option<String>,
    /// ACME 使用 Let's Encrypt Staging 环境（测试用，避免触发生产限频）
    pub acme_staging: bool,
    /// ghcr.io 镜像加速前缀（如 https://ghcr.nju.edu.cn）；为空直连 ghcr.io
    pub ghcr_mirror: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".into(),
            port: 8090,
            data_dir: dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".openpanel"),
            static_dir: None,
            session_ttl_hours: 24,
            monitor_retention_days: 7,
            apps_registry_url: None,
            jwt_secret: None,
            acme_staging: false,
            ghcr_mirror: None,
        }
    }
}

impl Config {
    /// 加载配置：先读配置文件，再用环境变量覆盖。
    pub fn load() -> anyhow::Result<Self> {
        let mut config = Self::default();

        // 配置文件候选路径：当前目录 + 数据目录（数据目录受环境变量影响，
        // 但 toml 加载会整体替换 config，故此处只解析路径不写入 config）
        let env_data_dir = std::env::var("OPENPANEL_DATA_DIR")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| config.data_dir.clone());
        let candidates = [
            PathBuf::from("openpanel.toml"),
            env_data_dir.join("openpanel.toml"),
        ];
        for path in candidates {
            if path.is_file() {
                let content = std::fs::read_to_string(&path)
                    .with_context(|| format!("读取配置文件失败: {}", path.display()))?;
                config = toml::from_str(&content)
                    .with_context(|| format!("解析配置文件失败: {}", path.display()))?;
                break;
            }
        }

        // 环境变量覆盖（文件加载之后，优先级最高）
        if let Ok(v) = std::env::var("OPENPANEL_HOST") {
            config.host = v;
        }
        if let Ok(v) = std::env::var("OPENPANEL_PORT") {
            config.port = v
                .parse()
                .context("环境变量 OPENPANEL_PORT 不是合法端口号")?;
        }
        if let Ok(v) = std::env::var("OPENPANEL_DATA_DIR") {
            config.data_dir = PathBuf::from(v);
        }
        if let Ok(v) = std::env::var("OPENPANEL_STATIC_DIR") {
            config.static_dir = Some(PathBuf::from(v));
        }
        if let Ok(v) = std::env::var("OPENPANEL_MONITOR_RETENTION_DAYS") {
            config.monitor_retention_days = v.parse().context("OPENPANEL_MONITOR_RETENTION_DAYS 不是合法数字")?;
        }
        if let Ok(v) = std::env::var("OPENPANEL_APPS_REGISTRY") {
            config.apps_registry_url = if v.trim().is_empty() {
                None
            } else {
                Some(v.trim().to_string())
            };
        }
        if let Ok(v) = std::env::var("OPENPANEL_ACME_STAGING") {
            config.acme_staging = matches!(v.trim(), "1" | "true" | "yes" | "on");
        }
        if let Ok(v) = std::env::var("OPENPANEL_GHCR_MIRROR") {
            config.ghcr_mirror = if v.trim().is_empty() {
                None
            } else {
                Some(v.trim().to_string())
            };
        }

        // 默认静态资源目录：./web/dist（存在时启用）
        if config.static_dir.is_none() {
            let candidate = PathBuf::from("web/dist");
            if candidate.is_dir() {
                config.static_dir = Some(candidate);
            }
        }

        std::fs::create_dir_all(&config.data_dir)
            .with_context(|| format!("创建数据目录失败: {}", config.data_dir.display()))?;
        Ok(config)
    }

    /// 获取 JWT 签名密钥：配置指定优先，否则从数据目录读取，不存在则生成。
    pub fn jwt_secret_key(&self) -> anyhow::Result<String> {
        if let Some(secret) = &self.jwt_secret {
            if !secret.is_empty() {
                return Ok(secret.clone());
            }
        }

        let key_path = self.data_dir.join("secret.key");
        if key_path.is_file() {
            let secret = std::fs::read_to_string(&key_path)
                .with_context(|| format!("读取密钥文件失败: {}", key_path.display()))?;
            let secret = secret.trim().to_string();
            if !secret.is_empty() {
                return Ok(secret);
            }
        }

        // 生成 32 字节随机密钥（hex 编码）并持久化
        use rand::Rng;
        let mut bytes = [0u8; 32];
        rand::rng().fill_bytes(&mut bytes);
        let secret: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        std::fs::write(&key_path, &secret)
            .with_context(|| format!("写入密钥文件失败: {}", key_path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600))
                .with_context(|| format!("设置密钥文件权限失败: {}", key_path.display()))?;
        }
        tracing::info!("已生成新的 JWT 密钥: {}", key_path.display());
        Ok(secret)
    }
}
