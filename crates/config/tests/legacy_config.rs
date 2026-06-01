use neuralink_config::{load_or_create, TransferSettings};
use std::fs;
use tempfile::TempDir;

/// Older configs omit transfer fields added after v0.1.0 file-picker work.
#[test]
fn loads_legacy_transfer_section_without_new_fields() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(
        &path,
        r#"
[ui]
theme = "jarvis"
show_scanlines = true
animation_fps = 60
boot_animation = true

[network]
quic_port = 47789
discovery_enabled = true
mdns_enabled = true
multicast_enabled = true
bind_address = "0.0.0.0"

[audio]
enabled = true
volume = 0.7
boot_sound = true
transfer_complete = true
scan_ping = true
warnings = true
pairing_confirm = true

[transfer]
chunk_size = 262144
parallel_streams = 8
compression = true
compression_level = 3
auto_accept_from_trusted = false

[security]
require_pairing = true
require_transfer_approval = true
"#,
    )
    .unwrap();

    let settings = load_or_create(&path).expect("legacy config should load");
    assert_eq!(settings.transfer.max_transfer_bytes, 0);
    assert_eq!(settings.transfer.picker_start_dir, "~");
    assert_eq!(settings.transfer.downloads_dir, "downloads");
    assert!(!settings.transfer.show_hidden);

    let written = fs::read_to_string(&path).unwrap();
    assert!(written.contains("max_transfer_bytes"));
}
