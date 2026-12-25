CREATE TABLE IF NOT EXISTS websites (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL UNIQUE,
    domain     TEXT NOT NULL,
    kind       TEXT NOT NULL,
    root       TEXT NOT NULL DEFAULT '',
    proxy_pass TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
