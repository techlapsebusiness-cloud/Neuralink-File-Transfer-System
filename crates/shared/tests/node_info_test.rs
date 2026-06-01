use chrono::Utc;
use neuralink_shared::{DeviceId, NodeInfo, OSType, TransferCapabilities};

fn sample_node(hostname: &str, nickname: Option<&str>, ip: &str) -> NodeInfo {
    let device_id = DeviceId::new();
    NodeInfo {
        device_id,
        hostname: hostname.into(),
        nickname: nickname.map(|s| s.into()),
        os: OSType::Linux,
        app_version: "0.1.0".into(),
        quic_port: 47789,
        addresses: vec![ip.into()],
        capabilities: TransferCapabilities::default(),
        encryption_support: true,
        last_seen: Utc::now(),
    }
}

#[test]
fn list_label_includes_ip_and_short_id() {
    let node = sample_node("workstation", Some("Jarvis-Laptop"), "192.168.1.42");
    let label = node.list_label();
    assert!(label.contains("Jarvis-Laptop"));
    assert!(label.contains("192.168.1.42"));
    assert!(label.contains("id:"));
    assert!(label.contains("QUIC:47789"));
}

#[test]
fn primary_ip_skips_loopback() {
    let mut node = sample_node("host", None, "192.168.1.10");
    node.addresses = vec!["127.0.0.1".into(), "192.168.1.10".into()];
    assert_eq!(node.primary_ip(), "192.168.1.10");
}

#[test]
fn display_name_falls_back_to_hostname() {
    let node = sample_node("akkoo-ms7c95", None, "10.0.0.5");
    assert_eq!(node.display_name(), "akkoo-ms7c95");
}
