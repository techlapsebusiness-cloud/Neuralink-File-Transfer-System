# CLAUDE.md — NEURALINK Terminal Transfer

> AI context file for Claude Code and other assistants working on this codebase.
> Use this document to understand the project end-to-end, find the right files to change, and prioritize improvements.

---

## 1. Project Identity

| Field | Value |
|-------|-------|
| **Name** | NEURALINK Terminal Transfer |
| **Codename** | NEURALINK TERMINAL TRANSFER |
| **Binary** | `neuralink` (crate: `neuralink-terminal`) |
| **Version** | 0.1.0 |
| **License** | MIT |
| **One-liner** | Production-grade Rust TUI for encrypted LAN peer-to-peer file transfer over QUIC |

**What it is:** A cinematic terminal HUD (ratatui) that discovers peers on the local network, pairs devices with passphrases, and streams files/folders chunk-by-chunk over QUIC + TLS — no zip step, resumable protocol design, SQLite persistence.

**What it is NOT:**
- No HTTP REST API or web server
- No Docker / Kubernetes / cloud backend
- No web UI — entirely terminal-based
- No npm/Node.js — pure Rust workspace

**Platforms:** Linux, macOS, Windows (cross-compiled release binaries via GitHub Actions).

---

## 2. Quick Commands

```bash
# Run (release)
cargo run -p neuralink-terminal --release

# Run (debug logging)
RUST_LOG=debug cargo run -p neuralink-terminal
cargo run -p neuralink-terminal -- --debug

# Skip boot animation
cargo run -p neuralink-terminal -- --no-boot

# Build entire workspace
cargo build --workspace

# Test
cargo test --workspace

# Lint & format (matches CI)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# Install to ~/.local/bin
./scripts/install.sh

# Local release tarball
./scripts/package.sh
```

**Binary output:** `target/release/neuralink`

### Runtime Data Directory

All persistent state lives in `~/.neuralink-terminal/`:

| Path | Purpose |
|------|---------|
| `config.toml` | Settings, theme, network, transfer limits |
| `neuralink.db` | SQLite: transfer history, trusted devices, event logs |
| `keys/device.crt`, `keys/device.key` | TLS device identity (self-signed via rcgen) |
| `logs/neuralink.log.*` | Rotating structured logs (JSON file + stdout) |
| `downloads/<transfer_id>/` | Received file trees |
| `themes/` | Reserved for future custom themes |

**Environment variables:**

| Variable | Effect |
|----------|--------|
| `RUST_LOG` | tracing filter (`debug`, `info`, etc.) |
| `INSTALL_DIR` | Override install path in `scripts/install.sh` |
| `TARGET` | Override Rust target triple in `scripts/package.sh` |

---

## 3. Architecture

### High-Level Diagram

```mermaid
flowchart TB
    subgraph entry [Entry]
        Main[apps/terminal-client/main.rs]
    end
    subgraph orchestration [Orchestration]
        Runtime[core/runtime.rs NeuralinkRuntime]
        State[core/state.rs SharedState]
    end
    subgraph services [Services]
        Discovery[discovery mDNS+multicast]
        Network[network quinn QUIC]
        Transfer[transfer-engine chunks]
        Security[security TLS+pairing]
        Storage[storage SQLite]
    end
    subgraph presentation [Presentation]
        UI[ui ratatui HUD]
        Commands[commands NL parser]
    end
    Main --> Runtime
    Runtime --> State
    Main --> UI
    UI --> Commands --> Runtime
    Runtime --> Discovery
    Runtime --> Network
    Runtime --> Transfer
    Runtime --> Security
    Runtime --> Storage
```

### Boot Sequence

`NeuralinkRuntime::bootstrap()` in `crates/core/src/runtime.rs`:

1. Resolve `~/.neuralink-terminal` paths (`config/paths.rs`)
2. Load or create `config.toml`; auto-generate `device_id` (UUID) and `device_nickname` if missing
3. Load or generate TLS identity in `keys/` (`security/certs.rs`)
4. Open SQLite, run embedded migrations, load trusted devices into `PairingManager`
5. Construct `DiscoveryEngine`, `TransferEngine`, `QuicServer` on configured port
6. `start_services()` spawns discovery listener + QUIC accept loop

