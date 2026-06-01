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

## High CPU usage

- Lower `animation_fps` in config.
- Disable scanlines: `show_scanlines = false`
- Mute audio: `mute` command or `[audio] enabled = false`

## Debug mode

```bash
neuralink --debug
# or
RUST_LOG=debug neuralink
```
