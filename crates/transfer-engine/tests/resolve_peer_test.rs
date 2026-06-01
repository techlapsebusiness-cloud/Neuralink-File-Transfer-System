use chrono::Utc;
use neuralink_shared::{DeviceId, NeuralinkError, NodeInfo, OSType, TransferCapabilities};
use neuralink_transfer_engine::TransferEngine;

fn node(hostname: &str, nickname: Option<&str>, ip: &str) -> NodeInfo {
    NodeInfo {
        device_id: DeviceId::new(),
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
fn resolve_peer_by_ip() {
    let nodes = vec![node("host-a", None, "192.168.1.10")];
    let peer = TransferEngine::resolve_peer(&nodes, "192.168.1.10").unwrap();
    assert_eq!(peer.primary_ip(), "192.168.1.10");
}

#[test]
fn resolve_peer_ambiguous_hostname() {
    let nodes = vec![
        node("akkoo-ms7c95", Some("box-a"), "192.168.1.10"),
        node("akkoo-ms7c95", Some("box-b"), "192.168.1.20"),
    ];
    let err = TransferEngine::resolve_peer(&nodes, "akkoo-ms7c95").unwrap_err();
    match err {
        NeuralinkError::AmbiguousDevice { query, candidates } => {
            assert_eq!(query, "akkoo-ms7c95");
            assert!(candidates.contains("box-a"));
            assert!(candidates.contains("box-b"));
        }
        other => panic!("expected AmbiguousDevice, got {:?}", other),
    }
}

#[test]
fn resolve_peer_unique_nickname() {
    let nodes = vec![
        node("akkoo-ms7c95", Some("box-a"), "192.168.1.10"),
        node("akkoo-ms7c95", Some("box-b"), "192.168.1.20"),
    ];
    let peer = TransferEngine::resolve_peer(&nodes, "box-b").unwrap();
    assert_eq!(peer.display_name(), "box-b");
}
