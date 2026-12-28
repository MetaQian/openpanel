use std::path::{Path, PathBuf};

use bollard::query_parameters::ListContainersOptions;

use crate::dto::{
    DbAccountCreateRequest, DbAccountDto, DbAccountUpdateRequest, DbBackupDto, DbInfoDto,
    DbInstanceDto,
};
use crate::error::{AppError, AppResult};
use crate::service::docker::DockerService;

pub struct DbService {
    docker: std::sync::Arc<DockerService>,
    data_dir: PathBuf,
}

/// 解析 SHOW GRANTS 输出中的授权库名
fn parse_grant_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        // 形如 GRANT ALL PRIVILEGES ON `db`.* TO `u`@`h`
        if let Some(pos) = line.find(" ON `") {
            let rest = &line[pos + 5..];
            if let Some(end) = rest.find('`') {
                let db = &rest[..end];
                if !db.is_empty() && db != "*" && !out.iter().any(|d| d == db) {
                    out.push(db.to_string());
                }
            }
        }
    }
    out
}

/// redis-cli 参数：有密码时带 -a
fn redis_cli_args<'a>(pass: &'a str, cmd: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["redis-cli"];
    if !pass.is_empty() {
        args.push("-a");
        args.push(pass);
    }
    args.extend_from_slice(cmd);
    args
}

impl DbService {
    pub fn new(docker: std::sync::Arc<DockerService>, data_dir: PathBuf) -> Self {
        Self { docker, data_dir }
    }

