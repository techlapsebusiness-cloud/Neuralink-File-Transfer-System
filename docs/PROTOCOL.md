# Transfer Protocol

**Version:** 1  
**Transport:** QUIC (encrypted)  
**Framing:** 4-byte big-endian length + JSON payload

## Streams

| ID | Purpose |
|----|---------|
| 0 | Control (handshake, manifest, acks) |
| 1+ | Parallel data (future) |

## Frame Types

| Frame | Direction | Description |
|-------|-----------|-------------|
| `Hello` | → | Protocol version, device ID, fingerprint |
| `HelloAck` | ← | Accept/reject |
| `PairRequest` | → | Pairing with passphrase |
| `PairResponse` | ← | Trust result |
| `TransferOffer` | → | Manifest + transfer ID |
| `TransferAccept` | ← | Resume checkpoints |
| `ChunkData` | → | Descriptor + base64 payload |
| `ChunkAck` | ← | Per-chunk confirmation |
| `TransferComplete` | → | Final BLAKE3 checksum |
| `Heartbeat` | ↔ | Keepalive |

## Folder Transfer

Folders are **not** zipped. The sender walks the tree and emits:

1. `TransferOffer` with `TransferManifest` (file list + sizes)
2. Sequential `ChunkData` frames per file chunk
3. `TransferComplete` with aggregate checksum

## Resumability

`TransferAccept` may include `resume_from: Vec<ChunkDescriptor>` listing completed chunks. The sender skips those offsets on retry.

## Discovery

- **mDNS:** `_neuralink._udp.local.`
- **Multicast:** `239.255.77.88:47788`
- **QUIC default port:** `47789`

Properties: `device_id`, `hostname`, `nickname`, `os`, `version`, `quic_port`.

mDNS service instance names use `{short_device_id}-{hostname}` to stay unique on the LAN.