### Main Loop

- **Entry:** `apps/terminal-client/src/main.rs`
- **TUI:** sync crossterm event loop, 16 ms tick (~60 fps), raw terminal mode
- **Async:** Tokio tasks for discovery events, QUIC accept, outbound transfers, pairing
- **State sync:** `runtime.sync_ui_from_services()` copies discovery/transfer state into UI each tick

### Connection Flows

**Pairing:**
1. Initiator: `pair <device>` → QUIC connect → `PairRequest` with passphrase
2. Receiver: `pair accept <CODE>` arms passphrase → `PairResponse` → fingerprint pinned in SQLite

**Send:**
1. Resolve peer (discovery map or hostname/nickname)
2. QUIC connect → `Hello` / `HelloAck`
3. `TransferOffer` with manifest → receiver approval (Y/N or auto for trusted)
4. Sequential `ChunkData` / `ChunkAck` frames → `TransferComplete`

**Receive:**
1. QUIC accept loop detects `IncomingStream::Transfer`
2. Optional approval UI → receive chunks to `downloads/<id>/`
3. Matrix overlay shown on both peers during active transfer

---

## 4. Workspace Layout & Crate Map

```
File-Transfer-System/
├── Cargo.toml                 # Workspace root (14 members)
├── apps/terminal-client/      # Binary: neuralink
├── crates/
│   ├── shared/                # Domain types, errors, constants
│   ├── logging/               # tracing subscriber + rotating logs
│   ├── config/                # TOML settings, paths, themes
│   ├── storage/               # sqlx SQLite + migrations
│   ├── security/              # rcgen TLS identity, pairing manager
│   ├── protocol/              # JSON length-prefixed wire frames
│   ├── network/               # quinn server/client, handshake
│   ├── discovery/             # mdns-sd + UDP multicast beacons
│   ├── transfer-engine/       # Manifest walk, sender, receiver, queue
│   ├── commands/              # Natural-language CLI parser
│   ├── audio/                 # rodio synthesized SFX
│   ├── ui/                    # ratatui HUD, boot, matrix, file picker
│   └── core/                  # Orchestration hub (NeuralinkRuntime)
├── docs/                      # Architecture, protocol, setup, troubleshooting
├── scripts/                   # install.sh, package.sh, pre-commit
└── .github/workflows/         # ci.yml, release.yml
```

### Where to Change What

| If you need to… | Go to |
|-----------------|-------|
| Add/modify wire frames | `crates/protocol/src/messages.rs`, `codec.rs` |
| Change QUIC connect/accept | `crates/network/` (`server.rs`, `client.rs`, `handshake.rs`, `stream.rs`) |
| Change LAN discovery | `crates/discovery/` (`engine.rs`, `multicast.rs`) |
| Change send/receive logic | `crates/transfer-engine/` (`sender.rs`, `receiver.rs`, `manifest.rs`, `queue.rs`) |
| Add a TUI command | `crates/commands/src/parser.rs` + handler in `crates/core/src/runtime.rs` |
| Change HUD/widgets/matrix/boot | `crates/ui/` (`app.rs`, `render.rs`, `widgets.rs`, `matrix.rs`, `file_picker.rs`) |
| Change config schema | `crates/config/src/settings.rs` (+ `theme.rs`, `paths.rs`) |
| Change DB schema | `crates/storage/migrations/` + `repository.rs` |
| TLS certs / pairing logic | `crates/security/` (`certs.rs`, `pairing.rs`, `verifier.rs`) |
| Cross-cutting types/errors | `crates/shared/` (`types.rs`, `error.rs`, `net.rs`) |
| Sound effects | `crates/audio/src/lib.rs` |
| Logging setup | `crates/logging/src/lib.rs` |
| Wire services together | `crates/core/src/runtime.rs`, `connect.rs`, `state.rs` |

