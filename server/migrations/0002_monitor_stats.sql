-- 系统监控采样（10s 粒度，按保留天数清理）
CREATE TABLE IF NOT EXISTS system_stats (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts          INTEGER NOT NULL,
    cpu         REAL    NOT NULL,
    mem_used    INTEGER NOT NULL,
    mem_total   INTEGER NOT NULL,
    swap_used   INTEGER NOT NULL,
    load1       REAL    NOT NULL DEFAULT 0,
    load5       REAL    NOT NULL DEFAULT 0,
    load15      REAL    NOT NULL DEFAULT 0,
    net_rx_rate REAL    NOT NULL DEFAULT 0,
    net_tx_rate REAL    NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_system_stats_ts ON system_stats (ts);

-- 磁盘分区采样
CREATE TABLE IF NOT EXISTS disk_stats (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    ts    INTEGER NOT NULL,
    mount TEXT    NOT NULL,
    used  INTEGER NOT NULL,
    total INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_disk_stats_ts ON disk_stats (ts);
