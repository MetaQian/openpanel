#!/usr/bin/env bash
# OpenPanel 部署脚本：同步代码到目标服务器，远程构建并注册 systemd 服务。
#
# 用法:
#   ./deploy.sh                          # 默认 root@192.168.1.103
#   OPENPANEL_TARGET=user@host ./deploy.sh
#
# 前置要求（目标服务器）:
#   - Rust 工具链 (cargo)
#   - Node.js >= 20 (npm)
#   - rsync
set -euo pipefail

TARGET="${OPENPANEL_TARGET:-root@192.168.1.103}"
REMOTE_DIR="${OPENPANEL_REMOTE_DIR:-/opt/openpanel}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

echo "==> 同步代码到 ${TARGET}:${REMOTE_DIR}"
ssh "${TARGET}" "mkdir -p ${REMOTE_DIR}/server ${REMOTE_DIR}/web ${REMOTE_DIR}/deploy ${REMOTE_DIR}/data"
rsync -az --delete --exclude 'target/' "${ROOT_DIR}/server/" "${TARGET}:${REMOTE_DIR}/server/"
rsync -az --delete --exclude 'node_modules/' --exclude 'dist/' "${ROOT_DIR}/web/" "${TARGET}:${REMOTE_DIR}/web/"
rsync -az "${ROOT_DIR}/deploy/" "${TARGET}:${REMOTE_DIR}/deploy/"

echo "==> 检查目标服务器环境"
ssh "${TARGET}" '
  command -v rsync >/dev/null || { echo "缺少 rsync"; exit 1; }
  command -v cargo >/dev/null || { echo "缺少 Rust 工具链，请先安装: curl https://sh.rustup.rs -sSf | sh"; exit 1; }
  command -v node >/dev/null  || { echo "缺少 Node.js (>=20)，请先安装"; exit 1; }
'

echo "==> 构建前端"
ssh "${TARGET}" "cd ${REMOTE_DIR}/web && npm install && npm run build"

echo "==> 构建后端 (release)"
ssh "${TARGET}" "cd ${REMOTE_DIR}/server && cargo build --release"

echo "==> 安装并重启 systemd 服务"
ssh "${TARGET}" "
  install -m 644 ${REMOTE_DIR}/deploy/openpanel.service /etc/systemd/system/openpanel.service
  systemctl daemon-reload
  systemctl enable openpanel
  systemctl restart openpanel
  sleep 1
  systemctl --no-pager status openpanel | head -n 6 || true
"

echo ""
echo "==> 部署完成！访问地址由目标服务器的 OPENPANEL_PORT 决定（默认 8090）"
