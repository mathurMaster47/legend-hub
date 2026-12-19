#!/bin/sh
# Legend Hub installer for Linux (Debian/Fedora/Arch/openSUSE/Alpine) and macOS.
set -e
cd "$(dirname "$0")"
if ! command -v rustc >/dev/null 2>&1; then
    [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
fi
if ! command -v rustc >/dev/null 2>&1; then
    echo "Installing Rust..."
    if [ "$(uname)" = "Darwin" ]; then
        command -v brew >/dev/null 2>&1 || { echo "Install Homebrew first: https://brew.sh"; exit 1; }
        brew install rust git curl
    elif command -v apt >/dev/null 2>&1; then
        sudo apt update && sudo apt install -y cargo git curl
    elif command -v dnf >/dev/null 2>&1; then
        sudo dnf install -y cargo git curl
    elif command -v pacman >/dev/null 2>&1; then
        sudo pacman -S --noconfirm rust git curl
    elif command -v zypper >/dev/null 2>&1; then
        sudo zypper install -y cargo git curl
    elif command -v apk >/dev/null 2>&1; then
        sudo apk add cargo git curl
    else
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
        . "$HOME/.cargo/env"
    fi
fi
rustc -O -C strip=symbols hub.rs -o "$HOME/hub"
echo "Installed. Run it with: ~/hub"
