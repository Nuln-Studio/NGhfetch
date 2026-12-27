#!/bin/sh
set -eu

REPO=Nuln-Studio/NGhfetch
BIN=ghfetch
PREFIX=${PREFIX:-$HOME/.local/bin}
MIRROR=${MIRROR:-https://gh-proxy.com/}
VERSION=${VERSION:-latest}
CHECK_ONLY=0

for arg in "$@"; do
  case $arg in
    --check) CHECK_ONLY=1 ;;
    -h|--help)
      printf 'usage: install.sh [--check]\n'
      printf 'env: PREFIX (default ~/.local/bin), VERSION (tag, default latest), MIRROR\n'
      exit 0
      ;;
    *) printf 'unknown argument: %s\n' "$arg" >&2; exit 2 ;;
  esac
done

info() { printf '  %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = Linux ] || die "this installer is for Linux only"

case $(uname -m) in
  x86_64|amd64) ARCH=x86_64 ;;
  aarch64|arm64) ARCH=aarch64 ;;
  *) die "unsupported architecture: $(uname -m)" ;;
esac
info "arch: $ARCH"

GLIBC=$(ldd --version 2>/dev/null | head -1 | grep -oE '[0-9]+\.[0-9]+$' || true)
if [ -n "$GLIBC" ]; then info "glibc: $GLIBC"; else info "glibc: not detected"; fi

SSL_OK=0
if command -v ldconfig >/dev/null 2>&1 && ldconfig -p 2>/dev/null | grep -q 'libssl\.so\.3'; then
  SSL_OK=1
  info "libssl.so.3: found"
else
  info "libssl.so.3: missing"
fi

GLIBC_OK=0
if [ -n "$GLIBC" ]; then
  LOWEST=$(printf '%s\n2.34\n' "$GLIBC" | sort -V | head -1)
  [ "$LOWEST" = 2.34 ] && GLIBC_OK=1
fi
info "glibc>=2.34: $([ $GLIBC_OK = 1 ] && echo yes || echo no)"

FLAVOR=gnu
if [ $GLIBC_OK = 0 ] || [ $SSL_OK = 0 ]; then
  FLAVOR=musl
fi
info "flavor: $FLAVOR"

if [ $CHECK_ONLY = 1 ]; then
  exit 0
fi

if [ "$VERSION" = latest ]; then
  API=https://api.github.com/repos/$REPO/releases/latest
  JSON=$(curl -fsSL --max-time 20 "$API" 2>/dev/null) || die "cannot query latest release; set GITHUB_TOKEN or VERSION=<tag>"
  TAG=$(printf '%s' "$JSON" | grep -o '"tag_name": *"[^"]*"' | head -1 | sed 's/.*"\([^"]*\)"$/\1/')
  [ -n "$TAG" ] || die "cannot parse latest tag from api response"
else
  TAG=$VERSION
fi
info "version: $TAG"

ASSET=ghfetch-linux-$ARCH.tar.gz
[ "$FLAVOR" = musl ] && ASSET=ghfetch-linux-$ARCH-musl.tar.gz
BASE=https://github.com/$REPO/releases/download/$TAG

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

get() { curl -fL --retry 2 --connect-timeout 10 -o "$2" "$1" >/dev/null 2>&1; }

if get "$BASE/$ASSET" "$TMP/$ASSET"; then
  info "downloaded: $ASSET"
elif get "$MIRROR$BASE/$ASSET" "$TMP/$ASSET"; then
  info "downloaded: $ASSET (via mirror)"
else
  if [ "$FLAVOR" = musl ]; then
    die "no static build published for $TAG; build from source with: cargo build --release"
  fi
  die "download failed: $BASE/$ASSET"
fi

if get "$BASE/$ASSET.sha256" "$TMP/sums" || get "$MIRROR$BASE/$ASSET.sha256" "$TMP/sums"; then
  ( cd "$TMP" && sha256sum -c sums >/dev/null 2>&1 ) || die "checksum mismatch, aborting"
  info "sha256: ok"
else
  info "sha256: not published, skipped"
fi

tar xzf "$TMP/$ASSET" -C "$TMP"
[ -f "$TMP/$BIN" ] || die "archive does not contain $BIN"

mkdir -p "$PREFIX" 2>/dev/null || die "cannot create $PREFIX"
[ -w "$PREFIX" ] || die "$PREFIX is not writable; set PREFIX to a writable directory"
install -m 755 "$TMP/$BIN" "$PREFIX/$BIN"
info "installed: $PREFIX/$BIN"

case ":$PATH:" in
  *":$PREFIX:"*) ;;
  *) info "PATH: add this to your shell profile: export PATH=\"$PREFIX:\$PATH\"" ;;
esac
info "try: $BIN BurntSushi/ripgrep"
