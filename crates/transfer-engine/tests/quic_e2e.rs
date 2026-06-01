//! Loopback QUIC send/receive integration test (CI-safe).

use neuralink_network::{QuicClient, QuicServer};
use neuralink_protocol::HelloPayload;
use neuralink_security::{Identity, TlsConfig};
use neuralink_shared::DeviceId;
use neuralink_transfer_engine::TransferEngine;
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile::tempdir;

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime")
}

#[test]
fn quic_send_receive_single_file_loopback() {
    rt().block_on(async {
        let dir = tempdir().expect("tempdir");
        let src = dir.path().join("payload.bin");
        let data = b"neuralink e2e loopback payload";
        std::fs::write(&src, data).expect("write source");

        let server_identity = Identity::generate("e2e-server").expect("server identity");
        let client_identity = Identity::generate("e2e-client").expect("client identity");
        let server_tls = Arc::new(TlsConfig::from_identity(&server_identity).expect("server tls"));
        let bind: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let server = QuicServer::bind(bind, &server_tls).expect("server");
        let server_addr = server.addr;

        let downloads = dir.path().join("downloads");
        let engine = Arc::new(TransferEngine::new(64 * 1024, false, downloads.clone(), true, 0, 1));

        let server_tls_recv = server_tls.clone();
        let engine_recv = engine.clone();
        let server_ready = tokio::sync::oneshot::channel();
        let (ready_tx, ready_rx) = server_ready;
        let server_task = tokio::spawn(async move {
            ready_tx.send(()).ok();
            let incoming = server.accept().await.expect("accept");
            let conn = incoming.await.expect("connect");
            let local_fp = server_tls_recv.fingerprint.clone();
            engine_recv
                .receive_from_peer(
                    &conn,
                    "e2e-peer".into(),
                    &local_fp,
                    |_| {},
                    |_| {},
                    |_| async { true },
                )
                .await
                .expect("receive");
        });

        ready_rx.await.expect("server listening");

        let client_tls =
            server_tls.build_client(&[server_tls.fingerprint.clone()], false).expect("client tls");
        let client = QuicClient::new(client_tls.clone()).expect("client");
        let conn = client.connect(server_addr, client_tls).await.expect("connect");

        let client_tls_meta = TlsConfig::from_identity(&client_identity).expect("client tls meta");
        let hello = HelloPayload {
            protocol_version: neuralink_shared::PROTOCOL_VERSION,
            device_id: DeviceId::new().to_string(),
            hostname: "e2e-client".into(),
            app_version: neuralink_shared::APP_VERSION.to_string(),
            fingerprint: client_tls_meta.fingerprint.clone(),
        };

        let peer = neuralink_shared::NodeInfo {
            device_id: DeviceId::new(),
            hostname: "e2e-server".into(),
            nickname: None,
            os: neuralink_shared::OSType::current(),
            app_version: neuralink_shared::APP_VERSION.to_string(),
            quic_port: server_addr.port(),
            addresses: vec!["127.0.0.1".into()],
            capabilities: neuralink_shared::TransferCapabilities::default(),
            encryption_support: true,
            last_seen: chrono::Utc::now(),
        };

        let (send_result, recv_result) =
            tokio::join!(engine.send_to_peer(&conn, &src, &peer, hello, |_| {}), server_task);

        assert!(send_result.is_ok(), "send failed: {:?}", send_result.as_ref().err());
        assert!(recv_result.is_ok(), "server task failed: {:?}", recv_result.as_ref().err());
        let id = send_result.unwrap();

        let received = downloads.join(id.to_string()).join("payload.bin");
        let got = std::fs::read(&received).expect("read received");
        assert_eq!(got, data);
    });
}
