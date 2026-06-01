#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "▸ Building NEURALINK Terminal Transfer (release)..."
cargo build --release -p neuralink-terminal

BIN="$ROOT/target/release/neuralink"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"

mkdir -p "$INSTALL_DIR"
cp "$BIN" "$INSTALL_DIR/neuralink"
chmod +x "$INSTALL_DIR/neuralink"

mkdir -p "$HOME/.neuralink-terminal"

echo "✓ Installed to $INSTALL_DIR/neuralink"
echo "  Config: ~/.neuralink-terminal/"
echo "  Run:    neuralink"
