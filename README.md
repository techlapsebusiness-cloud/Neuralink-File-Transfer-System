                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      # NEURALINK Terminal Transfer

**Project Codename:** NEURALINK TERMINAL TRANSFER

A production-grade, cinematic terminal-based LAN file transfer system. Encrypted peer-to-peer transfers over QUIC with mDNS + multicast discovery, resumable chunked streaming, and a JARVIS-inspired tactical HUD.

```
┌────────────────────────────────────────────┐
│ NEURALINK TERMINAL TRANSFER SYSTEM         │
├────────────────────────────────────────────┤
│ STATUS │ DISCOVERY │ TRANSFERS │ LOG │ CMD │
└────────────────────────────────────────────┘
```

## Features

- **Cinematic TUI** — ratatui HUD with boot sequence, animated discovery status, live stats
- **QUIC + TLS** — quinn + rustls, multiplexed encrypted streams
- **LAN Discovery** — mDNS (`_neuralink._udp.local.`) + UDP multicast fallback
- **Resumable transfers** — chunked file-by-file streaming (no folder zip)
- **Pairing** — passphrase + trusted device persistence (SQLite)
- **Natural commands** — `send movie.mp4 to workstation`
- **File navigator** — multi-select picker (F2), no paths to type
- **Matrix transfer view** — full-screen send/receive animation on both peers
- **Folders & huge files** — recursive streaming, no zip step
- **Cross-platform** — Linux, macOS, Windows

## Quick Start

### Prerequisites

- Rust 1.75+ ([rustup](https://rustup.rs))

### Install

```bash
git clone <repo-url> File-Transfer-System
cd File-Transfer-System
./scripts/install.sh
```

Or run directly:

```bash
cargo run -p neuralink-terminal --release
```

### Usage

| Command / Key | Description |
|---------------|-------------|
| **F2** or `pick` / `send` | Start share wizard — pick device (1-9), then files |
| `send ./data to laptop` | Transfer file/folder by path (direct, no wizard) |
| `scan` | Refresh LAN discovery (discovery pulse) |
| `scan start` / `scan resume` | Resume discovery service |
| `scan stop` | Pause discovery service |
| `pair rog-laptop` | Start pairing (passphrase shown) |
| `pair accept CODE` | On receiver: arm passphrase before initiator connects |
| `devices` | List discovered nodes |
| `show transfers` | Active transfer monitor |
| `cancel transfer 2` | Cancel by ID |
| `stats` | Network statistics |
| `help` | Command reference |
| `Ctrl+C` / `Esc` | Quit (dashboard) |

**Share wizard:** **F2** → press **1-9** to pick device → file navigator opens → **F10** review → **x** remove · **F2** add more · **F10** share

**File navigator:** `↑/↓` move · `Space` toggle · `Enter` open dir · **F10** review · `a` select all · `c` clear

**Matrix overlay:** appears automatically during send/receive; `Esc` when complete

### Transfer limits

| Limit | Default |
|-------|---------|
| Max file/folder size | **Unlimited** (`max_transfer_bytes = 0`) |
| Chunk size | 256 KB (configurable up to 4 MB) |
| Protocol frame | 16 MB max per JSON frame |

Set `max_transfer_bytes` in `~/.neuralink-terminal/config.toml` to cap total transfer size.

### Configuration

Stored in `~/.neuralink-terminal/`:

| Path | Purpose |
|------|---------|
| `config.toml` | Settings, theme, audio, network |
| `neuralink.db` | Transfer history, trusted devices |
| `keys/` | TLS device identity |
| `logs/` | Rotating structured logs |

## Architecture

```
apps/terminal-client     # Binary entry + TUI loop
crates/
  core/                  # Orchestration
  ui/                    # ratatui HUD
  discovery/             # mDNS + multicast
  network/               # QUIC (quinn)
  transfer-engine/       # Chunked streaming
  protocol/              # Wire frames
  security/              # TLS + pairing
  storage/               # SQLite (sqlx)
  commands/              # NL parser
  config/                # TOML + themes
  audio/                 # rodio SFX
  logging/               # tracing
  shared/                # Types + errors
```

See [docs/SETUP.md](docs/SETUP.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/PROTOCOL.md](docs/PROTOCOL.md), and [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md) for release binaries.

## Development

```bash
cargo build --workspace
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
```

## License

MIT
