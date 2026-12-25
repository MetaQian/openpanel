#!/usr/bin/env bash
# OpenPanel 产物部署脚本（交叉编译模式）。
#
# 适用场景：目标服务器没有 Rust/Node 工具链或磁盘紧张。
# 流程：本机构建前端 dist + musl 静态二进制 -> rsync 上传 -> systemd 托管。
#
# 用法:
#   ./deploy-bin.sh                          # 默认 root@192.168.1.103
#   OPENPANEL_TARGET=user@host ./deploy-bin.sh
#
# 前置要求（本机）:
#   - rustup target add x86_64-unknown-linux-musl
#   - cargo-zigbuild + zig（交叉链接器）
#   - Node.js >= 20（构建前端）
set -euo pipefail

TARGET="${OPENPANEL_TARGET:-root@192.168.1.103}"
REMOTE_DIR="${OPENPANEL_REMOTE_DIR:-/opt/openpanel}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_TRIPLE="x86_64-unknown-linux-musl"

echo "==> 构建前端"
(cd "$ROOT_DIR/web" && npm run build)

echo "==> 交叉编译后端 (${TARGET_TRIPLE})"
# sqlx::migrate! 在宏展开时读取 migrations 目录，但 cargo 不追踪宏读取的文件，
# touch 触发重编译以确保新迁移被嵌入二进制
touch "$ROOT_DIR/server/src/db/mod.rs"
(cd "$ROOT_DIR/server" && cargo zigbuild --release --target "$TARGET_TRIPLE")

echo "==> 上传产物到 ${TARGET}:${REMOTE_DIR}"
ssh "${TARGET}" "mkdir -p ${REMOTE_DIR}/bin ${REMOTE_DIR}/web ${REMOTE_DIR}/deploy ${REMOTE_DIR}/data"
rsync -az "${ROOT_DIR}/server/target/${TARGET_TRIPLE}/release/openpanel-server" "${TARGET}:${REMOTE_DIR}/bin/openpanel-server"
rsync -az --delete "${ROOT_DIR}/web/dist/" "${TARGET}:${REMOTE_DIR}/web/dist/"
rsync -az "${ROOT_DIR}/deploy/" "${TARGET}:${REMOTE_DIR}/deploy/"

echo "==> 安装 systemd 服务并重启"
ssh "${TARGET}" "
  chmod +x ${REMOTE_DIR}/bin/openpanel-server
  install -m 644 ${REMOTE_DIR}/deploy/openpanel.service /etc/systemd/system/openpanel.service
  systemctl daemon-reload
  systemctl enable openpanel
  systemctl restart openpanel
  sleep 1
  systemctl --no-pager status openpanel | head -n 5 || true
"

echo ""
echo "==> 部署完成！访问 http://<服务器IP>:8090 （首次访问会进入初始化向导）"
