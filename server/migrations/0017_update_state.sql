-- 更新检查状态本地持久化（单行）：后台周期检查后写入，UI 读取展示
CREATE TABLE IF NOT EXISTS update_state (
    id             INTEGER PRIMARY KEY CHECK (id = 1),
    latest_version TEXT NOT NULL DEFAULT '',
    available      INTEGER NOT NULL DEFAULT 0,
    changelog      TEXT NOT NULL DEFAULT '',
    url            TEXT NOT NULL DEFAULT '',
    published_at   TEXT NOT NULL DEFAULT '',
    checked_at     TEXT NOT NULL DEFAULT (datetime('now'))
);
