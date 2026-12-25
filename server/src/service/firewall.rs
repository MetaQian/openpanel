use tokio::process::Command;

use crate::dto::{AddRuleRequest, DeleteRuleRequest, FirewallRule, FirewallStatus};
use crate::error::{AppError, AppResult};

/// 检测到的防火墙管理器
#[derive(Debug, PartialEq, Eq)]
pub enum Manager {
    Ufw,
    Firewalld,
    None,
}

struct CmdOutput {
    code: i32,
    stdout: String,
    stderr: String,
}

/// 检测防火墙管理器
pub async fn detect() -> Manager {
    if probe("ufw").await {
        Manager::Ufw
    } else if probe("firewall-cmd").await {
        Manager::Firewalld
    } else {
        Manager::None
    }
}

async fn probe(program: &str) -> bool {
    match Command::new(program).arg("--version").output().await {
        Ok(out) => out.status.success(),
        Err(_) => false,
    }
}

/// 执行防火墙命令（参数数组传参，不经 shell，杜绝注入）
async fn run(program: &str, args: &[&str]) -> AppResult<CmdOutput> {
    let out = Command::new(program)
        .args(args)
        .output()
        .await
        .map_err(|e| AppError::BadRequest(format!("执行 {program} 失败: {e}")))?;
    Ok(CmdOutput {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// 防火墙总览：管理器类型 + 开关状态 + 规则列表
pub async fn status() -> AppResult<FirewallStatus> {
    match detect().await {
        Manager::Ufw => {
            let out = run("ufw", &["status"]).await?;
            let active = out.stdout.lines().any(|l| l.trim() == "Status: active");
            let rules = if active {
                let numbered = run("ufw", &["status", "numbered"]).await?;
                parse_ufw_numbered(&numbered.stdout)
            } else {
                // inactive 时 ufw status 不列出规则，改读规则文件
                parse_ufw_user_rules(
                    &std::fs::read_to_string("/etc/ufw/user.rules").unwrap_or_default(),
                )
            };
            Ok(FirewallStatus {
                manager: "ufw".into(),
                active,
                rules,
            })
        }
        Manager::Firewalld => {
            let state = run("firewall-cmd", &["--state"]).await?;
            let active = state.stdout.trim() == "running";
            let ports = run("firewall-cmd", &["--list-ports"]).await?;
            let rules = ports
                .stdout
                .lines()
                .filter_map(|line| parse_port_proto(line.trim()).map(|(port, proto)| FirewallRule {
                    port,
                    proto,
                    action: "ALLOW".into(),
                    source: String::new(),
                    comment: String::new(),
                    index: None,
                }))
                .collect();
            Ok(FirewallStatus {
                manager: "firewalld".into(),
                active,
                rules,
            })
        }
        Manager::None => Ok(FirewallStatus {
            manager: String::new(),
            active: false,
            rules: vec![],
        }),
    }
}

/// 解析 `ufw status numbered` 输出
fn parse_ufw_numbered(text: &str) -> Vec<FirewallRule> {
    let mut rules = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix('[') else {
            continue;
        };
        let Some((index_part, body)) = rest.split_once(']') else {
            continue;
        };
        let Ok(index) = index_part.trim().parse::<u32>() else {
            continue;
        };
        let (before_comment, comment) = match body.split_once('#') {
            Some((b, c)) => (b.trim(), c.trim().to_string()),
            None => (body.trim(), String::new()),
        };
        let tokens: Vec<&str> = before_comment.split_whitespace().collect();
        if tokens.len() < 3 {
            continue;
        }
        let (port, proto) =
            parse_port_proto(tokens[0]).unwrap_or_else(|| (tokens[0].to_string(), String::new()));
        let action = normalize_action(tokens[1]);
        // tokens[2] 是方向（IN/OUT），其余为来源直到行尾
        let source = tokens[3..].join(" ");
        rules.push(FirewallRule {
            port,
            proto,
            action,
            source,
            comment,
            index: Some(index),
        });
    }
    rules
}

/// 解析 /etc/ufw/user.rules（iptables-save 风格）
fn parse_ufw_user_rules(text: &str) -> Vec<FirewallRule> {
    let mut rules = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("-A ufw-user-input") else {
            continue;
        };
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let get = |flag: &str| -> Option<String> {
            tokens
                .iter()
                .position(|t| *t == flag)
                .and_then(|i| tokens.get(i + 1))
                .map(|s| s.to_string())
        };
        let Some(dport) = get("--dport") else {
            continue;
        };
        let proto = get("-p").unwrap_or_else(|| "any".into());
        let source = get("-s").unwrap_or_default();
        let action = get("-j")
            .map(|j| normalize_action(&j))
            .unwrap_or_else(|| "ALLOW".into());
        rules.push(FirewallRule {
            port: dport,
            proto,
            action,
            source,
            comment: String::new(),
            index: None,
        });
    }
    rules
}

/// 解析 "8080/tcp" 形态
fn parse_port_proto(token: &str) -> Option<(String, String)> {
    let (port, proto) = token.split_once('/')?;
    if port.is_empty() || proto.is_empty() {
        return None;
    }
    Some((port.to_string(), proto.to_string()))
}

fn normalize_action(action: &str) -> String {
    match action.to_ascii_uppercase().as_str() {
        "ACCEPT" | "ALLOW" => "ALLOW".into(),
        "REJECT" | "DROP" | "DENY" => "DENY".into(),
        other => other.to_string(),
    }
}

/// 校验端口与协议
fn validate_port_proto(port: u32, proto: &str) -> AppResult<()> {
    if port == 0 || port > 65535 {
        return Err(AppError::BadRequest("端口范围应为 1-65535".into()));
    }
    if proto != "tcp" && proto != "udp" {
        return Err(AppError::BadRequest("协议仅支持 tcp 或 udp".into()));
    }
    Ok(())
}

/// 清洗注释：去掉引号与换行
fn sanitize_comment(comment: &str) -> String {
    comment
        .chars()
        .filter(|c| !matches!(c, '"' | '\'' | '\n' | '\r' | '\\'))
        .collect()
}

/// 添加放行规则
pub async fn add_rule(req: &AddRuleRequest) -> AppResult<()> {
    validate_port_proto(req.port, &req.proto)?;
    let manager = detect().await;
    let spec = format!("{}/{}", req.port, req.proto);
    match manager {
        Manager::Ufw => {
            let mut args: Vec<String> = vec!["allow".into(), spec];
            if let Some(comment) = req.comment.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
                args.push("comment".into());
                args.push(sanitize_comment(comment));
            }
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let out = run("ufw", &refs).await?;
            ensure_success(&out, "ufw")?;
        }
        Manager::Firewalld => {
            let out = run("firewall-cmd", &[&format!("--add-port={spec}")]).await?;
            ensure_success(&out, "firewall-cmd")?;
        }
        Manager::None => return Err(AppError::BadRequest("未检测到防火墙管理器".into())),
    }
    Ok(())
}

