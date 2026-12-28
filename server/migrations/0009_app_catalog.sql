-- 线上软件仓库同步缓存：商店读取本地持久化副本
CREATE TABLE IF NOT EXISTS apps_remote (
    key         TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    category    TEXT NOT NULL DEFAULT '',
    params      TEXT NOT NULL DEFAULT '[]',
    versions    TEXT NOT NULL DEFAULT '[]',
    compose     TEXT NOT NULL DEFAULT '',
    synced_at   TEXT NOT NULL DEFAULT (datetime('now'))
);