### Crate Responsibilities

| Crate | Role |
|-------|------|
| `shared` | `DeviceId`, `NodeInfo`, `TransferManifest`, `NeuralinkError`, network constants |
| `config` | TOML load/save with auto-migration of missing keys |
| `logging` | stdout compact + daily JSON file logs |
| `storage` | SQLite via sqlx; transfer history, trusted devices, stats |
| `security` | Self-signed TLS identity, passphrase pairing, fingerprint trust |
| `protocol` | Frame enum, 4-byte BE length + JSON encode/decode (16 MB max) |
| `network` | quinn bind/connect, stream routing (Hello/Pair/Transfer) |
| `discovery` | mDNS `_neuralink._udp.local.` + UDP multicast fallback |
| `transfer-engine` | Walk file trees (no zip), chunked streaming, zstd, peer resolution |
| `commands` | NL parser: `send X to Y`, `pair accept CODE`, etc. |
| `audio` | Boot, scan ping, transfer complete, warning, pairing tones |
| `ui` | HUD panels, boot animation, file navigator (F2), matrix overlay |
| `core` | Central orchestrator: bootstrap, command dispatch, accept loop |
| `terminal-client` | CLI flags (clap), crossterm event loop, keyboard routing |

---

## 5. Tech Stack

| Layer | Technology |
|-------|------------|
| Language | Rust 2021, MSRV **1.75** |
| Async | Tokio 1.43 (full features) |
| TUI | ratatui 0.29 + crossterm 0.28 |
| Transport | QUIC via quinn 0.11 |
| TLS | rustls 0.23 + rcgen (self-signed device certs) |
| Discovery | mdns-sd 0.13 + UDP multicast (socket2) |
| Serialization | serde + serde_json (wire), toml (config) |
| Database | SQLite via sqlx 0.8 (embedded migrations) |
| Compression | zstd 0.13 (optional per-chunk) |
| Checksums | BLAKE3 1.5 |
| Logging | tracing + tracing-subscriber + tracing-appender |
| Audio | rodio 0.19 (synthesized tones) |
| CLI | clap 4.5 (flags only; commands are NL-parsed) |
| Concurrency | parking_lot, dashmap, Arc/RwLock |
| Build/CI | cargo, GitHub Actions |

Full dependency versions: root `Cargo.toml`.

**Release profile:** thin LTO, 1 codegen unit, opt-level 3, strip symbols.

---

## 6. Network & Protocol

### Ports & Discovery

| Port | Protocol | Purpose |
|------|----------|---------|
| **47788** | UDP | Multicast discovery beacons |
| **47789** | QUIC | Encrypted file transfers (default) |

- **mDNS service:** `_neuralink._udp.local.`
- **Multicast group:** `239.255.77.88:47788`
- **Protocol version:** `1` (`shared::PROTOCOL_VERSION`)
- **mDNS properties:** `device_id`, `hostname`, `nickname`, `os`, `version`, `quic_port`
- **Instance naming:** `{short_device_id}-{hostname}` for LAN uniqueness

### Wire Protocol (v1)

- **Transport:** QUIC streams over TLS (rustls)
- **Framing:** `[4-byte big-endian length][JSON payload]`, max **16 MB** per frame
- **Control stream:** ID 0 (handshake, manifest, acks)
- **Data streams:** ID 1+ reserved for future parallel transfer

### Frame Types

| Frame | Purpose |
|-------|---------|
| `Hello` / `HelloAck` | Protocol version + device identity handshake |
| `PairRequest` / `PairResponse` | Passphrase pairing (5 min expiry) |
| `TransferOffer` / `TransferAccept` / `TransferReject` | Transfer lifecycle |
| `Manifest` | File tree metadata |
| `ChunkData` / `ChunkAck` | Chunked payload (base64 in JSON) + BLAKE3 checksum |
| `TransferComplete` | Final aggregate checksum |
| `TransferPause` / `TransferResume` | Defined but lightly used |
| `Heartbeat` / `HeartbeatAck` | Keepalive |
| `Error` | Error reporting |

