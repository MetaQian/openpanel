#!/usr/bin/env bash
# OpenPanel 一键部署脚本
#
# 用法（公开仓库直接跑；私有仓库设 GITHUB_TOKEN）：
#   curl -fsSL https://raw.githubusercontent.com/MetaQian/openpanel/main/deploy/install.sh | bash
#   GITHUB_TOKEN=ghp_xxx curl -fsSL .../install.sh | bash
#
# 行为：检测发行版/架构 → 缺 Docker 自动安装 → 下载预编译包 → 安装 systemd 服务并启动。
# 已有数据目录 /opt/openpanel/data 不会被触碰。
set -euo pipefail

OP_VERSION="${OPENPANEL_VERSION:-v0.2.3}"
INSTALL_DIR="${OPENPANEL_INSTALL_DIR:-/opt/openpanel}"
REPO="${OPENPANEL_REPO:-MetaQian/openpanel}"

log() { echo "==> $*"; }
die() { echo "错误: $*" >&2; exit 1; }

[ "$(id -u)" -eq 0 ] || die "请以 root 运行（或 sudo bash）"

# ---------- 系统检测 ----------
[ -f /etc/os-release ] || die "无法识别系统（缺少 /etc/os-release）"
. /etc/os-release
OS_ID="${ID:-unknown}"
OS_LIKE="${ID_LIKE:-}"
case " ${OS_LIKE} ${OS_ID} " in
  *debian*|*ubuntu*) PKG=apt ;;
  *rhel*|*fedora*|*centos*) PKG=dnf ;;
  *) die "暂不支持的发行版: ${OS_ID}（支持 Ubuntu/Debian/RHEL 系）" ;;
esac

[ -d /run/systemd/system ] || die "本系统没有 systemd（仅支持带 systemd 的发行版）"

case "$(uname -m)" in
  x86_64) OP_ARCH=x86_64 ;;
  aarch64|arm64) OP_ARCH=aarch64 ;;
  *) die "暂不支持的架构: $(uname -m)（支持 x86_64 / aarch64）" ;;
esac

# ---------- Docker ----------
if ! command -v docker >/dev/null 2>&1; then
  log "安装 Docker（${PKG}）..."
  if [ "$PKG" = apt ]; then
    # 优先发行版自带源（国内网络通常可达），缺失时回退 Docker 官方源
    if apt-cache show docker.io >/dev/null 2>&1; then
      apt-get update -qq
      apt-get install -y -qq docker.io docker-compose-v2
    else
      apt-get update -qq
      apt-get install -y -qq curl ca-certificates gnupg
      install -m 0755 -d /etc/apt/keyrings
      curl -fsSL "https://download.docker.com/linux/${OS_ID}/gpg" \
        | gpg --dearmor -o /etc/apt/keyrings/docker.gpg
      echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.gpg] \
https://download.docker.com/linux/${OS_ID} ${VERSION_CODENAME:-$(lsb_release -cs)} stable" \
        > /etc/apt/sources.list.d/docker.list
      apt-get update -qq
      apt-get install -y -qq docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
    fi
  else
    dnf -y -q install dnf-plugins-core curl
    dnf config-manager --add-repo "https://download.docker.com/linux/${OS_ID}/docker-ce.repo" \
      || dnf -y -q install 'dnf-command(config-manager)' && dnf config-manager --add-repo "https://download.docker.com/linux/${OS_ID}/docker-ce.repo"
    dnf -y -q install docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
  fi
fi
systemctl enable --now docker
docker compose version >/dev/null 2>&1 || \
  echo "警告: 未检测到 docker compose 插件，容器/编排功能将不可用" >&2

# ---------- nginx（网站模块依赖） ----------
if ! command -v nginx >/dev/null 2>&1; then
  log "安装 nginx..."
  if [ "$PKG" = apt ]; then
    apt-get update -qq
    apt-get install -y -qq nginx
  else
    dnf -y -q install nginx
  fi
