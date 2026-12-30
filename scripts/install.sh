#!/bin/sh
set -eu

REPO="ProofGap/rattle-guard"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)
    case "$ARCH" in
      x86_64|amd64) TARGET="x86_64-unknown-linux-gnu" ;;
      aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
      *) echo "Unsupported Linux architecture: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  Darwin)
    case "$ARCH" in
      arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
      x86_64) TARGET="x86_64-apple-darwin" ;;
      *) echo "Unsupported macOS architecture: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  *)
    echo "Unsupported OS: $OS (use install.ps1 on Windows)" >&2
    exit 1
    ;;
esac

if [ -n "${RATTLE_GUARD_VERSION:-}" ]; then
  TAG="$RATTLE_GUARD_VERSION"
else
  TAG="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" | sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
fi

if [ -z "$TAG" ]; then
  echo "Failed to resolve latest release tag for ${REPO}." >&2
  exit 1
fi

ARCHIVE="rattle-guard-${TAG}-${TARGET}.tar.gz"
URL="https://github.com/${REPO}/releases/download/${TAG}/${ARCHIVE}"

TMPDIR="$(mktemp -d)"
cleanup() { rm -rf "$TMPDIR"; }
trap cleanup EXIT

echo "Downloading ${URL}..."
curl -fsSL "$URL" -o "${TMPDIR}/${ARCHIVE}"

# Releases before v0.4.0 have no checksum file.
if curl -fsSL "${URL}.sha256" -o "${TMPDIR}/expected" 2>/dev/null; then
  EXPECTED="$(cut -d ' ' -f 1 < "${TMPDIR}/expected")"
  if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL="$(sha256sum "${TMPDIR}/${ARCHIVE}" | cut -d ' ' -f 1)"
  else
    ACTUAL="$(shasum -a 256 "${TMPDIR}/${ARCHIVE}" | cut -d ' ' -f 1)"
  fi
  if [ "$EXPECTED" != "$ACTUAL" ]; then
    echo "Checksum mismatch for ${ARCHIVE}. Nothing was installed." >&2
    exit 1
  fi
  echo "Checksum OK."
else
  case "$TAG" in
    v0.1.*|v0.2.*|v0.3.*)
      echo "Warning: ${TAG} is too old to have a checksum file, so the download wasn't checked." >&2 ;;
    *)
      echo "Couldn't get the checksum file for ${TAG}. Nothing was installed." >&2
      exit 1 ;;
  esac
fi

tar -xzf "${TMPDIR}/${ARCHIVE}" -C "$TMPDIR"

mkdir -p "$INSTALL_DIR"
cp "${TMPDIR}/rattle-guard" "${INSTALL_DIR}/rattle-guard"
chmod +x "${INSTALL_DIR}/rattle-guard"

echo "Installed: $("${INSTALL_DIR}/rattle-guard" --version) -> ${INSTALL_DIR}/rattle-guard"
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) echo "Add ${INSTALL_DIR} to your PATH to run 'rattle-guard' directly." ;;
esac
