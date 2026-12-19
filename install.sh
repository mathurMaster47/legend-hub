#!/bin/sh
# Build Legend Hub from this folder and install it as ~/hub
set -e
cd "$(dirname "$0")"
if ! command -v rustc >/dev/null 2>&1; then
    # shellcheck disable=SC1091
    [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
fi
rustc -O -C strip=symbols hub.rs -o "$HOME/hub"
echo "Installed. Run it with: ~/hub"
