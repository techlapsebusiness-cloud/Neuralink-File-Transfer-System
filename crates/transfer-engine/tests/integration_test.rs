use neuralink_transfer_engine::build_manifest;
use std::io::Write;
use tempfile::TempDir;

#[test]
fn folder_manifest_lists_files_without_zipping() {
    let dir = TempDir::new().unwrap();
    let sub = dir.path().join("data");
    std::fs::create_dir(&sub).unwrap();
    let f1 = sub.join("a.txt");
    let mut file = std::fs::File::create(&f1).unwrap();
    file.write_all(b"abc").unwrap();
    let f2 = dir.path().join("root.bin");
    std::fs::write(&f2, vec![0u8; 10]).unwrap();

    let manifest = build_manifest(42, dir.path()).unwrap();
    assert!(manifest.is_directory);
    assert_eq!(manifest.files.len(), 2);
    assert_eq!(manifest.total_bytes, 13);
}
