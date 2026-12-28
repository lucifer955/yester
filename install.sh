#!/bin/sh
# Install yester on Linux or macOS:
#
#   curl -fsSL https://raw.githubusercontent.com/lucifer955/yester/main/install.sh | sh
#
# Options (environment variables):
#   YESTER_VERSION=v0.5.0       install a specific release instead of the latest
#   YESTER_INSTALL_DIR=~/bin    install somewhere else (default: /usr/local/bin, or
#                               ~/.local/bin when sudo is not available)
set -eu

fail() {
    echo "yester install: $*" >&2
    exit 1
}

download() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$1" -o "$2"
    elif command -v wget >/dev/null 2>&1; then
        wget -q "$1" -O "$2"
    else
        fail "curl or wget is required."
    fi
}

check() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum -c "$1" >/dev/null 2>&1
    else
        shasum -a 256 -c "$1" >/dev/null 2>&1
    fi
}

# In a function, so that a download that stops halfway runs nothing.
main() {
    REPO="lucifer955/yester"
    VERSION="${YESTER_VERSION:-latest}"

    if [ -n "${YESTER_BASE_URL:-}" ]; then
        BASE_URL="$YESTER_BASE_URL"
    elif [ "$VERSION" = "latest" ]; then
        BASE_URL="https://github.com/$REPO/releases/latest/download"
    else
        BASE_URL="https://github.com/$REPO/releases/download/$VERSION"
    fi

    case "$(uname -s)" in
        Linux) OS=linux ;;
        Darwin) OS=macos ;;
        *) fail "unsupported system: $(uname -s). On Windows, use install.ps1." ;;
    esac
    case "$(uname -m)" in
        x86_64 | amd64) ARCH=x86_64 ;;
        aarch64 | arm64) ARCH=aarch64 ;;
        *) fail "unsupported CPU architecture: $(uname -m)" ;;
    esac
    ASSET="yester-$ARCH-$OS.tar.gz"

    TMP="$(mktemp -d)"
    trap 'rm -rf "$TMP"' EXIT

    echo "Downloading $ASSET ($VERSION)..."
    download "$BASE_URL/$ASSET" "$TMP/$ASSET" || fail "download failed: $BASE_URL/$ASSET"
    download "$BASE_URL/$ASSET.sha256" "$TMP/$ASSET.sha256" || fail "checksum download failed."
    (cd "$TMP" && check "$ASSET.sha256") || fail "checksum mismatch; not installing."
    tar -xzf "$TMP/$ASSET" -C "$TMP"

    SUDO=""
    if [ -n "${YESTER_INSTALL_DIR:-}" ]; then
        DIR="$YESTER_INSTALL_DIR"
    elif [ -w /usr/local/bin ]; then
        DIR=/usr/local/bin
    elif command -v sudo >/dev/null 2>&1; then
        DIR=/usr/local/bin
        SUDO=sudo
        echo "Installing to $DIR (needs sudo)..."
    else
        DIR="$HOME/.local/bin"
    fi

    $SUDO mkdir -p "$DIR"
    $SUDO install -m 755 "$TMP/yester" "$DIR/yester"
    echo "Installed $("$DIR/yester" --version) to $DIR/yester"

    case ":$PATH:" in
        *":$DIR:"*) ;;
        *) echo "Note: $DIR is not on your PATH. Add it to your shell profile:  export PATH=\"$DIR:\$PATH\"" ;;
    esac
    command -v git >/dev/null 2>&1 || echo "Note: yester needs git: https://git-scm.com/downloads"
    command -v gh >/dev/null 2>&1 || echo "Note: gh makes GitHub sync easier to set up: https://cli.github.com"

    echo
    echo "Next: run 'yester setup'"
}

main
