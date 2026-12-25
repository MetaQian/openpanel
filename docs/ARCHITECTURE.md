# OpenPanel 架构设计

## 1. 总体架构

```
┌─────────────────────────────────────────────────────┐
│                    浏览器 (React + antd)             │
└──────────────────────┬──────────────────────────────┘
                       │ HTTP /api/v1/* (JWT Bearer)
┌──────────────────────▼──────────────────────────────┐
│                openpanel-server (Rust/Axum)          │
│  ┌─────────┐  ┌──────────┐  ┌──────────────────┐    │
│  │ api 层  │→│ service 层 │→│ db 层 (SQLx)      │    │
│  │ 路由/DTO │  │ 业务逻辑   │  │ SQLite + 迁移     │    │
│  └─────────┘  └──────────┘  └──────────────────┘    │
│       │            │                                 │
│       │       ┌────▼─────────────┐                   │
│       │       │ 系统能力采集        │                   │
│       │       │ sysinfo / 命令执行  │                   │
│       │       │ Docker(bollard)    │ Phase 2          │
│       │       └───────────────────┘                  │
│  静态资源托管: web/dist (SPA fallback)                 │
└─────────────────────────────────────────────────────┘
```

单二进制部署：后端进程同时提供 API 与前端静态资源，无额外依赖（SQLite 内嵌）。

## 2. 技术选型

| 领域 | 选型 | 理由 |
| --- | --- | --- |
| Web 框架 | axum 0.8 | tokio 生态标准，类型安全的路由与提取器 |
| 异步运行时 | tokio | 生态事实标准 |
| 数据库 | SQLite (sqlx 0.9) | 面板场景写入少、部署零依赖；预留 sqlx 多数据库能力 |
| 密码哈希 | argon2 (Argon2id) | 抗 GPU 破解的行业标准 |
| 会话 | JWT (HS256, jsonwebtoken) | 无状态，后续可加黑名单/刷新令牌 |
| 系统信息 | sysinfo 0.40 | CPU/内存/磁盘/网络采集，跨平台 |
| 容器管理 | bollard（Phase 2） | Rust 原生 Docker API 客户端 |
| 前端框架 | React 19 + TypeScript | 生态成熟，团队熟悉 |
| UI | Ant Design 6 | 用户指定；企业级中后台组件齐全 |
| 构建 | Vite 8 | 快速 HMR 与构建 |
| 状态管理 | Zustand | 轻量，适合面板场景 |

## 3. 后端分层

```
src/
├── main.rs          # 启动：配置 → 数据库 → 状态 → 监控任务 → 路由 → 监听
├── config.rs        # 配置加载（文件 + 环境变量），密钥生成与持久化
├── state.rs         # AppState：配置、DB 连接池、JWT 密钥、监控服务
├── error.rs         # AppError 统一错误 → HTTP 状态码 + {code, message}
├── db/              # 连接池初始化 + sqlx migrate
├── dto/             # 请求/响应结构（camelCase 序列化）
├── middleware/      # AuthUser 提取器（JWT 校验）
├── service/         # 业务逻辑
│   ├── auth.rs      # 用户、密码哈希、JWT 签发/校验
│   └── monitor.rs   # 后台采集任务：每 5s 生成系统概览快照
└── api/             # 路由注册 + 处理器（薄层，只做参数校验与编排）
```

约定：

- 处理器不直接写 SQL，一律经过 service 层。
- DTO 使用 `#[serde(rename_all = "camelCase")]`，与前端 TS 类型一一对应。
- 错误统一为 `{ "code": <int>, "message": "<中文描述>" }`；HTTP 状态码语义化
  （401 未认证、403 无权限、400 参数错误、500 内部错误）。
- 内部错误详情只写日志（tracing），不返回给客户端。

## 4. 认证设计

1. 首次启动无用户时，`GET /api/v1/auth/status` 返回 `needSetup: true`，
   前端展示初始化表单；`POST /api/v1/auth/setup` 创建首个 admin 并直接签发令牌。
2. 登录 `POST /api/v1/auth/login`：argon2 校验密码 → 签发 JWT（HS256，默认 24h）。
3. 受保护接口通过 `AuthUser` 提取器校验 `Authorization: Bearer <token>`。
4. JWT 密钥：配置指定优先，否则启动时生成 32 字节随机密钥持久化到
   `{data_dir}/secret.key`（0600 权限）。

后续增强：登录失败限流、会话黑名单（登出即失效）、2FA、安全入口（entrance）。

## 5. 监控采集设计

- 后台 tokio 任务每 5s 采集一次（`sysinfo`），生成 `Overview` 快照写入
  `Arc<RwLock<Overview>>`；API 只读快照，避免请求触发昂贵的系统调用。
- CPU 使用率基于两次采样差值，启动时预热一次（间隔 500ms 双采样）。
- Phase 1 增加历史数据表（按分钟聚合，保留可配置），支撑趋势图。

## 6. API 规范

- 前缀 `/api/v1`，REST 风格；资源名用复数名词（Phase 1 起严格执行）。
- 分页参数：`page`（从 1 起）、`pageSize`；响应 `{ items, total, page, pageSize }`。
- 写操作幂等性：创建类接口以业务唯一键判重。
- 健康检查：`GET /api/v1/health`（无需认证）。

## 7. 前端结构

```
web/src/
├── main.tsx         # 入口：ConfigProvider(zhCN) + Router
├── App.tsx          # 路由表：/login、/（需认证）+ 布局、其余占位页
├── api/             # fetch 封装（统一错误处理/401 跳转）+ 各模块 API
├── stores/          # zustand：auth（token/user 持久化到 localStorage）
├── layouts/         # BasicLayout：Sider 菜单 + Header 用户区 + Content
├── pages/           # login / dashboard / placeholder / not-found
├── config/          # menu.tsx 菜单树、pages.ts 页面元信息
└── utils/           # 格式化等工具
```

约定：

- 未实现模块统一路由到占位页（`pageMeta` 元信息驱动），保证导航完整、
  随开发推进逐页替换为真实页面。
- API 类型定义集中在 `api/types.ts`，与后端 DTO 保持同步（后续可引入
  openapi-typescript 自动生成）。

## 8. 配置

优先级：环境变量 > 配置文件（`./openpanel.toml` 或 `~/.openpanel/openpanel.toml`）> 默认值。

| 键 | 环境变量 | 默认值 | 说明 |
| --- | --- | --- | --- |
| host | OPENPANEL_HOST | 0.0.0.0 | 监听地址 |
| port | OPENPANEL_PORT | 8090 | 监听端口 |
| data_dir | OPENPANEL_DATA_DIR | ~/.openpanel | 数据目录 |
| static_dir | OPENPANEL_STATIC_DIR | ./web/dist（存在时） | 前端静态资源 |
| session_ttl_hours | - | 24 | 会话有效期 |
| jwt_secret | - | 自动生成 | 签名密钥 |
