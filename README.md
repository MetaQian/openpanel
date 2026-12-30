# OpenPanel

OpenPanel 是一个开源的 Linux 服务器运维管理面板，提供网站、数据库、容器、计划任务、文件等一体化管理能力，数据完全自主可控、可任意部署。

> 项目仍在快速迭代，API 与功能会持续演进；路线图见 [docs/ROADMAP.md](docs/ROADMAP.md)。

## 技术栈

- **后端**：Rust + [Axum](https://github.com/tokio-rs/axum) + [SQLx](https://github.com/launchbadge/sqlx)（SQLite）
- **前端**：React 19 + TypeScript + [Ant Design 6](https://ant.design/) + Vite
- **部署**：单二进制 + 静态资源，systemd 托管

## 功能一览

| 模块 | 状态 |
| --- | --- |
| 面板初始化 / 登录认证（JWT）/ 多用户与角色 / 改密码 | ✅ 已实现 |
| 首页概览（CPU / 内存 / 磁盘 / 网络 / 运行时间）与监控历史曲线 | ✅ 已实现 |
| 主机：文件管理 / 进程 / 监听端口 / 操作日志 | ✅ 已实现 |
| 主机：防火墙（ufw/firewalld）/ 网络 / 磁盘 / SSH / 系统信息 | ✅ 已实现 |
| 主机：系统设置（DNS / Swap / 时间与 NTP） | ✅ 已实现 |
| 文件：压缩解压 / 回收站 | ✅ 已实现 |
| 容器：概览 / 容器 / 镜像 / 存储卷 / 网络 / Web 终端 | ✅ 已实现 |
| 容器：Compose 编排（编辑 / 校验 / .env 管理 / 来源区分） | ✅ 已实现 |
| 容器：守护进程配置（daemon.json 可视化编辑） | ✅ 已实现 |
| 容器：镜像仓库凭证 | 🚧 进行中 |
| 网站：静态站 / 反向代理 / Nginx 配置管理 / 绑定运行环境 | ✅ 已实现 |
| 网站：SSL 证书（ACME HTTP-01 / DNS-01、自动续期、证书中心） | ✅ 已实现 |
| 网站：运行环境（Node / Python / Java / Go 容器、npm 模块、进程守护） | ✅ 已实现 |
| 网站：子网站 | 🚧 进行中 |
| 数据库：MySQL / PostgreSQL / Redis（实例发现、库与账号管理、备份与恢复） | ✅ 已实现 |
| 数据库：MongoDB | 🚧 仅实例发现 |
| 应用商店：线上仓库同步 / 分类 / 搜索 / 安装与卸载 | ✅ 已实现 |
| 计划任务 / 日志 | ✅ 已实现 |
| 工具箱：缓存清理 / Hosts / Fail2ban | ✅ 已实现 |
| 快照备份：创建 / 恢复（暂存 + 重启应用）/ 下载 / 删除 | ✅ 已实现 |
| 面板自更新：周期检查 / 本地 changelog / 红点提示 / 一键更新 | ✅ 已实现 |

架构设计见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

## 快速开始（本地开发）

环境要求：Rust ≥ 1.85，Node.js ≥ 20。

```bash
# 1. 启动后端（默认监听 0.0.0.0:8090，数据目录 ~/.openpanel）
make dev-server

# 2. 启动前端（默认 http://localhost:5173，/api 自动代理到后端）
make dev-web
```

首次访问前端会自动进入「初始化」流程：创建管理员账号后即可登录。

## 部署

### 线上应用仓库

应用商店的应用信息来自线上软件仓库，源码见
[openpanel-apps-registry](https://github.com/MetaQian/openpanel-apps-registry)；
部署后可在「面板设置 → 线上应用仓库」填写自己的仓库地址。

- 仓库地址可在「设置 → 线上应用仓库」修改（DB 持久化，改完即生效），
  留空则仅使用内置模板；也可用环境变量 `OPENPANEL_APPS_REGISTRY` 指定默认值
- 同步时机：打开商店页、每 10 分钟周期同步；线上仓库不可用时自动回落
  已同步数据 / 内置模板，面板不受影响

### 一键部署（推荐）

目标机器只需 systemd 和外网。脚本会：检测发行版/架构 → 缺 Docker 与 nginx 自动安装 →
从 GitHub Releases 下载对应架构的 musl 静态二进制 + 前端产物（断点续传，直连失败
自动回退 DoH 解析，也可用 `OPENPANEL_MIRROR` 镜像）→ 安装 systemd 服务并启动。
已有数据目录（`/opt/openpanel/data`）不会被触碰，可重复执行升级。

```bash
# 公开仓库直接执行；私有仓库需先 export GITHUB_TOKEN
export GITHUB_TOKEN=ghp_xxx   # 私有仓库必填，公开仓库不需要
curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
  https://raw.githubusercontent.com/MetaQian/openpanel/main/deploy/install.sh | bash
```

可覆盖的环境变量：

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `OPENPANEL_VERSION` | `v0.2.3` | 发布的 Release 版本 |
| `OPENPANEL_INSTALL_DIR` | `/opt/openpanel` | 安装目录 |
| `OPENPANEL_REPO` | `MetaQian/openpanel` | 仓库（fork 时可改） |
| `GITHUB_TOKEN` | 空 | 私有仓库认证 |
| `OPENPANEL_LOCAL_TARBALL` | 空 | 离线安装包路径（跳过下载） |
| `OPENPANEL_MIRROR` | 空 | 下载镜像地址（GitHub 不可达时的回退源） |
| `OPENPANEL_ACME_STAGING` | `0` | 证书签发使用 Let's Encrypt Staging 环境（测试用） |

国内网络直连 GitHub 慢时：设置 `http_proxy`/`https_proxy`，或先从别处下载
`openpanel-v0.1.0-linux-<arch>.tar.gz` 再用 `OPENPANEL_LOCAL_TARBALL=/path/to/包 bash install.sh` 安装。

### 面板自更新

- 后台每 6 小时（启动时亦检查一次）自动检查 GitHub Releases；发现新版本后将分类
  changelog（新增 / 修改 / 修复 / 其他）**持久化到本地**
- 顶栏版本号出现红点提示；「更新详情」页展示 changelog 与版本信息（读本地，查看不联网）
- 点击「确认更新」后才联网拉取材料：下载支持断点续传与 DoH 回退，替换二进制与前端
  目录后自动重启面板生效
- 注意：更新只前进——数据库迁移随新版本递增应用，**不支持降级安装**

### 已适配的操作系统与架构

| 发行版 | 版本 | 架构 | 状态 |
| --- | --- | --- | --- |
| Ubuntu | 20.04 / 22.04 / 24.04 | x86_64 | ✅ 24.04 实测通过 |
| Ubuntu / Debian | 20.04+ / 11+ | aarch64 | 已提供包，待实机验证 |
| Debian | 11 / 12 | x86_64 | 支持 |
| Rocky / Alma / CentOS | 8+ | x86_64 / aarch64 | 支持 |
| Fedora | 近期版本 | x86_64 | 支持 |

要求：带 systemd 的发行版；Docker（缺失时脚本用官方源自动安装）；
目标机**不需要** Rust / Node 环境。默认端口 `8090`，首次访问进入初始化向导。

### 源码部署（开发用）

```bash
make build                          # 构建前端 dist + 后端 release 二进制
./deploy/deploy-bin.sh              # 交叉编译 musl 静态二进制并推送到目标机
OPENPANEL_TARGET=user@host ./deploy/deploy-bin.sh   # 指定目标机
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

本项目基于 [GNU GPL v3.0](LICENSE) 开源。

## 发布说明格式

Release 说明按 `docs/release-template.md` 的分类书写（新增 / 修改 / 修复 / 其他）；
面板内置的自更新页会解析这些分节并分类展示 changelog。
