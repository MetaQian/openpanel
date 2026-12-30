-- 运行环境：容器化应用运行时（Node/Python/Java/Go）
CREATE TABLE IF NOT EXISTS runtime_envs (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    name           TEXT NOT NULL UNIQUE,
    type           TEXT NOT NULL,
    version        TEXT NOT NULL DEFAULT '',
    image          TEXT NOT NULL,
    source_dir     TEXT NOT NULL,
    run_cmd        TEXT NOT NULL,
    port           INTEGER NOT NULL,
    env            TEXT NOT NULL DEFAULT '[]',
    mount_dirs     TEXT NOT NULL DEFAULT '[]',
    restart_policy TEXT NOT NULL DEFAULT 'unless-stopped',
    container_name TEXT NOT NULL,
    created_at     TEXT NOT NULL DEFAULT (datetime('now'))
);