fi
systemctl enable nginx

# ---------- 下载预编译包 ----------
AUTH=()
[ -n "${GITHUB_TOKEN:-}" ] && AUTH=(-H "Authorization: Bearer ${GITHUB_TOKEN}")
TARBALL="openpanel-${OP_VERSION}-linux-${OP_ARCH}.tar.gz"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
# 弱网下载中间产物持久化：脚本重跑可断点续传（成功后清理）
DL_DIR="/var/tmp/openpanel-download"
mkdir -p "$DL_DIR"
PARTIAL="$DL_DIR/$TARBALL"

if [ -n "${OPENPANEL_LOCAL_TARBALL:-}" ]; then
  log "使用本地包 ${OPENPANEL_LOCAL_TARBALL}"
  cp "${OPENPANEL_LOCAL_TARBALL}" "${TMP}/${TARBALL}"
else
  # v0.1.0 官方包校验和（镜像回退时校验完整性）
  case "${OP_ARCH}:${OP_VERSION}" in
    x86_64:v0.2.3) EXPECTED_SHA=487677bee392818f828f6fd86cc765d2eab51f1dfcf0e060367d087715d4afcc ;;
    aarch64:v0.2.3) EXPECTED_SHA=9c0f6ce3d6c1bbd6962123b9b75246ec386bc7dc459b937600f72142a4230680 ;;
    x86_64:v0.2.1) EXPECTED_SHA=6b4082f59255bb6551a48e143b70cb55b4c2390b1892cb3ef4f0b1a5cb82fb28 ;;
    aarch64:v0.2.1) EXPECTED_SHA=d5ada7181a89d7d41217d2c34e8e0df8033f22eeeeca14a90eb463dcfea569c6 ;;
    x86_64:v0.2.1-beta.1) EXPECTED_SHA=8adbe283c47062df89d40e87c73ba575083ffdeae1d60125b1837e9f4cab4b3e ;;
    aarch64:v0.2.1-beta.1) EXPECTED_SHA=6101d6692d679729951a21e3ce8a98095484209a2a8138b4dc9728abe7cf612c ;;
    x86_64:v0.2.0) EXPECTED_SHA=0e24175da3ce5c08632d8ce33975b93dbf85c6e2e18126c252364c216ee8c5fb ;;
    aarch64:v0.2.0) EXPECTED_SHA=383ffcc9de3e36eba62d0f19cdaaf691fd1114d0135b0f7679647929e5107802 ;;
    x86_64:v0.1.0) EXPECTED_SHA=63cda4e47e8de6ce7ae22b94c2fd089d562dc0a2b683d1e181c7599610529e58 ;;
    aarch64:v0.1.0) EXPECTED_SHA=fb0b5fbe80f33937abaccb284820fb1a0014f8c98a7f9265980071d1f449aeb1 ;;
    *) EXPECTED_SHA="" ;;
  esac

  verify_sha() {
    [ -n "$EXPECTED_SHA" ] || return 0
    local file="$TMP/$TARBALL"
    local actual=""
    if command -v sha256sum >/dev/null 2>&1; then
      actual=$(sha256sum "$file" | awk '{print $1}')
    elif command -v shasum >/dev/null 2>&1; then
      actual=$(shasum -a 256 "$file" | awk '{print $1}')
    else
      return 0
    fi
    [ "$actual" = "$EXPECTED_SHA" ]
  }

  # DoH 解析（系统 DNS 污染时的回退）：返回第一个 A 记录
  doh_ip() {
    local host="$1" ip=""
    for u in "https://doh.pub/dns-query?name=${host}&type=A" \
             "https://dns.alidns.com/resolve?name=${host}&type=A"; do
      ip=$(curl -fsS -m 8 -H "accept: application/dns-json" "$u" 2>/dev/null \
        | grep -o '"data":"[0-9.]\{7,15\}"' | head -1 | cut -d'"' -f4)
      [ -n "$ip" ] && break
    done
    echo "$ip"
  }

  fetch_from() {
    # -C - 断点续传：限速网络下重试/重跑可接着传；180s 低于 1KB/s 才视为卡死
    # DOH=1 时用 DoH 解析结果固定 IP（系统 DNS 污染回退）
    local extra=()
    if [ "${DOH:-0}" = 1 ]; then
      local h ip
      for h in github.com objects.githubusercontent.com release-assets.githubusercontent.com; do
        ip=$(doh_ip "$h")
        [ -n "$ip" ] && extra+=(--resolve "${h}:443:${ip}")
      done
    fi
    curl -fL -C - --retry-delay 2 --retry-all-errors --retry 8 \
      --connect-timeout 20 --speed-limit 1024 --speed-time 180 \
      ${extra[@]+"${extra[@]}"} \
      --progress-bar "${AUTH[@]}" -o "$PARTIAL" "$1"
  }

  # 下载源顺序：镜像（如设置）→ GitHub release
  URLS=()
  [ -n "${OPENPANEL_MIRROR:-}" ] && URLS+=("${OPENPANEL_MIRROR%/}/openpanel/${OP_VERSION}/${TARBALL}")
  URLS+=("https://github.com/${REPO}/releases/download/${OP_VERSION}/${TARBALL}")
  DOWNLOADED=0
  for U in "${URLS[@]}"; do
    log "下载 ${U}"
    if fetch_from "$U"; then
      DOWNLOADED=1
      break
    fi
    case "$U" in
      *github.com*)
        log "直连失败，尝试 DoH 解析回退..."
        DOH=1
        if fetch_from "$U"; then
          DOWNLOADED=1
          break
        fi
        DOH=0
        ;;
    esac
    # 保留断点文件：下次重试或重跑接着传
  done
  [ "$DOWNLOADED" = 1 ] || die "下载失败（私有仓库需设置 GITHUB_TOKEN；慢网络可设 http_proxy/https_proxy 或 OPENPANEL_MIRROR 镜像；也可用 OPENPANEL_LOCAL_TARBALL 离线安装）"

  cp "$PARTIAL" "${TMP}/$TARBALL"
  rm -f "$PARTIAL"
  if ! verify_sha; then
    die "校验失败：下载包与官方 sha256 不符（${EXPECTED_SHA}），已中止"
  fi
  log "sha256 校验通过"