/// 删除规则：优先按 ufw 编号，否则按端口/协议
pub async fn remove_rule(req: &DeleteRuleRequest) -> AppResult<()> {
    let manager = detect().await;
    match manager {
        Manager::Ufw => {
            let args: Vec<String> = if let Some(index) = req.index {
                vec!["--force".into(), "delete".into(), index.to_string()]
            } else {
                let (port, proto) = rule_target(req)?;
                vec![
                    "--force".into(),
                    "delete".into(),
                    "allow".into(),
                    format!("{port}/{proto}"),
                ]
            };
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let out = run("ufw", &refs).await?;
            ensure_success(&out, "ufw")?;
        }
        Manager::Firewalld => {
            let (port, proto) = rule_target(req)?;
            let out = run("firewall-cmd", &[&format!("--remove-port={port}/{proto}")]).await?;
            ensure_success(&out, "firewall-cmd")?;
        }
        Manager::None => return Err(AppError::BadRequest("未检测到防火墙管理器".into())),
    }
    Ok(())
}

fn rule_target(req: &DeleteRuleRequest) -> AppResult<(u32, String)> {
    let port = req.port.ok_or_else(|| AppError::BadRequest("缺少 port 参数".into()))?;
    let proto = req.proto.clone().unwrap_or_else(|| "tcp".into());
    validate_port_proto(port, &proto)?;
    Ok((port, proto))
}

