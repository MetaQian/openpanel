-- 模型账号 + 智能体（容器化智能体应用管理，首批模板 OpenClaw）
CREATE TABLE IF NOT EXISTS model_accounts (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL UNIQUE,
    provider   TEXT NOT NULL DEFAULT 'openai',
    base_url   TEXT NOT NULL,
    api_key    TEXT NOT NULL,
    models     TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS agents (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    name             TEXT NOT NULL UNIQUE,
    template         TEXT NOT NULL DEFAULT 'openclaw',
    version          TEXT NOT NULL DEFAULT 'latest',
    webui_port       INTEGER NOT NULL,
    gateway_token    TEXT NOT NULL,
    allow_addresses  TEXT NOT NULL DEFAULT '[]',
    model_account_id INTEGER,
    model            TEXT NOT NULL DEFAULT '',
    backup_model     TEXT NOT NULL DEFAULT '',
    applied_allowlist TEXT NOT NULL DEFAULT '[]',
    created_at       TEXT NOT NULL DEFAULT (datetime('now'))
);
