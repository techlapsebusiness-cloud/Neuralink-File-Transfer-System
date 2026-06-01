# Distribution Guide — NEURALINK Terminal Transfer

Complete guide to **build, package, install, and run** NEURALINK on **Linux, macOS, and Windows** so you can distribute it to multiple machines and test real LAN transfers.

---

## What you are distributing

NEURALINK is a **full-screen terminal application (TUI)**. It is not a double-click GUI app — it runs inside a terminal emulator:

| Platform | Recommended terminal |
|----------|-------------------|
| Linux | Kitty, GNOME Terminal, Konsole, Alacritty |
| macOS | Terminal.app, iTerm2, Warp |
| Windows | **Windows Terminal** (required for good TUI support) |

Each machine gets a single binary (`neuralink` / `neuralink.exe`). On first run it creates its own config and identity under:

| OS | Data directory |
|----|----------------|
| Linux / macOS | `~/.neuralink-terminal/` |
| Windows | `%USERPROFILE%\.neuralink-terminal\` |

**Important:** Every device must have a **unique `device_id`**. Do not copy the entire `~/.neuralink-terminal/` folder between machines — only copy the **binary**.

**Protocol:** All peers must run the **same app version** (currently protocol v2). Mixed old/new builds will fail at handshake.

---

## Quick start — three ways to get the app on a device

| Method | Best for | Rust required? |
|--------|----------|----------------|
| [GitHub Release download](#method-1-download-from-github-releases) | Testers, end users | No |
| [Build on each machine](#method-2-build-on-each-target-machine) | Dev testing, same OS as build host | Yes |
| [Build once, copy binary](#method-3-build-once-copy-to-other-machines) | LAN lab with one build machine | Yes (on build machine only) |

---

## Method 1: Download from GitHub Releases

Official builds are published when a maintainer pushes a tag like `v0.1.0`.

### Download

Go to [GitHub Releases](https://github.com/neuralink-terminal/transfer/releases) and pick the archive for your CPU:

| Platform | File |
|----------|------|
| Linux x86_64 | `neuralink-<version>-linux-x86_64.tar.gz` |
| Linux ARM64 (Raspberry Pi, etc.) | `neuralink-<version>-linux-aarch64.tar.gz` |
| macOS Intel | `neuralink-<version>-macos-x86_64.tar.gz` |
| macOS Apple Silicon (M1/M2/M3) | `neuralink-<version>-macos-aarch64.tar.gz` |
| Windows x86_64 | `neuralink-<version>-windows-x86_64.zip` |

Verify integrity (optional):

```bash
# Linux / macOS — compare with SHA256SUMS from the release page
sha256sum -c SHA256SUMS
```

### Install on Linux

```bash
# Extract anywhere you like, e.g. ~/Apps/neuralink
mkdir -p ~/Apps/neuralink
tar -xzf neuralink-*-linux-x86_64.tar.gz -C ~/Apps/neuralink
chmod +x ~/Apps/neuralink/neuralink

# Run
~/Apps/neuralink/neuralink
```

**Add to PATH (optional):**

```bash
mkdir -p ~/.local/bin
cp ~/Apps/neuralink/neuralink ~/.local/bin/
# Ensure ~/.local/bin is in your shell PATH, then:
neuralink
```

### Install on macOS

```bash
mkdir -p ~/Applications/neuralink
tar -xzf neuralink-*-macos-aarch64.tar.gz -C ~/Applications/neuralink
chmod +x ~/Applications/neuralink/neuralink

# If Gatekeeper blocks the binary (unsigned builds):
xattr -cr ~/Applications/neuralink/neuralink