/// 开启 / 关闭防火墙。ufw 开启前先确保 22/tcp 放行，避免 SSH 自锁。
pub async fn set_active(active: bool) -> AppResult<()> {
    let manager = detect().await;
    match manager {
        Manager::Ufw => {
            if active {
                // 幂等放行 SSH，防止 enable 后失联
                let _ = run("ufw", &["allow", "22/tcp"]).await;
                let out = run("ufw", &["--force", "enable"]).await?;
                ensure_success(&out, "ufw")?;
            } else {
                let out = run("ufw", &["--force", "disable"]).await?;
                ensure_success(&out, "ufw")?;
            }
        }
        Manager::Firewalld => {
            let unit = if active { "start" } else { "stop" };
            let out = run("systemctl", &[unit, "firewalld"]).await?;
            ensure_success(&out, "systemctl")?;
        }
        Manager::None => return Err(AppError::BadRequest("未检测到防火墙管理器".into())),
    }
    Ok(())
}

fn ensure_success(out: &CmdOutput, program: &str) -> AppResult<()> {
    if out.code == 0 {
        Ok(())
    } else {
        let detail = if out.stderr.trim().is_empty() {
            &out.stdout
        } else {
            &out.stderr
        };
        Err(AppError::BadRequest(format!(
            "{program} 执行失败: {}",
            detail.trim()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_numbered_output() {
        let text = "Status: active\n\n-- Rules --\n\nTo action with ufw delete, use the index numbers given below:\n\n[ 1] 22/tcp  ALLOW IN  Anywhere\n[ 2] 80/tcp  ALLOW IN  Anywhere  # web\n[ 3] 8081/tcp  DENY  IN  10.0.0.0/8\n[ 4] 5353/udp  ALLOW IN  192.168.1.0/24  # mDNS\n";
        let rules = parse_ufw_numbered(text);
        assert_eq!(rules.len(), 4);
        assert_eq!(rules[0].port, "22");
        assert_eq!(rules[0].proto, "tcp");
        assert_eq!(rules[0].action, "ALLOW");
        assert_eq!(rules[0].source, "Anywhere");
        assert_eq!(rules[0].index, Some(1));
        assert_eq!(rules[1].comment, "web");
        assert_eq!(rules[2].action, "DENY");
        assert_eq!(rules[2].source, "10.0.0.0/8");
        assert_eq!(rules[3].proto, "udp");
        assert_eq!(rules[3].comment, "mDNS");
    }

    #[test]
    fn parse_user_rules_file() {
        let text = "*filter\n:ufw-user-input - [0:0]\n-A ufw-user-input -p tcp --dport 8080 -j ACCEPT\n-A ufw-user-input -p udp --dport 5353 -j ACCEPT\n-A ufw-user-input -p tcp -s 192.168.1.0/24 --dport 22 -j ACCEPT\n-A ufw-user-input -p tcp --dport 4444 -j DROP\nCOMMIT\n";
        let rules = parse_ufw_user_rules(text);
        assert_eq!(rules.len(), 4);
        assert_eq!(rules[0].port, "8080");
        assert_eq!(rules[0].action, "ALLOW");
        assert_eq!(rules[1].proto, "udp");
        assert_eq!(rules[2].source, "192.168.1.0/24");
        assert_eq!(rules[3].action, "DENY");
    }

    #[test]
    fn ignores_non_rule_lines() {
        assert!(parse_ufw_numbered("Status: inactive\n").is_empty());
        assert!(parse_ufw_user_rules("COMMIT\n").is_empty());
    }

    #[test]
    fn validates_port_and_proto() {
        assert!(validate_port_proto(0, "tcp").is_err());
        assert!(validate_port_proto(65536, "tcp").is_err());
        assert!(validate_port_proto(80, "icmp").is_err());
        assert!(validate_port_proto(80, "tcp").is_ok());
    }
}
