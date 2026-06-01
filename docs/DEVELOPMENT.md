# Development Guide

## Workspace Layout

```
File-Transfer-System/
├── apps/terminal-client/    # `neuralink` binary
├── crates/                  # Library crates
├── crates/storage/migrations/
├── docs/
├── scripts/
└── Cargo.toml               # Workspace root
```

## Common Tasks

### Run in debug

```bash
RUST_LOG=debug cargo run -p neuralink-terminal
```

### Skip boot animation

```bash
cargo run -p neuralink-terminal -- --no-boot
```

### Run specific crate tests

```bash
cargo test -p neuralink-protocol
cargo test -p neuralink-transfer-engine
```

## Adding a Feature

1. Define types in `crates/shared` if cross-cutting.
2. Implement logic in the appropriate crate.
3. Expose via `crates/core/src/runtime.rs` command handler.
4. Update UI state in `crates/ui` if visible.
5. Add tests + update `docs/PROTOCOL.md` if wire format changes.

## Pre-commit

```bash
cp scripts/pre-commit .git/hooks/pre-commit
chmod +x .git/hooks/pre-commit
```

## Cross-compilation

```bash
# Linux → Windows (requires mingw)
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p neuralink-terminal
```
