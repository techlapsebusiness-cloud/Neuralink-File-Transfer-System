#!/usr/bin/env bash
# Build release binary and package into dist/ for local sharing.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${1:-$(grep '^version' Cargo.toml | head -1 | sed 's/.*"\(.*\)".*/\1/')}"
TARGET="${TARGET:-$(rustc -vV | sed -n 's/^host: //p')}"
OUT_DIR="$ROOT/dist"
NAME="neuralink-${VERSION}-${TARGET}"

echo "Building neuralink-terminal (${TARGET})..."
cargo build --release -p neuralink-terminal

mkdir -p "$OUT_DIR"
cp "target/release/neuralink" "$OUT_DIR/neuralink"
chmod +x "$OUT_DIR/neuralink"

README_SNIP="$OUT_DIR/README.txt"
cat > "$README_SNIP" <<EOF
NEURALINK Terminal Transfer v${VERSION}
=====================================

Run: ./neuralink

Same WiFi required. Firewall: UDP 47788, QUIC 47789.

F2       — file picker (multi-select)
pair     — trust a device (see docs/DISTRIBUTION.md)
devices  — list LAN peers
help     — commands
EOF

ARCHIVE="$OUT_DIR/${NAME}.tar.gz"
tar -czf "$ARCHIVE" -C "$OUT_DIR" neuralink README.txt
sha256sum "$ARCHIVE" | tee "$OUT_DIR/SHA256SUMS.txt"

echo "Packaged: $ARCHIVE"
