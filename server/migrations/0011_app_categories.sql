-- 应用商店分类列表：与线上仓库同步后持久化，sort 即导航栏顺序
CREATE TABLE IF NOT EXISTS app_categories (
    name       TEXT PRIMARY KEY,
    sort       INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
