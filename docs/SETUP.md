# Setup Guide

## Install Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup default stable
```

## Build from source

```bash
git clone <repository-url>
cd File-Transfer-System
cargo build --release -p neuralink-terminal
```

Binary: `target/release/neuralink`

## Install to PATH

```bash
./scripts/install.sh
# or custom location:
INSTALL_DIR=/usr/local/bin ./scripts/install.sh
```

## First run

```bash
neuralink
```

On first launch the app creates:

```
~/.neuralink-terminal/
├── config.toml
├── neuralink.db
├── keys/
│   ├── device.crt
│   └── device.key
└── logs/
```

## Network requirements

| Port | Protocol | Purpose |
|------|----------|---------|
| 47788 | UDP | Multicast discovery |
| 47789 | UDP/TCP | QUIC transfers |

Allow these through host firewalls on all participating machines.

## Two-machine test

1. Connect both machines to the same WiFi.
2. Run `neuralink` on each.
3. Wait for boot sequence (~1s).
4. Type `devices` — peers should appear.
5. On machine A: `pair machine-b-hostname`
6. On machine B: enter the displayed passphrase when prompted.
7. Transfer via path: `send /path/to/file to machine-b-hostname`  
   Or use the **file navigator**: press **F2**, select files/folders with **Space**, **F10**, pick target device, **Enter**.

Received files are saved under `~/.neuralink-terminal/downloads/<transfer_id>/`.

## File navigator (F2)

1. Press **F2** on the dashboard (or type `pick` / bare `send`).
2. Navigate with **↑/↓**, **Enter** to enter folders, **Backspace** for parent.
3. **Space** toggles selection; **a** selects all in folder; **c** clears.
4. **F10** confirms → choose target device → **Enter** to start.
5. Full-screen **Matrix** overlay shows progress on sender and receiver.

## Transfer size limits

In `config.toml`:

```toml
[transfer]
max_transfer_bytes = 0      # 0 = unlimited (multi-GB supported)
chunk_size = 262144         # 256 KB chunks
picker_start_dir = "~"      # or "cwd"
show_hidden = false
downloads_dir = "downloads"
```

## Options

```
neuralink --help
neuralink --debug          # verbose logging
neuralink --no-boot        # skip boot animation
```
