# OpenPanel 部署

## 一键部署（推荐）

```bash
# 默认部署到 root@192.168.1.103
./deploy/deploy.sh

# 指定其他服务器
OPENPANEL_TARGET=user@192.168.1.103 ./deploy/deploy.sh
```

脚本会：

1. 用 rsync 把 `server/`、`web/`、`deploy/` 同步到目标服务器 `/opt/openpanel`
2. 在目标服务器上构建前端（npm）与后端（cargo release）
3. 安装 systemd 服务 `openpanel` 并重启

### 目标服务器要求

- Linux（systemd）
- Rust 工具链：`curl https://sh.rustup.rs -sSf | sh`
- Node.js ≥ 20
- rsync、openssh-client

### 默认配置

| 项 | 值 |
| --- | --- |
| 监听 | 0.0.0.0:8090 |
| 数据目录 | /opt/openpanel/data |
| 静态资源 | /opt/openpanel/web/dist |
| 服务名 | openpanel |

可通过环境变量覆盖：`OPENPANEL_HOST`、`OPENPANEL_PORT`、`OPENPANEL_DATA_DIR`、`OPENPANEL_STATIC_DIR`（修改 `/opt/openpanel/deploy/openpanel.service` 后 `systemctl daemon-reload && systemctl restart openpanel`）。

## 手动部署

```bash
# 本机构建
make build

# 上传产物（示例）
scp server/target/release/openpanel-server user@host:/opt/openpanel/server/
scp -r web/dist user@host:/opt/openpanel/web/

# 目标机运行
OPENPANEL_STATIC_DIR=/opt/openpanel/web/dist /opt/openpanel/server/openpanel-server
```

## 离线/交叉编译（备选）

目标服务器无法安装工具链时，可在本机交叉编译后仅上传二进制：

```bash
# 安装 zig 作为交叉链接器
brew install zig cargo-zigbuild
cargo zigbuild --release --target x86_64-unknown-linux-gnu --manifest-path server/Cargo.toml
```