~/Applications/neuralink/neuralink
```

**Double-click launcher (optional):** create `~/Applications/neuralink/Neuralink.command`:

```bash
#!/bin/bash
cd "$(dirname "$0")"
./neuralink
```

Then `chmod +x Neuralink.command` and open it from Finder (opens Terminal and starts the app).

### Install on Windows

1. Unzip `neuralink-*-windows-x86_64.zip` to e.g. `C:\Users\<you>\AppData\Local\Programs\neuralink\`
2. Open **Windows Terminal** or PowerShell
3. Run:

```powershell
cd $env:LOCALAPPDATA\Programs\neuralink
.\neuralink.exe
```

If SmartScreen warns about an unsigned app: **More info → Run anyway**.

**Add to PATH (optional):** run from the repo after building, or manually add the folder to User PATH in Settings → System → Environment Variables.

**Desktop shortcut (optional):** Right-click `neuralink.exe` → Send to → Desktop. Edit shortcut target to:

```
wt.exe -p "Command Prompt" -- cd /d C:\Users\<you>\AppData\Local\Programs\neuralink && neuralink.exe
```

(Adjust path; `wt.exe` is Windows Terminal.)

---

## Method 2: Build on each target machine

Use this when you want the latest source on every device without cross-compiling.

### Prerequisites (all platforms)

1. Install Rust: https://rustup.rs  
2. Clone the repo:

```bash
git clone <your-repo-url> File-Transfer-System
cd File-Transfer-System
```

### Linux — build and install

```bash
# Build release binary
cargo build --release -p neuralink-terminal

# Binary location
./target/release/neuralink

# Install to ~/.local/bin (recommended)
./scripts/install.sh

# Or custom location
INSTALL_DIR=/usr/local/bin ./scripts/install.sh
```

### macOS — build and install

```bash
cargo build --release -p neuralink-terminal
./target/release/neuralink

# Manual install
mkdir -p ~/Applications/neuralink
cp target/release/neuralink ~/Applications/neuralink/
```

### Windows — build and install

```powershell
cd File-Transfer-System
cargo build --release -p neuralink-terminal

# Installs to %LOCALAPPDATA%\Programs\neuralink and adds to user PATH
.\scripts\install.ps1
```

---

## Method 3: Build once, copy to other machines

Build on one machine, then copy the **binary only** to others on your LAN (USB drive, `scp`, shared folder, etc.).

### Package on the build machine (Linux/macOS)

From the repo root:

```bash
./scripts/package.sh
# Optional: pass version explicitly
./scripts/package.sh 0.1.0
```

Output in `dist/`:

```
dist/neuralink-<version>-<target-triple>.tar.gz
dist/neuralink              # standalone binary
dist/README.txt
dist/SHA256SUMS.txt
```

Copy the `.tar.gz` or raw `neuralink` binary to each Linux/macOS test device.

### Cross-compile (advanced)

Build for another OS from your dev machine:

```bash
# Linux → Windows (GNU toolchain)
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p neuralink-terminal
# Output: target/x86_64-pc-windows-gnu/release/neuralink.exe

# Linux → macOS (requires osxcross or build on a Mac)
# Easiest: use GitHub Actions release artifacts or build natively on each Mac.

