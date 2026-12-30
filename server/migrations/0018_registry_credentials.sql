-- 镜像仓库凭证：保存后同步写入 ~/.docker/config.json，docker CLI 拉取自动使用
CREATE TABLE IF NOT EXISTS registry_credentials (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    registry   TEXT NOT NULL UNIQUE,
    username   TEXT NOT NULL,
    password   TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
