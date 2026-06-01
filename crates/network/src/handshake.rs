use neuralink_protocol::{decode_frame, encode_frame, Frame, HelloAckPayload, HelloPayload};
use neuralink_shared::{NeuralinkError, Result, PROTOCOL_VERSION};
use quinn::{Connection, RecvStream, SendStream};
use tokio::io::AsyncWriteExt;

/// First message on an inbound QUIC stream.
#[derive(Debug)]
pub enum IncomingStream {
    PairComplete { device_id: String, hostname: String, peer_fingerprint: String },
    Transfer { peer_hello: HelloPayload, send: SendStream, recv: RecvStream },
}

/// Client: send Hello and read HelloAck on an open bidirectional stream.
pub async fn client_handshake(
    send: &mut SendStream,
    recv: &mut RecvStream,
    local: HelloPayload,
) -> Result<HelloAckPayload> {
    let bytes = encode_frame(&Frame::Hello(local))?;
    send.write_all(&bytes).await.map_err(|e| NeuralinkError::Network(e.to_string()))?;

    read_hello_ack(recv).await
}

/// Server: read Hello and send HelloAck.
pub async fn server_handshake(
    send: &mut SendStream,
    recv: &mut RecvStream,
    local_fp: &str,
) -> Result<HelloPayload> {
    let peer = read_hello(recv).await?;
    let ack = HelloAckPayload { accepted: true, fingerprint: local_fp.to_string(), message: None };
    let bytes = encode_frame(&Frame::HelloAck(ack))?;
    send.write_all(&bytes).await.map_err(|e| NeuralinkError::Network(e.to_string()))?;
    Ok(peer)
}

pub fn build_hello(
    device_id: &str,
    hostname: &str,
    app_version: &str,
    fingerprint: &str,
) -> HelloPayload {
    HelloPayload {
        protocol_version: PROTOCOL_VERSION,
        device_id: device_id.to_string(),
        hostname: hostname.to_string(),
        app_version: app_version.to_string(),
        fingerprint: fingerprint.to_string(),
    }
}

async fn read_hello(recv: &mut RecvStream) -> Result<HelloPayload> {
    let frame = read_frame(recv).await?;
    match frame {
        Frame::Hello(h) => {
            if h.protocol_version != PROTOCOL_VERSION {
                return Err(NeuralinkError::Protocol(format!(
                    "protocol version mismatch: peer v{}, local v{}",
                    h.protocol_version, PROTOCOL_VERSION
                )));
            }
            Ok(h)
        }
        Frame::Error(e) => Err(NeuralinkError::Protocol(e.message)),
        other => Err(NeuralinkError::Protocol(format!(
            "expected Hello, got {:?}",
            std::mem::discriminant(&other)
        ))),
    }
}

async fn read_hello_ack(recv: &mut RecvStream) -> Result<HelloAckPayload> {
    let frame = read_frame(recv).await?;
    match frame {
        Frame::HelloAck(a) => {
            if !a.accepted {
                return Err(NeuralinkError::Protocol(
                    a.message.unwrap_or_else(|| "handshake rejected".into()),
                ));
            }
            Ok(a)
        }
        Frame::Error(e) => Err(NeuralinkError::Protocol(e.message)),
        other => Err(NeuralinkError::Protocol(format!(
            "expected HelloAck, got {:?}",
            std::mem::discriminant(&other)
        ))),
    }
}

async fn read_frame(recv: &mut RecvStream) -> Result<Frame> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    loop {
        if let Some((frame, _)) = decode_frame(&buf)? {
            return Ok(frame);
        }
        let n = recv
            .read(&mut tmp)
            .await
            .map_err(|e| NeuralinkError::Network(e.to_string()))?
            .ok_or_else(|| NeuralinkError::Network("stream closed during handshake".into()))?;
        if n == 0 {
            return Err(NeuralinkError::Network("stream closed during handshake".into()));
        }
        buf.extend_from_slice(&tmp[..n]);
    }
}

async fn read_transfer_response(recv: &mut RecvStream) -> Result<Frame> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    loop {
        if let Some((frame, consumed)) = decode_frame(&buf)? {
            buf.drain(..consumed);
            return Ok(frame);
        }
        let n = recv
            .read(&mut tmp)
            .await
            .map_err(|e| NeuralinkError::Network(e.to_string()))?
            .ok_or_else(|| NeuralinkError::Network("stream closed".into()))?;
        if n == 0 {
            return Err(NeuralinkError::Network("stream closed waiting for response".into()));
        }
        buf.extend_from_slice(&tmp[..n]);
    }
}