### Folder Transfer

Folders are **not** zipped. Sender walks the tree and emits:
1. `TransferOffer` with `TransferManifest` (file list + sizes)
2. Sequential `ChunkData` frames per file chunk
3. `TransferComplete` with aggregate checksum

### Resumability (Designed, Partially Implemented)

`TransferAccept` may include `resume_from: Vec<ChunkDescriptor>` listing completed chunks. Sender skips those offsets on retry. **Currently:** receiver always sends `None`; `resume transfer` only flips queue status without reconnecting.

**Full spec:** [docs/PROTOCOL.md](docs/PROTOCOL.md)

---

## 7. User Commands (TUI "API")

Parsed in `crates/commands/src/parser.rs`, dispatched in `crates/core/src/runtime.rs`.

### Keyboard Shortcuts

| Key | Action |
|-----|--------|
| **F2** | Open file navigator |
| **F10** (in picker) | Send selected files |
| `↑/↓` | Navigate picker |
| `Space` | Toggle selection |
| `Enter` | Open directory |
| `a` | Select all |
| `c` | Clear selection |
| `Esc` | Quit overlay / exit matrix view |
| `Ctrl+C` | Quit (dashboard) |

### Natural-Language Commands

| Command | Status | Description |
|---------|--------|-------------|
| `send <path> to <device>` | ✅ Implemented | Path-based transfer |
| `send` / `pick` / `browse` / `files` | ✅ Implemented | Open file navigator |
| `scan` | ✅ Implemented | Refresh LAN discovery |
| `pair <device>` | ✅ Implemented | Initiate pairing (shows passphrase) |
| `pair accept <code>` | ✅ Implemented | Arm receiver passphrase |
| `devices` / `ls` / `list` | ✅ Implemented | List discovered nodes |
| `identity` / `whoami` | ✅ Implemented | Local device info |
| `name <nickname>` | ✅ Implemented | Set LAN display name |
| `show transfers` / `transfers` | ✅ Implemented | Active transfer monitor |
| `cancel transfer <id>` | ✅ Implemented | Cancel by ID |
| `resume transfer <id>` | ⚠️ Partial | Unpauses in-flight transfer via `CancellationToken`; full reconnect resume uses checkpoints |
| `pause transfer <id>` | ✅ Implemented | Pauses chunk loop; sends `TransferPause` awareness on receiver |
| `stats` | ✅ Implemented | Network stats from DB |
| `help` / `?` | ✅ Implemented | Command reference |
| `clear` | ✅ Implemented | Clear event log |
| `history` | ✅ Implemented | Transfer history overlay (Esc to close) |
| `mute` / `unmute` | ✅ Implemented | Toggle audio |
| `theme <name>` | ✅ Implemented | Runtime theme switch (jarvis/tron/tactical/minimal) |
| `quit` / `exit` / `q` | ✅ Implemented | Exit |

**Aliases:** `ls`→devices, `transfer`→send, `exit`→quit

---

## 8. Configuration Reference

File: `~/.neuralink-terminal/config.toml`

All sections use `#[serde(default)]` — missing keys are backfilled on load via `load_or_create()`.

### `[device]` (top-level keys)

| Key | Default | Description |
|-----|---------|-------------|
| `device_id` | auto UUID | Unique device identifier |
| `device_nickname` | `{hostname}-{short_id}` | LAN display name |

### `[ui]`

| Key | Default | Description |
|-----|---------|-------------|
| `theme` | `jarvis` | `jarvis` \| `tron` \| `tactical` \| `minimal` |
| `show_scanlines` | `true` | CRT scanline overlay |
| `animation_fps` | `60` | TUI animation rate |
| `boot_animation` | `true` | Boot sequence on startup |

### `[network]`

| Key | Default | Description |
|-----|---------|-------------|
| `quic_port` | `47789` | QUIC listen port |
| `discovery_enabled` | `true` | Master discovery toggle |
| `mdns_enabled` | `true` | mDNS advertisement/browse |
| `multicast_enabled` | `true` | UDP multicast fallback |
| `bind_address` | `0.0.0.0` | QUIC bind address |

