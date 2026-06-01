# Manual test report — NEURALINK Terminal Transfer

Use this template after Phase 1 fixes are deployed. Run tests on real hardware on the same WiFi (firewall: UDP **47788**, QUIC **47789**).

## Environment

| Field | Device A | Device B | Device C (optional) |
|-------|----------|----------|---------------------|
| OS | | | |
| CPU arch | | | |
| App version / tag | | | |
| Network (SSID) | | | |
| Date | | | |

## Automated (CI)

| ID | Test | Status | Notes |
|----|------|--------|-------|
| CI-1 | `cargo test --workspace` | | |
| CI-2 | `quic_e2e` loopback send/receive | | `crates/transfer-engine/tests/quic_e2e.rs` |

## Manual matrix

| ID | Scenario | Steps | Pass | Notes |
|----|----------|-------|------|-------|
| T1 | Cold start | Run `neuralink` on A and B | ☐ | |
| T2 | Discovery | `devices` / wait 30s | ☐ | |
| T3 | Pairing | `pair <host>` on A; `pair accept <code>` on B | ☐ | |
| T4 | Single file | F2 → 10 MB file → B → Enter | ☐ | `sha256sum` match |
| T5 | Folder | F2 → folder 50+ files | ☐ | Tree under `downloads/<id>/` |
| T6 | Large file | 1–5 GB file | ☐ | RAM stable |
| T7 | Multi-select | 3 files + 1 folder | ☐ | |
| T8 | Reject | B press **N** on incoming | ☐ | Sender shows failure |
| T9 | Re-pair | Revoke trust in DB / re-pair | ☐ | |
| T10 | Cross-OS | Linux↔macOS, macOS↔Windows, Linux↔Windows | ☐ | |
| T11 | Interruption | Kill sender mid-transfer | ☐ | Document behavior |
| T12 | Config cap | Set `max_transfer_bytes` | ☐ | Blocked with message |

## OS pair results

### Linux ↔ Linux

- Transfer ID:
- Duration / throughput:
- Pass/Fail:
- Log excerpt:

### Linux ↔ macOS

- Pass/Fail:
- Notes:

### Linux ↔ Windows

- Pass/Fail:
- Notes:

### macOS ↔ Windows

- Pass/Fail:
- Notes:

## Verification commands

```bash
sha256sum <original> ~/.neuralink-terminal/downloads/<id>/<file>
ls -la ~/.neuralink-terminal/downloads/
tail -50 ~/.neuralink-terminal/logs/neuralink.log
```

## Sign-off

| Role | Name | Date | Result |
|------|------|------|--------|
| Tester | | | |
| Release tag | | | |