fi

log "安装到 ${INSTALL_DIR}"
mkdir -p "${INSTALL_DIR}/bin" "${INSTALL_DIR}/web" "${INSTALL_DIR}/data"
tar -xzf "${TMP}/${TARBALL}" -C "${TMP}"
install -m 0755 "${TMP}/openpanel/bin/openpanel-server" "${INSTALL_DIR}/bin/openpanel-server"
rm -rf "${INSTALL_DIR}/web/dist"
cp -r "${TMP}/openpanel/web/dist" "${INSTALL_DIR}/web/dist"

# ---------- systemd ----------
log "写入 systemd 服务"
cat > /etc/systemd/system/openpanel.service <<EOF
[Unit]
Description=OpenPanel Server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=${INSTALL_DIR}
ExecStart=${INSTALL_DIR}/bin/openpanel-server
Restart=on-failure
RestartSec=3
Environment=RUST_LOG=openpanel_server=info,sqlx=warn
Environment=OPENPANEL_DATA_DIR=${INSTALL_DIR}/data
Environment=OPENPANEL_STATIC_DIR=${INSTALL_DIR}/web/dist

[Install]
WantedBy=multi-user.target
EOF
systemctl daemon-reload
systemctl enable openpanel
systemctl restart openpanel
sleep 1
systemctl --no-pager status openpanel | head -n 4 || true

IP="$(hostname -I 2>/dev/null | awk '{print $1}')"
log "部署完成！访问地址: http://${IP:-<服务器IP>}:8090"
