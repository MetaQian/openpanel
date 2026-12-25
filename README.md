# OpenPanel

OpenPanel 是一个开源的 Linux 服务器运维管理面板，目标是对标 [1Panel](https://github.com/1Panel-dev/1Panel)，提供完全开放的网站、数据库、容器、计划任务等一体化管理能力。

> 本项目处于早期开发阶段（Phase 0），API 与功能会持续演进。

## 技术栈

- **后端**：Rust + [Axum](https://github.com/tokio-rs/axum) + [SQLx](https://github.com/launchbadge/sqlx)（SQLite）
- **前端**：React 19 + TypeScript + [Ant Design 6](https://ant.design/) + Vite
- **部署**：单二进制 + 静态资源，systemd 托管

## 功能规划

| 模块 | 状态 |
| --- | --- |
| 面板初始化 / 登录认证（JWT） | ✅ 已实现 |
| 首页概览（CPU / 内存 / 磁盘 / 网络 / 运行时间） | ✅ 已实现 |
| 主机：监控历史曲线、文件管理 | ✅ 已实现 |
| 主机：进程管理、监听端口、操作日志 | ✅ 已实现 |
| 主机：防火墙（ufw/firewalld） | ✅ 已实现 |
| 主机：网络 / 磁盘 / SSH 管理、系统信息设置 | ✅ 已实现 |
| 容器：容器 / 镜像 / 存储卷 / 网络 / 依赖安装引导 | ✅ 已实现 |
| 容器：Compose 编排 | ✅ 已实现 |
| 容器：控制台（Web 终端） | ✅ 已实现 |
| 容器：镜像仓库凭证 | 🚧 Phase 2 |
| 文件：压缩解压 / 回收站 | ✅ 已实现 |
| 网站：静态站 / 反向代理（Nginx 配置管理） | ✅ 已实现 |
| 网站：SSL 证书 / 运行环境 / 子网站 | 🚧 Phase 3 |
| 数据库：MySQL / PostgreSQL / Redis / MongoDB | 🚧 Phase 4 |
| 应用商店（Compose 应用） | 🚧 Phase 4 |
| 计划任务、日志审计、工具箱、Web 终端 | 🚧 Phase 5 |

详细路线图见 [docs/ROADMAP.md](docs/ROADMAP.md)，架构设计见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

## 快速开始（本地开发）

环境要求：Rust ≥ 1.85，Node.js ≥ 20。

```bash
# 1. 启动后端（默认监听 0.0.0.0:8090，数据目录 ~/.openpanel）
make dev-server

# 2. 启动前端（默认 http://localhost:5173，/api 自动代理到后端）
make dev-web
```

首次访问前端会自动进入「初始化」流程：创建管理员账号后即可登录。

## 生产构建与部署

```bash
make build          # 构建前端 dist + 后端 release 二进制
./deploy/deploy.sh  # 同步到目标服务器并构建、注册 systemd 服务
```

部署脚本默认目标为 `root@192.168.1.103`，可通过环境变量覆盖：

```bash
OPENPANEL_TARGET=user@host ./deploy/deploy.sh
```

详见 [deploy/README.md](deploy/README.md)。

## 目录结构

```
.
├── server/          # Rust 后端（Axum + SQLx/SQLite）
│   ├── migrations/  # 数据库迁移
│   └── src/
│       ├── api/         # HTTP 路由与处理器
│       ├── middleware/  # 认证等中间件
│       ├── service/     # 业务逻辑（认证、监控采集等）
│       ├── dto/         # 请求/响应数据结构
│       └── db/          # 数据库连接与迁移
├── web/             # React + Ant Design 前端
│   └── src/
│       ├── api/         # 接口封装
│       ├── layouts/     # 布局（侧边栏/顶栏）
│       ├── pages/       # 页面
│       ├── stores/      # Zustand 状态
│       └── config/      # 菜单与页面元信息
├── deploy/          # 部署脚本与 systemd 配置
└── docs/            # 架构与路线图
```

## 许可证

待定（候选：GPL-3.0 / Apache-2.0），详见项目讨论。
