-- 运行环境容器初始化失败原因（UI 透出，成功时清空）
ALTER TABLE runtime_envs ADD COLUMN last_error TEXT NOT NULL DEFAULT '';
