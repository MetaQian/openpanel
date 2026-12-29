-- SSL 证书 ACME 自动化字段（source=acme 时生效）
ALTER TABLE nginx_certs ADD COLUMN source TEXT NOT NULL DEFAULT 'manual';
ALTER TABLE nginx_certs ADD COLUMN domains TEXT NOT NULL DEFAULT '[]';
ALTER TABLE nginx_certs ADD COLUMN issuer TEXT NOT NULL DEFAULT '';
ALTER TABLE nginx_certs ADD COLUMN not_before TEXT NOT NULL DEFAULT '';
ALTER TABLE nginx_certs ADD COLUMN not_after TEXT NOT NULL DEFAULT '';
ALTER TABLE nginx_certs ADD COLUMN challenge TEXT NOT NULL DEFAULT '';
ALTER TABLE nginx_certs ADD COLUMN last_renewed_at TEXT NOT NULL DEFAULT '';
