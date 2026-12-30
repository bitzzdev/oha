#!/usr/bin/env bash
# install.sh - Install oha from GitHub releases
#
# Fetches the latest oha binary from GitHub releases and installs it.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/bitzzdev/oha/dev/install.sh | bash
#   or
#   ./install.sh [PREFIX]
#
# PREFIX defaults to /usr/local.

set -euo pipefail

REPO="${OHA_REPO:-bitzzdev/oha}"
PREFIX="${1:-/usr/local}"
BIN_DIR="${PREFIX}/bin"
BIN_NAME="oha"
ARCH="${OHA_ARCH:-x86_64-unknown-linux-gnu}"

case "$(uname -m)" in
  x86_64) ARCH="x86_64-unknown-linux-gnu" ;;
  aarch64) ARCH="aarch64-unknown-linux-gnu" ;;
  *) echo "Unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac

if ! command -v curl >/dev/null 2>&1 && ! command -v wget >/dev/null 2>&1; then
  echo "curl or wget is required to download oha." >&2
  exit 1
fi

# Resolve the latest release tag from the rolling release.
resolve_tag() {
  if command -v curl >/dev/null 2>&1; then
    curl --fail --silent --show-error --location \
      "https://api.github.com/repos/${REPO}/releases/tags/oha-latest" \
      | grep '"tag_name"' | head -1 | sed -E 's/.*"tag_name": "([^"]+)".*/\1/'
  else
    wget -qO- "https://api.github.com/repos/${REPO}/releases/tags/oha-latest" \
      | grep '"tag_name"' | head -1 | sed -E 's/.*"tag_name": "([^"]+)".*/\1/'
  fi
}

TAG="${OHA_TAG:-$(resolve_tag)}"
if [ -z "${TAG}" ]; then
  echo "Could not resolve latest oha release. Set OHA_TAG explicitly." >&2
  exit 1
fi

ASSET="oha-${ARCH}.tar.gz"
URL="https://github.com/${REPO}/releases/download/${TAG}/${ASSET}"

echo "Installing oha ${TAG} for ${ARCH} to ${BIN_DIR}"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

if command -v curl >/dev/null 2>&1; then
  curl --fail --silent --show-error --location --output "${TMP_DIR}/${ASSET}" "${URL}"
else
  wget -qO "${TMP_DIR}/${ASSET}" "${URL}"
fi

tar -xzf "${TMP_DIR}/${ASSET}" -C "${TMP_DIR}"

install -d "${BIN_DIR}"
install -m 0755 "${TMP_DIR}/oha" "${BIN_DIR}/${BIN_NAME}"

echo "oha installed to ${BIN_DIR}/${BIN_NAME}"
echo "Run: ${BIN_NAME} --help"