# Linux x86_64 → Linux ARM64
rustup target add aarch64-unknown-linux-gnu
cargo install cross --locked   # once
cross build --release --target aarch64-unknown-linux-gnu -p neuralink-terminal
```

### Copy to test devices over the network

```bash
# From build machine — send Linux binary to a test laptop
scp dist/neuralink user@192.168.1.50:~/neuralink
ssh user@192.168.1.50 'chmod +x ~/neuralink && ~/neuralink'
```

On Windows, use WinSCP, `scp` from OpenSSH, or a shared SMB folder.

---

## Network and firewall (required for multi-device testing)

All test machines must be on the **same LAN or WiFi** (not guest/isolated networks).

| Port | Protocol | Purpose |
|------|----------|---------|
| **47788** | UDP | mDNS + multicast discovery |
| **47789** | UDP/TCP | QUIC encrypted transfers |

### Linux — allow ports

**ufw:**

```bash
sudo ufw allow 47788/udp
sudo ufw allow 47789/udp
sudo ufw allow 47789/tcp
```

**firewalld:**

```bash
sudo firewall-cmd --permanent --add-port=47788/udp
sudo firewall-cmd --permanent --add-port=47789/udp
sudo firewall-cmd --permanent --add-port=47789/tcp
sudo firewall-cmd --reload
```

### macOS — allow incoming connections

System Settings → Network → Firewall → Options → allow `neuralink`, or temporarily disable firewall for lab testing.

### Windows — allow ports

Run PowerShell **as Administrator**:

```powershell
New-NetFirewallRule -DisplayName "NEURALINK Discovery" -Direction Inbound -Protocol UDP -LocalPort 47788 -Action Allow
New-NetFirewallRule -DisplayName "NEURALINK QUIC" -Direction Inbound -Protocol UDP -LocalPort 47789 -Action Allow
New-NetFirewallRule -DisplayName "NEURALINK QUIC TCP" -Direction Inbound -Protocol TCP -LocalPort 47789 -Action Allow
```

---

## Multi-device test workflow (end-to-end)

Use this checklist to validate the app works as a real distributed system.

### Step 1 — Install on at least two devices

Example lab:

| Device | OS | Install method |
|--------|-----|----------------|
| laptop-a | Linux | `./scripts/install.sh` |
| laptop-b | Windows | Release zip + PATH |
| mac-mini | macOS | Release tar.gz |

On **each** machine, run once:

```bash
neuralink --no-boot    # faster for testing
# or
neuralink
```

Confirm you see the HUD boot sequence and command prompt.

### Step 2 — Verify identity is unique

On each machine, type:

```
identity
```

Each must show a **different `device_id`**. If two machines show the same ID (e.g. you copied config), on one machine:

1. Stop neuralink
2. Edit `~/.neuralink-terminal/config.toml` (or Windows equivalent)
3. Delete the `device_id` line (or the whole file for a fresh start)
4. Restart — a new UUID is generated automatically

### Step 3 — Discovery

1. Connect all devices to the **same WiFi**
2. On each: type `scan` or wait ~30 seconds
3. Type `devices` — every machine should list the others

If empty: see [Troubleshooting](#troubleshooting).

### Step 4 — Pair (one-time trust)

On **receiver** (machine B):

```
pair accept READY
```

On **sender** (machine A):

```
pair laptop-b-hostname
```

Follow the passphrase / QR on screen. On B, when prompted, run:

```
pair accept XXXX-XXXX
```

(use the code shown on A). Repeat for each pair of machines you want to test.

### Step 5 — Transfer a file

**Option A — file picker (easiest):**

1. Press **F2** on sender
2. Select file(s) with **Space**, **F10** (or **Ctrl+Enter** on Linux if F10 is not recognized) to confirm
3. Pick target device — `[paired]` / `[unpaired]` labels show trust status — **Enter** to send
4. On receiver: **Y** to accept (unless auto-accept for trusted peers)

**Option B — command line:**

```
send /path/to/file.txt to laptop-b-hostname
```

Received files appear at:

```
~/.neuralink-terminal/downloads/<transfer-id>/
```

### Step 6 — Cross-platform matrix

Test at least these pairs (see also [TEST_REPORT.md](TEST_REPORT.md)):

| From | To | Pass? |
|------|-----|-------|
| Linux | Linux | ☐ |
| Linux | macOS | ☐ |
| Linux | Windows | ☐ |
| macOS | Windows | ☐ |

Verify with checksum:

```bash
# Linux / macOS
sha256sum original.bin ~/.neuralink-terminal/downloads/*/original.bin
```

```powershell
# Windows
Get-FileHash original.bin
Get-FileHash $env:USERPROFILE\.neuralink-terminal\downloads\*\original.bin
```

---

## Making it feel like an “app” on each platform

### Linux — desktop entry

Create `~/.local/share/applications/neuralink.desktop`:

```ini
[Desktop Entry]
Name=NEURALINK Terminal Transfer
Comment=LAN encrypted file transfer
Exec=/home/YOU/.local/bin/neuralink
Icon=utilities-terminal
Terminal=true
Type=Application
Categories=Network;FileTransfer;
```

Replace `Exec=` with your binary path. It appears in the app launcher and opens a terminal.

### macOS — Automator / .command

Use the `Neuralink.command` script from [Install on macOS](#install-on-macos) above, or create an Automator “Application” that runs a shell script:

```bash
/open -a Terminal /Users/YOU/Applications/neuralink/Neuralink.command
```

### Windows — pinned shortcut

1. Create shortcut to Windows Terminal with arguments:

```
wt.exe new-tab -- cd /d C:\Users\YOU\AppData\Local\Programs\neuralink && neuralink.exe
```

2. Pin to Start or Taskbar.

---

## Maintainer: publish a GitHub Release

Automated builds run on tag push `v*`:

```bash
git tag v0.1.0
git push origin v0.1.0
```

GitHub Actions (`.github/workflows/release.yml`) builds all five targets and uploads assets to the Release page.

### Optional code signing

When repository secrets are configured, macOS and Windows binaries are signed automatically:

| Secret | Purpose |
|--------|---------|
| `MACOS_CERTIFICATE` | Base64-encoded `.p12` from Keychain Access |
| `MACOS_CERTIFICATE_PWD` | Export password for the `.p12` |
| `MACOS_IDENTITY` | codesign identity (e.g. `Developer ID Application: …`) |
| `APPLE_ID` | Apple ID for notarization |
| `APPLE_APP_PASSWORD` | App-specific password |
| `APPLE_TEAM_ID` | Apple Team ID |
| `WINDOWS_CERTIFICATE` | Base64-encoded `.pfx` |
| `WINDOWS_CERTIFICATE_PWD` | PFX password |

Export macOS cert: Keychain Access → certificate → Export → `.p12` → `base64 -i cert.p12 | pbcopy`.

Without secrets, builds are **unsigned** — testers use `xattr -cr` (macOS) or “Run anyway” (Windows).

---

## Troubleshooting

| Problem | What to try |
|---------|-------------|
| Peers not visible | Same subnet; disable guest/AP isolation; allow UDP 47788/47789; run `scan` |
| Same device name on all machines | Run `identity` — each needs unique `device_id`; never copy `config.toml` between machines |
| Peer missing after copy-paste install | Delete `device_id` in config on one machine and restart |
| Protocol / handshake error | Ensure **same version** on all devices (protocol v2) |
| QUIC / TLS errors | Delete `keys/` folder and re-pair |
| Transfer rejected | On receiver: `pair accept <code>` before sender connects |
| macOS “damaged” or blocked | `xattr -cr /path/to/neuralink` |
| Windows SmartScreen | More info → Run anyway, or use signed release |
| TUI broken / garbled | Use Windows Terminal; terminal size at least 80×24 (100×30 recommended) |
| High CPU on weak hardware | In `config.toml`: lower `animation_fps`, set `show_scanlines = false` |

Debug logging:

```bash
neuralink --debug
# or
RUST_LOG=debug neuralink
```

Logs: `~/.neuralink-terminal/logs/neuralink.log.*`

---

## File layout reference

After first run on any device:

```
~/.neuralink-terminal/
├── config.toml          # Settings (theme, ports, transfer limits)
├── neuralink.db         # Transfer history, trusted devices
├── keys/
│   ├── device.crt       # TLS identity (auto-generated)
│   └── device.key
├── logs/
│   └── neuralink.log.*
└── downloads/
    └── <transfer-id>/   # Received files
```

---

## Related docs

| Document | Contents |
|----------|----------|
| [SETUP.md](SETUP.md) | First run, config, file picker |
| [TEST_REPORT.md](TEST_REPORT.md) | Manual QA checklist template |
| [TROUBLESHOOTING.md](TROUBLESHOOTING.md) | Detailed fixes |
| [README.md](../README.md) | Feature overview and commands |

---

## Summary checklist — distribute to N test devices

1. ☐ Build or download the correct binary for each OS/CPU  
2. ☐ Install binary only — **do not** copy `~/.neuralink-terminal/` between machines  
3. ☐ Open firewall ports 47788 and 47789 on every machine  
4. ☐ Connect all devices to the same LAN  
5. ☐ Run `identity` on each — confirm unique `device_id`  
6. ☐ Pair devices (`pair` / `pair accept`)  
7. ☐ Transfer via **F2** or `send … to …`  
8. ☐ Verify file checksum on receiver  
9. ☐ Repeat across Linux / macOS / Windows combinations  

You now have a working multi-device LAN file-transfer lab.