    fn engine_of(image: &str) -> Option<&'static str> {
        let base = image
            .split(':')
            .next()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_lowercase();
        match base.as_str() {
            "mysql" | "mariadb" | "percona" => Some("mysql"),
            "postgres" => Some("postgres"),
            "redis" | "valkey" => Some("redis"),
            "mongo" => Some("mongodb"),
            _ => None,
        }
    }

    fn engine_port(engine: &str) -> u16 {
        match engine {
            "mysql" => 3306,
            "postgres" => 5432,
            "redis" => 6379,
            _ => 27017,
        }
    }

    fn backup_root(&self, container_id: &str) -> PathBuf {
        self.data_dir
            .join("db-backups")
            .join(&container_id.chars().take(12).collect::<String>())
    }

    async fn docker_exec(&self, container: &str, args: &[&str]) -> AppResult<String> {
        let mut cmd = tokio::process::Command::new("docker");
        cmd.arg("exec").arg(container);
        cmd.args(args);
        let out = cmd
            .output()
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("docker exec 失败: {e}")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(AppError::BadRequest(if err.is_empty() {
                format!("命令执行失败: {}", args.join(" "))
            } else {
                err
            }));
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    /// 容器 env 中取 root 密码
    async fn root_password(&self, container: &str) -> Option<String> {
        let out = tokio::process::Command::new("docker")
            .args(["inspect", "--format", "{{json .Config.Env}}", container])
            .output()
            .await
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let envs: Vec<String> = serde_json::from_slice(out.stdout.as_slice()).ok()?;
        for e in envs {
            for key in ["MYSQL_ROOT_PASSWORD=", "POSTGRES_PASSWORD=", "MONGO_INITDB_ROOT_PASSWORD="] {
                if let Some(v) = e.strip_prefix(key) {
                    if !v.is_empty() {
                        return Some(v.to_string());
                    }
                }
            }
        }
        // redis 等通过启动参数 --requirepass 设置密码
        let cmd_out = tokio::process::Command::new("docker")
            .args(["inspect", "--format", "{{json .Config.Cmd}}", container])
            .output()
            .await
            .ok()?;
        if cmd_out.status.success() {
            let cmd: Vec<String> = serde_json::from_slice(cmd_out.stdout.as_slice()).unwrap_or_default();
            if let Some(pos) = cmd.iter().position(|s| s == "--requirepass") {
                if let Some(v) = cmd.get(pos + 1) {
                    if !v.is_empty() {
                        return Some(v.clone());
                    }
                }
            }
        }
        None
    }

    /// 发现运行中的数据库实例
    pub async fn instances(&self) -> AppResult<Vec<DbInstanceDto>> {
        let list = self
            .docker
            .client()
            .list_containers(Some(ListContainersOptions {
                all: false,
                ..Default::default()
            }))
            .await
            .map_err(|e| AppError::Internal(anyhow::anyhow!("docker 不可用: {e}")))?;

        let mut out = Vec::new();
        for c in &list {
            let image = c.image.clone().unwrap_or_default();
            let Some(engine) = Self::engine_of(&image) else {
                continue;
            };
            let id = c.id.clone().unwrap_or_default();
            let name = c
                .names
                .clone()
                .and_then(|n| n.first().cloned())
                .unwrap_or_default()
                .trim_start_matches('/')
                .to_string();
            let host_port = c
                .ports
                .clone()
                .and_then(|ports| {
                    ports.into_iter().find_map(|p| {
                        (p.public_port.is_some()
                            && p.private_port == Self::engine_port(engine))
                        .then(|| p.public_port.unwrap_or(0))
                    })
                });
            let version = image.split(':').nth(1).unwrap_or("latest").to_string();
            let root_password = self.root_password(&id).await;
            out.push(DbInstanceDto {
                container_id: id.chars().take(12).collect(),
                container_name: name,
                engine: engine.to_string(),
                version,
                status: match c.state {
                    Some(bollard::models::ContainerSummaryStateEnum::RUNNING) => {
                        "running".to_string()
                    }
                    _ => "stopped".to_string(),
                },
                host_port,
                root_password,
            });
        }
        Ok(out)
    }

    fn validate_name(name: &str) -> AppResult<()> {
        if name.is_empty()
            || name.len() > 64
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(AppError::BadRequest(
                "数据库名仅支持字母/数字/_/-（不超过 64 位）".into(),
            ));
        }
        Ok(())
    }

    fn validate_ident(name: &str, what: &str) -> AppResult<()> {
        if name.is_empty()
            || name.len() > 64
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(AppError::BadRequest(format!(
                "{what}仅支持字母/数字/下划线/短横线（不超过 64 位）"
            )));
        }
        Ok(())
    }

    fn validate_password(pwd: &str) -> AppResult<()> {
        if pwd.is_empty() || pwd.len() > 128 {
            return Err(AppError::BadRequest("密码不能为空且不超过 128 位".into()));
        }
        // 密码以单引号拼入 SQL，禁止引号/反斜杠/分号/空格避免注入
        if pwd.chars().any(|c| matches!(c, '\'' | '"' | '`' | '\\' | ';' | ' ')) {
            return Err(AppError::BadRequest(
                "密码不能包含引号、反斜杠、分号或空格".into(),
            ));
        }
        Ok(())
    }

    fn validate_host(host: &str) -> AppResult<()> {
        if host.is_empty()
            || host.len() > 64
            || !host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '%' | '.' | ':' | '-'))
        {
            return Err(AppError::BadRequest("host 格式不合法".into()));
        }
        Ok(())
    }

    /// 账号列表
    pub async fn list_accounts(&self, container: &str) -> AppResult<Vec<DbAccountDto>> {
        let inst = self.find_instance(container).await?;
        let pass = inst.root_password.unwrap_or_default();
        match inst.engine.as_str() {
            "mysql" => {
                let text = self
                    .docker_exec(
                        &inst.container_name,
                        &[
                            "mysql",
                            "-uroot",
                            &format!("-p{pass}"),
                            "-N",
                            "-B",
                            "-e",
                            "SELECT user, host FROM mysql.user",
                        ],
                    )
                    .await?;
                let pairs: Vec<(String, String)> = text
                    .lines()
                    .filter_map(|l| {
                        let mut it = l.split('\t');
                        let user = it.next()?.trim().to_string();
                        let host = it.next().unwrap_or("").trim().to_string();
                        if user.is_empty() {
                            None
                        } else {
                            Some((user, host))
                        }
                    })
                    .collect();
                let mut out = Vec::new();
                for (user, host) in pairs {
                    let grants_text = self
                        .docker_exec(
                            &inst.container_name,
                            &[
                                "mysql",
                                "-uroot",
                                &format!("-p{pass}"),
                                "-N",
                                "-B",
                                "-e",
                                &format!("SHOW GRANTS FOR `{user}`@`{host}`"),
                            ],
                        )
                        .await
                        .unwrap_or_default();
                    out.push(DbAccountDto {
                        name: user,
                        host: Some(host),
                        detail: None,
                        grants: parse_grant_lines(&grants_text),
                    });
                }
                Ok(out)
            }
            "postgres" => {
                let text = self
                    .docker_exec(
                        &inst.container_name,
                        &[
                            "psql",
                            "-U",
                            "postgres",
                            "-Atc",
                            "SELECT rolname FROM pg_roles WHERE rolcanlogin AND rolname NOT LIKE 'pg\\_%'",
                        ],
                    )
                    .await?;
                Ok(text
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| DbAccountDto {
                        name: l.trim().to_string(),
                        host: None,
                        detail: None,
                        grants: vec![],
                    })
                    .collect())
            }
            "redis" => {
                let text = self
                    .docker_exec(
                        &inst.container_name,
                        &redis_cli_args(&pass, &["ACL", "LIST"]),
                    )
                    .await?;
                Ok(text
                    .lines()
                    .filter_map(|l| {
                        let mut it = l.splitn(2, ' ');
                        if it.next()? != "user" {
                            return None;
                        }
                        let rest = it.next()?.trim().to_string();
                        let mut parts = rest.splitn(2, ' ');
                        let name = parts.next()?.to_string();
                        if name.is_empty() {
                            return None;
                        }
                        Some(DbAccountDto {
                            name,
                            host: None,
                            detail: Some(rest),
                            grants: vec![],
                        })
                    })
                    .collect())
            }
            _ => Err(AppError::BadRequest("该引擎暂不支持账号管理".into())),
        }
    }

    /// 创建账号（可选授权某个库的全部权限）
    pub async fn create_account(&self, container: &str, req: &DbAccountCreateRequest) -> AppResult<()> {
        Self::validate_ident(&req.name, "账号名")?;
        Self::validate_password(&req.password)?;
        if let Some(db) = &req.grant_db {
            Self::validate_ident(db, "数据库名")?;
        }
        let inst = self.find_instance(container).await?;
        let pass = inst.root_password.unwrap_or_default();
        match inst.engine.as_str() {
            "mysql" => {
                let host = req.host.clone().unwrap_or_else(|| "%".to_string());
                Self::validate_host(&host)?;
                self.docker_exec(
                    &inst.container_name,
                    &[
                        "mysql",
                        "-uroot",
                        &format!("-p{pass}"),
                        "-e",
                        &format!(
                            "CREATE USER IF NOT EXISTS `{}`@`{}` IDENTIFIED BY '{}'",
                            req.name, host, req.password
                        ),
                    ],
                )
                .await?;
                if let Some(db) = &req.grant_db {
                    self.docker_exec(
                        &inst.container_name,
                        &[
                            "mysql",
                            "-uroot",
                            &format!("-p{pass}"),
                            "-e",
                            &format!(
                                "GRANT ALL PRIVILEGES ON `{}`.* TO `{}`@`{}`",
                                db, req.name, host
                            ),
                        ],
                    )
                    .await?;
                }
            }
            "postgres" => {
                self.docker_exec(
                    &inst.container_name,
                    &[
                        "psql",
                        "-U",
                        "postgres",
                        "-Atc",
                        &format!("CREATE USER \"{}\" WITH PASSWORD '{}'", req.name, req.password),
                    ],
                )
                .await?;
                if let Some(db) = &req.grant_db {
                    self.docker_exec(
                        &inst.container_name,
                        &[
                            "psql",
                            "-U",
                            "postgres",
                            "-Atc",
                            &format!(
                                "GRANT ALL PRIVILEGES ON DATABASE \"{}\" TO \"{}\"",
                                db, req.name
                            ),
                        ],
                    )
                    .await?;
                }
            }
            "redis" => {
                // ACL 用户：开启 + 密码 + 全键空间 + 全命令
                self.docker_exec(
                    &inst.container_name,
                    &redis_cli_args(
                        &pass,
                        &[
                            "ACL",
                            "SETUSER",
                            &req.name,
                            "on",
                            &format!(">{}", req.password),
                            "~*",
                            "&*",
                            "+@all",
                        ],
                    ),
                )
                .await?;
            }
            _ => return Err(AppError::BadRequest("该引擎暂不支持账号管理".into())),
        }
        Ok(())
    }

    /// MySQL 账号当前授权的库（解析 SHOW GRANTS）
    pub async fn account_grants(
        &self,
        container: &str,
        name: &str,
        host: Option<&str>,
    ) -> AppResult<Vec<String>> {
        let inst = self.find_instance(container).await?;
        if inst.engine != "mysql" {
            return Ok(vec![]);
        }
        let pass = inst.root_password.unwrap_or_default();
        let h = host.unwrap_or("%");
        let text = self
            .docker_exec(
                &inst.container_name,
                &[
                    "mysql",
                    "-uroot",
                    &format!("-p{pass}"),
                    "-N",
                    "-B",
                    "-e",
                    &format!("SHOW GRANTS FOR `{}`@`{}`", name, h),
                ],
            )
            .await?;
        Ok(parse_grant_lines(&text))
    }

    /// 修改账号：重置密码；mysql 可选同步授权库（diff GRANT/REVOKE）
    pub async fn update_account(
        &self,
        container: &str,
        name: &str,
        req: &DbAccountUpdateRequest,
    ) -> AppResult<()> {
        Self::validate_ident(name, "账号名")?;
        Self::validate_password(&req.password)?;
        let inst = self.find_instance(container).await?;
        let pass = inst.root_password.unwrap_or_default();
        match inst.engine.as_str() {
            "mysql" => {
                let h = req.host.clone().unwrap_or_else(|| "%".to_string());
                Self::validate_host(&h)?;
                self.docker_exec(
                    &inst.container_name,
                    &[
                        "mysql",
                        "-uroot",
                        &format!("-p{pass}"),
                        "-e",
                        &format!(
                            "ALTER USER `{}`@`{}` IDENTIFIED BY '{}'",
                            name, h, req.password
                        ),
                    ],
                )
                .await?;
                if let Some(want) = &req.grant_dbs {
                    for db in want {
                        Self::validate_ident(db, "数据库名")?;
                    }
                    let current = self.account_grants(container, name, Some(&h)).await?;
                    for db in want {
                        if !current.iter().any(|d| d == db) {
                            self.docker_exec(
                                &inst.container_name,
                                &[
                                    "mysql",
                                    "-uroot",
                                    &format!("-p{pass}"),
                                    "-e",
                                    &format!(
                                        "GRANT ALL PRIVILEGES ON `{}`.* TO `{}`@`{}`",
                                        db, name, h
                                    ),
                                ],
                            )
                            .await?;
                        }
                    }
                    for db in current {
                        if !want.iter().any(|d| *d == db) {
                            self.docker_exec(
                                &inst.container_name,
                                &[
                                    "mysql",
                                    "-uroot",
                                    &format!("-p{pass}"),
                                    "-e",
                                    &format!(
                                        "REVOKE ALL PRIVILEGES ON `{}`.* FROM `{}`@`{}`",
                                        db, name, h
                                    ),
                                ],
                            )
                            .await?;
                        }
                    }
                }
            }
            "postgres" => {
                self.docker_exec(
                    &inst.container_name,
                    &[
                        "psql",
                        "-U",
                        "postgres",
                        "-Atc",
                        &format!("ALTER ROLE \"{}\" WITH PASSWORD '{}'", name, req.password),
                    ],
                )
                .await?;
            }
            "redis" => {
                self.docker_exec(
                    &inst.container_name,
                    &redis_cli_args(
                        &pass,
                        &[
                            "ACL",
                            "SETUSER",
                            name,
                            "on",
                            &format!(">{}", req.password),
                            "~*",
                            "&*",
                            "+@all",
                        ],
                    ),
                )
                .await?;
            }
            _ => return Err(AppError::BadRequest("该引擎暂不支持账号管理".into())),
        }
        Ok(())
    }

    /// 删除账号
    pub async fn drop_account(&self, container: &str, name: &str, host: Option<&str>) -> AppResult<()> {
        Self::validate_ident(name, "账号名")?;
        let inst = self.find_instance(container).await?;
        let pass = inst.root_password.unwrap_or_default();
        match inst.engine.as_str() {
            "mysql" => {
                if name == "root" {
                    return Err(AppError::BadRequest("不允许删除 root 账号".into()));
                }
                let h = host.unwrap_or("%");
                Self::validate_host(h)?;
                self.docker_exec(
                    &inst.container_name,
                    &[
                        "mysql",
                        "-uroot",
                        &format!("-p{pass}"),
                        "-e",
                        &format!("DROP USER IF EXISTS `{}`@`{}`", name, h),
                    ],
                )
                .await?;
            }
            "postgres" => {
                if name == "postgres" {
                    return Err(AppError::BadRequest("不允许删除 postgres 账号".into()));
                }
                self.docker_exec(
                    &inst.container_name,
                    &[
                        "psql",
                        "-U",
                        "postgres",
                        "-Atc",
                        &format!("DROP ROLE IF EXISTS \"{}\"", name),
                    ],
                )
                .await?;
            }
            "redis" => {
                if name == "default" {
                    return Err(AppError::BadRequest("不允许删除 default 账号".into()));
                }
                self.docker_exec(
                    &inst.container_name,
                    &redis_cli_args(&pass, &["ACL", "DELUSER", name]),
                )
                .await?;
            }
            _ => return Err(AppError::BadRequest("该引擎暂不支持账号管理".into())),
        }
        Ok(())
    }

    async fn find_instance(&self, container_id: &str) -> AppResult<DbInstanceDto> {
        self.instances()
            .await?
            .into_iter()
            .find(|i| i.container_id == container_id || i.container_name == container_id)
            .ok_or_else(|| AppError::BadRequest("数据库实例不存在".into()))
    }

    /// 库列表 / keyspace
    pub async fn list_dbs(&self, container: &str) -> AppResult<Vec<DbInfoDto>> {
        let inst = self.find_instance(container).await?;
        let pass = inst.root_password.unwrap_or_default();
        match inst.engine.as_str() {
            "mysql" => {
                let text = self
                    .docker_exec(
                        &inst.container_name,
                        &["mysql", "-uroot", &format!("-p{pass}"), "-N", "-B", "-e", "SHOW DATABASES"],
                    )
                    .await?;
                Ok(text
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .map(|l| DbInfoDto {
                        system: matches!(l.as_str(), "information_schema" | "mysql" | "performance_schema" | "sys"),
                        name: l,
                        detail: None,
                    })
                    .collect())
            }
            "postgres" => {
                let text = self
                    .docker_exec(
                        &inst.container_name,
                        &["psql", "-U", "postgres", "-Atc", "SELECT datname FROM pg_database WHERE NOT datistemplate"],
                    )
                    .await?;
                Ok(text
                    .lines()
                    .map(|l| DbInfoDto {
                        name: l.trim().to_string(),
                        system: l.trim() == "postgres",
                        detail: None,
                    })
                    .filter(|d| !d.name.is_empty())
                    .collect())
            }
            "redis" => {
                let text = self
                    .docker_exec(
                        &inst.container_name,
                        &redis_cli_args(&pass, &["INFO", "keyspace"]),
                    )
                    .await?;
                let mut out = Vec::new();
                for line in text.lines() {
                    // 形如 db0:keys=3,expires=0,avg_ttl=0
                    if let Some(rest) = line.strip_prefix("db") {
                        let (idx, kv) = rest.split_once(':').unwrap_or((rest, ""));
                        let keys = kv
                            .split(',')
                            .find_map(|p| p.strip_prefix("keys="))
                            .unwrap_or("0");
                        out.push(DbInfoDto {
                            name: format!("db{idx}"),
                            system: false,
                            detail: Some(format!("{keys} keys")),
                        });
                    }
                }
                Ok(out)
            }
            _ => Err(AppError::BadRequest("该引擎暂不支持库管理".into())),
        }
    }

    /// 创建数据库（redis 不适用）
    pub async fn create_db(&self, container: &str, req: &crate::dto::DbCreateRequest) -> AppResult<()> {
        let name = &req.name;
        Self::validate_name(name)?;
        let inst = self.find_instance(container).await?;
        let pass = inst.root_password.unwrap_or_default();
        match inst.engine.as_str() {
            "mysql" => {
                let charset = req.charset.as_deref().unwrap_or("utf8mb4");
                let collation = req
                    .collation
                    .as_deref()
                    .unwrap_or("utf8mb4_unicode_ci");
                const CHARSETS: [&str; 10] = [
                    "utf8mb4", "utf8mb3", "latin1", "gbk", "gb18030", "ascii", "utf16", "utf16le",
                    "utf32", "binary",
                ];
                const COLLATIONS: [&str; 12] = [
                    "utf8mb4_unicode_ci", "utf8mb4_general_ci", "utf8mb4_0900_ai_ci",
                    "utf8mb4_bin", "utf8mb3_unicode_ci", "utf8mb3_general_ci",
                    "latin1_swedish_ci", "gbk_chinese_ci", "gb18030_chinese_ci",
                    "ascii_general_ci", "utf16_unicode_ci", "utf32_unicode_ci",
                ];
                if !CHARSETS.contains(&charset) {
                    return Err(AppError::BadRequest(format!("不支持的字符集: {charset}")));
                }
                if !COLLATIONS.contains(&collation) {
                    return Err(AppError::BadRequest(format!("不支持的排序规则: {collation}")));
                }
                self.docker_exec(
                    &inst.container_name,
                    &[
                        "mysql",
                        "-uroot",
                        &format!("-p{pass}"),
                        "-e",
                        &format!(
                            "CREATE DATABASE IF NOT EXISTS `{name}` CHARACTER SET {charset} COLLATE {collation}"
                        ),
                    ],
                )
                .await?;
            }
            "postgres" => {
                self.docker_exec(
                    &inst.container_name,
                    &["psql", "-U", "postgres", "-Atc", &format!("CREATE DATABASE \"{name}\"")],
                )
                .await?;
            }
            _ => return Err(AppError::BadRequest("该引擎不支持创建数据库".into())),
        }
        Ok(())
    }

    /// 删除数据库
    pub async fn drop_db(&self, container: &str, name: &str) -> AppResult<()> {
        Self::validate_name(name)?;
        let inst = self.find_instance(container).await?;
        let pass = inst.root_password.unwrap_or_default();
        match inst.engine.as_str() {
            "mysql" => {
                self.docker_exec(
                    &inst.container_name,
                    &["mysql", "-uroot", &format!("-p{pass}"), "-e", &format!("DROP DATABASE IF EXISTS `{name}`")],
                )
                .await?;
            }
            "postgres" => {
                self.docker_exec(
                    &inst.container_name,
                    &["psql", "-U", "postgres", "-Atc", &format!("DROP DATABASE IF EXISTS \"{name}\"")],
                )
                .await?;
            }
            _ => return Err(AppError::BadRequest("该引擎不支持删除数据库".into())),
        }
        Ok(())
    }

    /// 创建备份（mysql: mysqldump / postgres: pg_dumpall / redis: BGSAVE + docker cp rdb）
    pub async fn backup(&self, container: &str) -> AppResult<DbBackupDto> {
        let inst = self.find_instance(container).await?;
        let dir = self.backup_root(&inst.container_id);
        tokio::fs::create_dir_all(&dir).await?;
        let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
        let pass = inst.root_password.unwrap_or_default();
        match inst.engine.as_str() {
            "mysql" => {
                let dump = self
                    .docker_exec(
                        &inst.container_name,
                        &["mysqldump", "-uroot", &format!("-p{pass}"), "--all-databases", "--single-transaction"],
                    )
                    .await?;
                let file = dir.join(format!("{ts}.sql"));
                tokio::fs::write(&file, dump).await?;
                self.stat_backup(&file).await
            }
            "postgres" => {
                let dump = self
                    .docker_exec(&inst.container_name, &["pg_dumpall", "-U", "postgres"])
                    .await?;
                let file = dir.join(format!("{ts}.sql"));
                tokio::fs::write(&file, dump).await?;
                self.stat_backup(&file).await
            }
            "redis" => {
                self.docker_exec(&inst.container_name, &redis_cli_args(&pass, &["BGSAVE"]))
                    .await?;
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let file = dir.join(format!("{ts}.rdb"));
                let out = tokio::process::Command::new("docker")
                    .args([
                        "cp",
                        &format!("{}:/data/dump.rdb", inst.container_name),
                        file.to_string_lossy().as_ref(),
                    ])
                    .output()
                    .await
                    .map_err(|e| AppError::Internal(anyhow::anyhow!("docker cp 失败: {e}")))?;
                if !out.status.success() {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    return Err(AppError::BadRequest(if err.is_empty() {
                        "RDB 拷贝失败".into()
                    } else {
                        err
                    }));
                }
                self.stat_backup(&file).await
            }
            _ => Err(AppError::BadRequest("该引擎暂不支持备份".into())),
        }
    }

    async fn stat_backup(&self, file: &Path) -> AppResult<DbBackupDto> {
        let meta = tokio::fs::metadata(file).await?;
        Ok(DbBackupDto {
            name: file
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
            size: meta.len(),
            created_at: file
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
        })
    }

    /// 备份列表
    pub async fn list_backups(&self, container: &str) -> AppResult<Vec<DbBackupDto>> {
        let inst = self.find_instance(container).await?;
        let dir = self.backup_root(&inst.container_id);
        let mut out = Vec::new();
        let mut rd = match tokio::fs::read_dir(&dir).await {
            Ok(rd) => rd,
            Err(_) => return Ok(out),
        };
        while let Some(ent) = rd.next_entry().await? {
            let path = ent.path();
            if !path.is_file() {
                continue;
            }
            let meta = ent.metadata().await?;
            let name = ent.file_name().to_string_lossy().to_string();
            out.push(DbBackupDto {
                name: name.clone(),
                size: meta.len(),
                created_at: name,
            });
        }
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(out)
    }

    /// 备份文件路径（下载用，校验文件名防穿越）
    pub async fn backup_path(&self, container: &str, name: &str) -> AppResult<PathBuf> {
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
            || name.contains("..")
        {
            return Err(AppError::BadRequest("非法备份文件名".into()));
        }
        let inst = self.find_instance(container).await?;
        let file = self.backup_root(&inst.container_id).join(name);
        if !file.is_file() {
            return Err(AppError::BadRequest("备份文件不存在".into()));
        }
        Ok(file)
    }

    /// 从备份恢复（破坏性：覆盖当前数据）
    pub async fn restore(&self, container: &str, backup: &str) -> AppResult<()> {
        let path = self.backup_path(container, backup).await?;
        let inst = self.find_instance(container).await?;
        let pass = inst.root_password.unwrap_or_default();

        let clean_err = |text: &[u8]| -> String {
            String::from_utf8_lossy(text)
                .lines()
                .filter(|l| !l.contains("Using a password"))
                .collect::<Vec<_>>()
                .join("\n")
        };

        match inst.engine.as_str() {
            "mysql" => {
                let file = std::fs::File::open(&path)
                    .map_err(|e| AppError::BadRequest(format!("打开备份文件失败: {e}")))?;
                let out = tokio::process::Command::new("docker")
                    .args([
                        "exec",
                        "-i",
                        &inst.container_name,
                        "mysql",
                        "-uroot",
                        &format!("-p{pass}"),
                    ])
                    .stdin(std::process::Stdio::from(file))
                    .output()
                    .await
                    .map_err(|e| AppError::Internal(anyhow::anyhow!("docker exec 失败: {e}")))?;
                if !out.status.success() {
                    let err = clean_err(&out.stderr);
                    return Err(AppError::BadRequest(if err.is_empty() {
                        "恢复失败".into()
                    } else {
                        err
                    }));
                }
            }
            "postgres" => {
                let file = std::fs::File::open(&path)
                    .map_err(|e| AppError::BadRequest(format!("打开备份文件失败: {e}")))?;
                let out = tokio::process::Command::new("docker")
                    .args(["exec", "-i", &inst.container_name, "psql", "-U", "postgres"])
                    .stdin(std::process::Stdio::from(file))
                    .output()
                    .await
                    .map_err(|e| AppError::Internal(anyhow::anyhow!("docker exec 失败: {e}")))?;
                if !out.status.success() {
                    let err = clean_err(&out.stderr);
                    return Err(AppError::BadRequest(if err.is_empty() {
                        "恢复失败".into()
                    } else {
                        err
                    }));
                }
            }
            "redis" => {
                // 覆盖 dump.rdb 后重启容器加载
                let cp = tokio::process::Command::new("docker")
                    .args([
                        "cp",
                        path.to_string_lossy().as_ref(),
                        &format!("{}:/data/dump.rdb", inst.container_name),
                    ])
                    .output()
                    .await
                    .map_err(|e| AppError::Internal(anyhow::anyhow!("docker cp 失败: {e}")))?;
                if !cp.status.success() {
                    let err = clean_err(&cp.stderr);
                    return Err(AppError::BadRequest(if err.is_empty() {
                        "拷贝 RDB 失败".into()
                    } else {
                        err
                    }));
                }
                let rs = tokio::process::Command::new("docker")
                    .args(["restart", &inst.container_name])
                    .output()
                    .await
                    .map_err(|e| AppError::Internal(anyhow::anyhow!("重启容器失败: {e}")))?;
                if !rs.status.success() {
                    return Err(AppError::BadRequest("重启 Redis 容器失败".into()));
                }
            }
            _ => return Err(AppError::BadRequest("该引擎暂不支持恢复".into())),
        }
        Ok(())
    }
}
