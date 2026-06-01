use bytes::BytesMut;
use neuralink_protocol::{decode_binary_chunk, encode_binary_chunk, ChunkDataPayload};
use neuralink_shared::ChunkDescriptor;
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn chunk_metadata_payload() {
    let data = vec![1u8, 2, 3, 4, 5];
    let desc = ChunkDescriptor {
        file_index: 0,
        chunk_index: 0,
        offset: 0,
        size: data.len() as u32,
        checksum: *blake3::hash(&data).as_bytes(),
    };
    let payload = ChunkDataPayload::new(desc.clone(), data.len() as u64, 0);
    assert_eq!(payload.data_len, data.len() as u64);
    assert_eq!(payload.descriptor.chunk_index, 0);
}

#[test]
fn binary_chunk_codec_roundtrip() {
    let data = b"chunk-bytes-on-data-stream";
    let encoded = encode_binary_chunk(data);
    let mut buf = BytesMut::from(encoded.as_ref());
    let decoded = decode_binary_chunk(&mut buf).unwrap();
    assert_eq!(decoded.as_ref(), data);
}

#[test]
fn manifest_combined_under_limit() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("x.dat");
    std::fs::write(&f, vec![0u8; 100]).unwrap();
    let m =
        neuralink_transfer_engine::build_combined_manifest(1, &[PathBuf::from(f)], 200).unwrap();
    assert_eq!(m.total_bytes, 100);
}
