use chrono::Utc;
use neuralink_discovery::{is_foreign_duplicate, DiscoveryEngine};
use neuralink_shared::{DeviceId, NodeInfo, OSType, TransferCapabilities};

#[test]
fn discovery_engine_lists_local_node_fields() {
    let engine = DiscoveryEngine::new(
        DeviceId::new(),
        "test-host".into(),
        Some("jarvis-node".into()),
        47789,
    );
    let local = engine.local_node();
    assert_eq!(local.hostname, "test-host");
    assert_eq!(local.nickname.as_deref(), Some("jarvis-node"));
    assert!(local.encryption_support);
}

#[test]
fn update_local_nickname_persists_in_local_node() {
    let engine = DiscoveryEngine::new(DeviceId::new(), "host".into(), None, 47789);
    engine.update_local_nickname("new-name".into());
    assert_eq!(engine.local_node().nickname.as_deref(), Some("new-name"));
}

#[test]
fn foreign_duplicate_detects_same_id_different_ip() {
    let id = DeviceId::new();
    let local = NodeInfo {
        device_id: id.clone(),
        hostname: "a".into(),
        nickname: None,
        os: OSType::Linux,
        app_version: "0.1.0".into(),
        quic_port: 47789,
        addresses: vec!["192.168.1.10".into()],
        capabilities: TransferCapabilities::default(),
        encryption_support: true,
        last_seen: Utc::now(),
    };
    let remote = NodeInfo { addresses: vec!["192.168.1.20".into()], ..local.clone() };
    assert!(is_foreign_duplicate(&local, &remote));
}

#[test]
fn foreign_duplicate_false_for_different_device_id() {
    let local = NodeInfo {
        device_id: DeviceId::new(),
        hostname: "a".into(),
        nickname: None,
        os: OSType::Linux,
        app_version: "0.1.0".into(),
        quic_port: 47789,
        addresses: vec!["192.168.1.10".into()],
        capabilities: TransferCapabilities::default(),
        encryption_support: true,
        last_seen: Utc::now(),
    };
    let remote = NodeInfo {
        device_id: DeviceId::new(),
        addresses: vec!["192.168.1.20".into()],
        ..local.clone()
    };
    assert!(!is_foreign_duplicate(&local, &remote));
}

#[test]
fn two_nodes_same_hostname_have_distinct_list_labels() {
    let id_a = DeviceId::new();
    let id_b = DeviceId::new();
    let engine_a =
        DiscoveryEngine::new(id_a, "akkoo-ms7c95".into(), Some("laptop-a".into()), 47789);
    let engine_b =
        DiscoveryEngine::new(id_b, "akkoo-ms7c95".into(), Some("laptop-b".into()), 47789);

    engine_a.upsert_node(engine_b.local_node());
    engine_b.upsert_node(engine_a.local_node());

    let labels_a: Vec<_> = engine_a.list_nodes().iter().map(|n| n.list_label()).collect();
    let labels_b: Vec<_> = engine_b.list_nodes().iter().map(|n| n.list_label()).collect();

    assert_eq!(labels_a.len(), 1);
    assert_eq!(labels_b.len(), 1);
    assert_ne!(labels_a[0], labels_b[0]);
    assert!(labels_a[0].contains("laptop-a") || labels_a[0].contains("laptop-b"));
}
