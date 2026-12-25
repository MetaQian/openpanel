# OpenPanel 路线图

> 状态标记：✅ 已完成 / 🚧 进行中 / ⬜ 计划中

## Phase 0：项目骨架（当前）

- ✅ Monorepo 结构（server + web + deploy + docs）
- ✅ Rust 后端：Axum + SQLx/SQLite + 迁移体系
- ✅ 认证：首次初始化、登录、JWT 会话、argon2 密码存储
- ✅ 首页概览 API：CPU/内存/磁盘/网络/运行时间（后台 5s 采集）
- ✅ React + antd 前端：登录/初始化页、主布局（完整导航树）、首页仪表盘
- ✅ 部署脚本：rsync 同步 + 服务器构建 + systemd 服务
- ⬜ 部署验证到 192.168.1.103（等待 SSH 免密配置）

## Phase 1：主机管理

- ✅ 监控历史：10s 采样入库 + 按时间桶聚合的趋势图（CPU/内存/负载/网络/磁盘，1h/6h/24h/7d）
- ✅ 文件管理：目录浏览（面包屑/搜索/分页）、上传/下载（目录自动 tar.gz）、在线编辑、
  新建/重命名/删除、权限修改；关键目录保护与路径穿越防护
- ⬜ 文件管理增强：压缩解压、回收站、批量操作增强
- ⬜ 进程管理：进程列表（搜索/排序）、结束进程、网络连接与端口
- ⬜ 系统信息增强：CPU 型号/频率、主机名修改、时间与时区
- ⬜ 防火墙：ufw/firewalld 适配、端口规则 CRUD、端口转发
- ⬜ 操作日志中间件（写 operation_logs 表）+ 日志查询页

## Phase 2：容器管理

- ⬜ bollard 集成：Docker 守护进程连接与状态检测
- ⬜ 容器：列表/启停/重启/删除、日志、终端（exec）、资源统计
- ⬜ 镜像：列表、拉取、构建、导入导出、删除
- ⬜ 存储卷、网络、Compose 编排（up/down/状态）
- ⬜ 镜像仓库（registry）凭证管理、镜像加速配置

## Phase 3：网站管理

- ⬜ Nginx/OpenResty 集成：安装检测、配置生成与重载
- ⬜ 网站 CRUD：静态站点、反向代理、子网站、TCP/UDP 代理
- ⬜ 网站配置：域名、HTTPS、伪静态、访问限制、默认站点
- ⬜ SSL 证书：上传、Let's Encrypt/ACME 申请（HTTP/DNS 验证）、自动续签
- ⬜ 运行环境：PHP/Node/Go/Python/Java（Phase 3 后期或拆分）

## Phase 4：数据库与应用商店

- ⬜ 数据库管理：MySQL/PostgreSQL/Redis/MongoDB 本地实例（状态、密码、备份）
- ⬜ 远程数据库添加与同步
- ⬜ 应用商店：Compose 模板仓库（本地 YAML 目录）、一键安装/卸载/启停
- ⬜ 应用参数表单（env  schema 驱动）、已安装应用管理

## Phase 5：自动化与安全增强

- ⬜ 计划任务：CRON 表达式、shell/备份/日志切割任务、执行历史
- ⬜ Web 终端：WebSocket + xterm.js（本地/远程 SSH）
- ⬜ 安全：登录限流、2FA、安全入口、会话管理、API Key
- ⬜ 面板设置：基本信息修改密码、关于页、备份面板数据
- ⬜ 国际化（i18n：zh/en）

## 长期方向（不对齐 1Panel 专业版）

- 多节点管理（agent 架构）
- WAF、网站防篡改等高级安全能力
- 插件机制