### `[audio]`

| Key | Default | Description |
|-----|---------|-------------|
| `enabled` | `true` | Master audio toggle |
| `volume` | `0.7` | 0.0–1.0 |
| `boot_sound` | `true` | Boot sequence SFX |
| `transfer_complete` | `true` | Completion chime |
| `scan_ping` | `true` | Discovery scan sound |
| `warnings` | `true` | Warning tones |
| `pairing_confirm` | `true` | Pairing success sound |

### `[transfer]`

| Key | Default | Description |
|-----|---------|-------------|
| `chunk_size` | `262144` (256 KB) | 64 KB–4 MB |
| `parallel_streams` | `8` | **Configured but not wired to sender yet** |
| `compression` | `true` | zstd per-chunk |
| `compression_level` | `3` | zstd level |
| `auto_accept_from_trusted` | `false` | Skip approval for trusted peers |
| `max_transfer_bytes` | `0` | 0 = unlimited |
| `picker_start_dir` | `"~"` | `"~"`, `"cwd"`, or absolute path |
| `show_hidden` | `false` | Show dotfiles in picker |
| `downloads_dir` | `"downloads"` | Relative to `~/.neuralink-terminal/` |

### `[security]`

| Key | Default | Description |
|-----|---------|-------------|
| `require_pairing` | `true` | Require pairing before transfer |
| `require_transfer_approval` | `true` | Y/N prompt on incoming offers |

---

## 9. Database Schema

SQLite file: `~/.neuralink-terminal/neuralink.db`

Migration: `crates/storage/migrations/001_initial.sql`, `002_chunk_checkpoints.sql`

### Tables

**`transfer_chunks`** — resumable transfer checkpoints (protocol v2)
- `transfer_id`, `file_index`, `chunk_index`, `checksum`, `completed_at`
- Primary key on `(transfer_id, file_index, chunk_index)`

**`transfers`** — transfer history and progress
- `id`, `name`, `direction`, `status`, `bytes_total`, `bytes_done`
- `peer_device_id`, `peer_name`, `checksum`, `started_at`, `completed_at`
- Index on `status`, `started_at`

**`trusted_devices`** — paired device fingerprints
- `device_id` (PK), `hostname`, `nickname`, `public_key_fingerprint`, `paired_at`

**`device_cache`** — last-seen peer metadata
- `device_id` (PK), `hostname`, `last_seen`, `metadata_json`

**`event_logs`** — structured event buffer for TUI log panel
- `id`, `level`, `message`, `created_at`

Repository API: `crates/storage/src/repository.rs`

---

## 10. Development Conventions

### Code Style
- **Formatting:** rustfmt, `max_width = 100` (`rustfmt.toml`)
- **Linting:** clippy with `-D warnings`, cognitive-complexity threshold 30 (`clippy.toml`)
- **Pre-commit:** `scripts/pre-commit` runs fmt check + clippy

### Patterns
- **Crate naming:** `neuralink-*` workspace crates, re-exported in root `Cargo.toml`
- **Errors:** `NeuralinkError` enum in `shared` with `thiserror`; per-crate `Result<T>` alias
- **State:** `Arc<parking_lot::RwLock<>>` for shared service state; UI state separate, synced each tick
- **Async:** Long I/O in `tokio::spawn`; TUI stays on main task with blocking `event::poll`
- **Config migration:** `load_or_create()` always rewrites config to persist new default keys

### Adding a Feature (Standard Workflow)

1. Define types in `crates/shared` if cross-cutting
2. Implement logic in the appropriate crate
3. Expose via command handler in `crates/core/src/runtime.rs`
4. Update UI in `crates/ui` if user-visible
5. Add tests in the crate's `tests/` or inline `#[cfg(test)]`
6. Update `docs/PROTOCOL.md` if wire format changes

