-- 网站绑定运行环境（反代到其 127.0.0.1 端口）
ALTER TABLE websites ADD COLUMN runtime_id INTEGER;
