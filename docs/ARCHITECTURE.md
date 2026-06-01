# Architecture

## Overview

NEURALINK Terminal Transfer is a modular Rust monorepo. A single binary (`neuralink`) runs a full-screen TUI while background Tokio tasks handle discovery, QUIC I/O, and transfers.

## Data Flow

```mermaid
flowchart TB
    subgraph UI
        TUI[ratatui HUD]
        CMD[Command Parser]
    end
    subgraph Core
        RT[NeuralinkRuntime]
        ST[SharedState]
    end
    subgraph Network
        DISC[mDNS + Multicast]
        QUIC[quinn QUIC]
        TLS[rustls]
    end
    subgraph Transfer
        ENG[Transfer Engine]
        MAN[Manifest Builder]
    end
    subgraph Persist
        SQL[(SQLite)]
        CFG[~/.neuralink-terminal]
    end
    TUI --> CMD --> RT
    RT --> ST
    RT --> DISC
    RT --> QUIC
    QUIC --> TLS
    RT --> ENG
    ENG --> MAN
    RT --> SQL
    RT --> CFG
```

## Crate Responsibilities

| Crate | Role |
|-------|------|
| `shared` | Domain types, errors, constants |
| `config` | TOML settings, paths, themes |
| `logging` | tracing subscriber + rotating files |
| `storage` | sqlx SQLite + migrations |
| `security` | rcgen TLS identity, pairing manager |
| `protocol` | JSON length-prefixed frames |
| `network` | quinn server/client |
| `discovery` | mdns-sd + UDP multicast beacons |
| `transfer-engine` | Manifest walk, chunk sender, queue |
| `commands` | Natural language CLI parsing |
| `audio` | Optional rodio tones |
| `ui` | HUD layout, boot, widgets |
| `core` | Wires all services together |
| `terminal-client` | crossterm event loop |

## Security Model

1. All QUIC connections use TLS (rustls).
2. Device identity: self-signed cert in `~/.neuralink-terminal/keys/`.
3. Pairing establishes trust; fingerprint stored in SQLite.
4. Transfer offers require acceptance (configurable).
5. Chunk checksums: BLAKE3 per chunk.

## Performance Targets

- Chunked streaming (default 256KB)
- Optional zstd per-chunk compression
- ~60fps TUI tick (16ms)
- Release profile: LTO thin, single codegen unit