### Cross-Compilation Example

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p neuralink-terminal
```

---

## 11. Testing & CI

### Automated Tests

```bash
cargo test --workspace                    # All tests
cargo test -p neuralink-transfer-engine   # Transfer + E2E
cargo test -p neuralink-protocol          # Codec roundtrip
cargo test -p neuralink-commands          # NL parser
cargo test -p neuralink-discovery         # mDNS parsing
```

### Test Coverage by Crate

| Crate | Tests | Coverage |
|-------|-------|----------|
| `protocol` | `codec.rs` unit | Frame encode/decode roundtrip |
| `commands` | `parser_test.rs` | NL command parsing |
| `shared` | `node_info_test.rs` | NodeInfo display/online logic |
| `config` | `legacy_config.rs` | Backward-compatible TOML loading |
| `discovery` | `discovery_test.rs` | mDNS parsing, duplicate detection |
| `transfer-engine` | `manifest.rs`, `resolve_peer_test.rs`, `receiver_test.rs`, `integration_test.rs` | Manifest, peer resolution, receiver |
| `transfer-engine` | **`quic_e2e.rs`** | **Full loopback QUIC send/receive (CI-critical)** |
| `ui` | `matrix.rs` unit | Matrix animation |

### CI (`.github/workflows/ci.yml`)

- **Triggers:** push/PR to `main` or `master`
- **Job `check` (ubuntu):** fmt → clippy → test → release build
- **Job `build-matrix`:** release build on ubuntu, macos, windows

### Release (`.github/workflows/release.yml`)

- **Triggers:** tags `v*`
- **Targets:** linux x86_64/aarch64, macOS x86_64/aarch64, Windows x86_64
- **Output:** tar.gz/zip + SHA256SUMS via GitHub Release

### Manual QA

Structured multi-machine LAN test matrix: [docs/TEST_REPORT.md](docs/TEST_REPORT.md)

---

## 12. Known Gaps & Technical Debt

| Gap | Location | Impact |
|-----|----------|--------|
| Resume reconnect from runtime | `runtime.rs` `Command::Resume` | Checkpoints persist; full reconnect flow not wired in TUI |
| TransferPause not sent from sender on pause | `sender.rs` | Receiver gets local pause state only |
| `themes_dir` unused | `config/paths.rs` | Reserved for custom theme TOML loading |
| TUI + async coupling complexity | `main.rs`, `runtime.rs` | Approval via `oneshot`, matrix overlay lifecycle |
| Duplicate `device_id` on LAN | `discovery/engine.rs` | Auto-regeneration + config rewrite; copying config between machines causes confusion |
| Minimum terminal 100×30 | docs | Below threshold uses Compact/Minimal layout modes |
| Logging guard `Box::leak` | `logging/lib.rs` | Intentional for process-lifetime flush (documented) |

### Recently completed (production hardening)

- **Protocol v2** — binary chunk side-channel (no base64 in JSON)
- **Parallel streams** — `parallel_streams` config wired in sender
- **Chunk checkpoints** — SQLite `transfer_chunks` + `resume_from` on accept
- **Cancel/pause** — `CancellationToken` + `AtomicBool` in transfer queue
- **History UI** — `history` command + overlay
- **Runtime theme** — `theme` command saves config immediately
- **QR pairing** — displayed during `pair` flow
- **Layout modes** — Full / Compact / Minimal based on terminal size
- **Release signing** — optional macOS/Windows steps in `release.yml`
- **Config cleanup** — removed dead `devices_file` path

---

## 13. Prioritized Improvement Backlog

### High impact

1. **Wire resume reconnect in runtime** — `Command::Resume` should look up peer, reconnect QUIC, and restart send with checkpoint skip-set
2. **Send TransferPause/Resume frames from sender** — notify peer when pause/resume toggled
3. **Load custom themes from `themes_dir`** — TOML theme files

### Medium impact

4. **Trusted-device auto-accept improvements** — skip matrix overlay for trusted peers
5. **Progress persistence across restarts** — save in-progress transfer metadata in SQLite
6. **Bandwidth throttling** — configurable send rate limit

### Polish

7. **Parallel stream E2E tests** — assert checksum with `parallel_streams = 2, 4`
8. **Mid-transfer disconnect E2E** — verify checkpoint resume after reconnect
9. **Terminal size unit tests** — layout mode transitions

---

## 14. Troubleshooting Quick Reference

### No Devices Discovered
- Same WiFi/LAN required (guest network isolation blocks discovery)
- Firewall: allow UDP **47788** and QUIC **47789**
- Run `scan` in command terminal
- Enable in config: `discovery_enabled`, `mdns_enabled`, `multicast_enabled`
- Some routers block mDNS — multicast fallback should still work

### Transfer Fails to Connect
- Verify peer shows online in discovery panel
- Confirm `quic_port` matches on both machines
- Check logs: `~/.neuralink-terminal/logs/neuralink.log`

### Pairing Issues
- Passphrases expire after **5 minutes**
- Receiver runs `pair accept <CODE>` **before** initiator connects
- Trusted devices persist in SQLite `trusted_devices` table

### Duplicate Device on LAN
- Never copy `config.toml` between machines — each needs unique `device_id`
- App auto-regenerates on collision but causes temporary discovery confusion

### TUI Glitches
- Resize terminal (layout recalculates on resize)
- Minimum recommended: **100×30** characters
- Use true-color terminal (Kitty, iTerm2, Windows Terminal, Warp)

### High CPU
- Lower `animation_fps` in config
- Disable scanlines: `show_scanlines = false`
- Mute: `mute` command or `[audio] enabled = false`

### Debug Mode
```bash
neuralink --debug
# or
RUST_LOG=debug neuralink
```

**Full guide:** [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md)

---

## 15. How to Ask Claude About This Project

Example prompts that work well with this codebase:

**Understanding:**
- "Walk me through the pairing flow from `pair` command to SQLite persistence"
- "How does the QUIC accept loop route incoming streams?"
- "Explain the manifest builder and how folders are streamed without zipping"

**Implementing:**
- "Wire up the `pause transfer` command in runtime.rs"
- "Add parallel chunk streams using the existing protocol stream ID constants"
- "Implement runtime theme switching for the `theme` command"
- "Add a SQLite migration for transfer chunk checkpoints"

**Improving:**
- "Design a binary framing format to replace base64 ChunkData"
- "What's the safest way to bump PROTOCOL_VERSION for a breaking change?"
- "Profile and reduce overhead in the chunk send path"
- "Add code signing to the GitHub release workflow"

**Debugging:**
- "Why would discovery show duplicate devices on the LAN?"
- "Transfer connects but chunks fail checksum — where to look?"
- "The matrix overlay doesn't dismiss — trace the UI state machine"

---

## 16. Documentation Index

| Document | Description |
|----------|-------------|
| [README.md](README.md) | User-facing quick start, features, usage table |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Crate responsibilities, security model, data flow |
| [docs/PROTOCOL.md](docs/PROTOCOL.md) | Wire protocol v1: frames, streams, discovery, resumability |
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | Workspace layout, common tasks, feature workflow |
| [docs/SETUP.md](docs/SETUP.md) | Installation and first-run setup |
| [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md) | Release binaries, cross-platform install notes |
| [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md) | Common issues and fixes |
| [docs/TEST_REPORT.md](docs/TEST_REPORT.md) | Manual QA test matrix template |

---

## Key Constants Reference

```rust
// crates/shared/src/lib.rs
PROTOCOL_VERSION = 2
MULTICAST_ADDR = "239.255.77.88"
MULTICAST_PORT = 47788
DEFAULT_QUIC_PORT = 47789
CHUNK_SIZE_DEFAULT = 256 * 1024   // 256 KB
CHUNK_SIZE_MIN = 64 * 1024
CHUNK_SIZE_MAX = 4 * 1024 * 1024  // 4 MB
MAX_PARALLEL_STREAMS = 8
```

---

*Last updated for workspace version 0.1.0. When making significant architectural changes, update this file alongside the relevant docs.*
