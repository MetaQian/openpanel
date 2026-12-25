CREATE TABLE IF NOT EXISTS app_installs (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    app_key    TEXT NOT NULL,
    name       TEXT NOT NULL UNIQUE,
    params     TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