/// After TransferOffer, wait for TransferAccept or TransferReject.
pub async fn wait_transfer_accept(
    recv: &mut RecvStream,
) -> Result<neuralink_protocol::TransferAcceptPayload> {
    let frame = read_transfer_response(recv).await?;
    match frame {
        Frame::TransferAccept(a) => Ok(a),
        Frame::TransferReject(r) => Err(NeuralinkError::Transfer(r.reason)),
        other => Err(NeuralinkError::Protocol(format!(
            "expected TransferAccept, got {:?}",
            std::mem::discriminant(&other)
        ))),
    }
}

/// Accept first inbound stream: pairing or transfer handshake.
pub async fn server_accept_stream(
    conn: &Connection,
    local_fp: &str,
    verify_pair: impl Fn(&str, &str) -> bool,
) -> Result<IncomingStream> {
    let (mut send, mut recv) =
        conn.accept_bi().await.map_err(|e| NeuralinkError::Network(e.to_string()))?;

    let frame = read_frame(&mut recv).await?;
    match frame {
        Frame::PairRequest(p) => {
            let ok =
                p.passphrase.as_ref().map(|code| verify_pair(&p.device_id, code)).unwrap_or(false);
            let resp = Frame::PairResponse(neuralink_protocol::PairResponsePayload {
                accepted: ok,
                fingerprint: local_fp.to_string(),
            });
            send.write_all(&encode_frame(&resp)?)
                .await
                .map_err(|e| NeuralinkError::Network(e.to_string()))?;
            if !ok {
                return Err(NeuralinkError::Security("invalid pairing passphrase".into()));
            }
            let peer_fp = p.fingerprint.unwrap_or_default();
            Ok(IncomingStream::PairComplete {
                device_id: p.device_id,
                hostname: p.hostname,
                peer_fingerprint: peer_fp,
            })
        }
        Frame::Hello(h) => {
            let ack = HelloAckPayload {
                accepted: true,
                fingerprint: local_fp.to_string(),
                message: None,
            };
            send.write_all(&encode_frame(&Frame::HelloAck(ack))?)
                .await
                .map_err(|e| NeuralinkError::Network(e.to_string()))?;
            Ok(IncomingStream::Transfer { peer_hello: h, send, recv })
        }
        other => Err(NeuralinkError::Protocol(format!(
            "expected Hello or PairRequest, got {:?}",
            std::mem::discriminant(&other)
        ))),
    }
}

/// Pairing exchange on an open stream (client sends PairRequest).
pub async fn client_pair(
    send: &mut SendStream,
    recv: &mut RecvStream,
    device_id: &str,
    hostname: &str,
    local_fingerprint: &str,
    passphrase: &str,
) -> Result<String> {
    let req = neuralink_protocol::PairRequestPayload {
        device_id: device_id.to_string(),
        hostname: hostname.to_string(),
        method: "passphrase".into(),
        passphrase: Some(passphrase.to_string()),
        fingerprint: Some(local_fingerprint.to_string()),
    };
    send.write_all(&encode_frame(&Frame::PairRequest(req))?)
        .await
        .map_err(|e| NeuralinkError::Network(e.to_string()))?;

    let frame = read_transfer_response(recv).await?;
    match frame {
        Frame::PairResponse(r) if r.accepted => Ok(r.fingerprint),
        Frame::PairResponse(r) => Err(NeuralinkError::Security("pairing rejected by peer".into())),
        other => Err(NeuralinkError::Protocol(format!(
            "expected PairResponse, got {:?}",
            std::mem::discriminant(&other)
        ))),
    }
}

/// Server handles PairRequest and returns peer fingerprint on success.
pub async fn server_pair(
    send: &mut SendStream,
    recv: &mut RecvStream,
    verify: impl Fn(&str, &str) -> bool,
    local_fp: &str,
) -> Result<(String, String, String)> {
    let frame = read_transfer_response(recv).await?;
    match frame {
        Frame::PairRequest(p) => {
            let ok = p.passphrase.as_ref().map(|code| verify(&p.device_id, code)).unwrap_or(false);
            let resp = Frame::PairResponse(neuralink_protocol::PairResponsePayload {
                accepted: ok,
                fingerprint: local_fp.to_string(),
            });
            send.write_all(&encode_frame(&resp)?)
                .await
                .map_err(|e| NeuralinkError::Network(e.to_string()))?;
            if ok {
                Ok((p.device_id, p.hostname, local_fp.to_string()))
            } else {
                Err(NeuralinkError::Security("invalid pairing passphrase".into()))
            }
        }
        other => Err(NeuralinkError::Protocol(format!(
            "expected PairRequest, got {:?}",
            std::mem::discriminant(&other)
        ))),
    }
}
