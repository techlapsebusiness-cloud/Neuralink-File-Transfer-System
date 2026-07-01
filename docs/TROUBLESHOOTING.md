# Troubleshooting

## No devices discovered

1. Ensure all machines are on the **same WiFi/LAN** (no guest isolation).
2. Check firewall allows UDP `47788` and TCP/UDP `47789`.
3. Enable discovery in `~/.neuralink-terminal/config.toml`:
   ```toml
   [network]
   discovery_enabled = true
   mdns_enabled = true
   multicast_enabled = true
   ```
4. Run `scan` in the command terminal.
5. Some routers block mDNS — multicast fallback should still work.

## Transfer fails to connect

- Verify peer is online in the discovery panel.
- Confirm QUIC port matches (`quic_port` in config).
- Check logs: `~/.neuralink-terminal/logs/neuralink.log`

## Pairing issues

- Passphrases expire after 5 minutes.
- Run `pair <device>` on the receiving machine and share the code.
- Trusted devices persist in SQLite (`trusted_devices` table).

## TUI rendering glitches

- Resize terminal — layout recalculates on resize events.
- Minimum recommended size: 100×30 characters.
- Use a true-color capable terminal (Warp, Kitty, iTerm2, Windows Terminal).
- NEURALINK paints its own dark Jarvis background; you should see the blue HUD even on light terminal profiles. If colors still look wrong, enable true-color (`COLORTERM=truecolor`) or switch to a dark profile.
- On **macOS Terminal.app**, the default light profile used to make the HUD look white/washed out before background fill; a dark profile is still recommended for best contrast.

## File picker (F10) on Linux

- After selecting files with **Space**, press **F10** to choose a target device, or **Ctrl+Enter** if your terminal does not deliver F10 reliably.
- **Esc** returns to the file navigator; while connecting, **Esc** cancels the uplink.
- Unpaired devices show `[unpaired]` in the device list — run `pair <device>` before sending.

## Pairing errors in the HUD

- If you send to an unpaired peer, the error appears in the **EVENT LOG** panel; the TUI stays open (it no longer exits to a plain white terminal screen).

## High CPU usage

- Lower `animation_fps` in config.
- Pause discovery when idle: `scan stop` command
- Mute audio: `mute` command or `[audio] enabled = false`

## Debug mode

```bash
neuralink --debug
# or
RUST_LOG=debug neuralink
```
