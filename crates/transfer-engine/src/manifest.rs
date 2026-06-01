use neuralink_shared::{FileEntry, NeuralinkError, Result, TransferManifest};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Build a transfer manifest by walking a file or directory (no pre-zip).
pub fn build_manifest(transfer_id: u64, path: &Path) -> Result<TransferManifest> {
    build_manifest_with_limit(transfer_id, path, 0)
}

/// Build manifest from multiple selected paths (files and/or folders).
pub fn build_combined_manifest(
    transfer_id: u64,
    paths: &[PathBuf],
    max_bytes: u64,
) -> Result<TransferManifest> {
    if paths.is_empty() {
        return Err(NeuralinkError::Transfer("no paths selected".into()));
    }

    let mut all_files = Vec::new();
    let mut total_bytes = 0u64;

    for path in paths {
        let sub = build_manifest_with_limit(transfer_id, path, max_bytes)?;
        let prefix = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "item".into());

        for mut fe in sub.files {
            fe.relative_path = if fe.relative_path.is_empty() {
                prefix.clone()
            } else {
                format!("{}/{}", prefix, fe.relative_path)
            };
            total_bytes += fe.size;
            all_files.push(fe);
        }
    }

    if max_bytes > 0 && total_bytes > max_bytes {
        return Err(NeuralinkError::Transfer(format!(
            "selection size {} bytes exceeds limit {} bytes",
            total_bytes, max_bytes
        )));
    }

    let root_name = if paths.len() == 1 {
        paths[0]
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "transfer".into())
    } else {
        format!("multi-transfer-{}", paths.len())
    };

    Ok(TransferManifest {
        transfer_id,
        root_name,
        is_directory: paths.len() > 1 || paths[0].is_dir(),
        files: all_files,
        total_bytes,
        checksum: None,
    })
}

fn build_manifest_with_limit(
    transfer_id: u64,
    path: &Path,
    max_bytes: u64,
) -> Result<TransferManifest> {
    if !path.exists() {
        return Err(NeuralinkError::Transfer(format!("path not found: {}", path.display())));
    }

    let metadata = std::fs::metadata(path).map_err(NeuralinkError::Io)?;
    let root_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "transfer".into());

    if metadata.is_file() {
        let entry = file_entry(path, "", path)?;
        let total = entry.size;
        check_limit(total, max_bytes)?;
        return Ok(TransferManifest {
            transfer_id,
            root_name,
            is_directory: false,
            files: vec![entry],
            total_bytes: total,
            checksum: None,
        });
    }

    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    let root = path;

    for entry in WalkDir::new(root).follow_links(false).into_iter().filter_map(|e| e.ok()) {
        let p = entry.path();
        if p.is_dir() {
            continue;
        }
        let rel = p
            .strip_prefix(root)
            .map_err(|e| NeuralinkError::Transfer(e.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");
        let fe = file_entry(p, &rel, path)?;
        total_bytes += fe.size;
        check_limit(total_bytes, max_bytes)?;
        files.push(fe);
    }

    Ok(TransferManifest {
        transfer_id,
        root_name,
        is_directory: true,
        files,
        total_bytes,
        checksum: None,
    })
}

fn check_limit(total: u64, max_bytes: u64) -> Result<()> {
    if max_bytes > 0 && total > max_bytes {
        Err(NeuralinkError::Transfer(format!(
            "transfer size {} bytes exceeds limit {} bytes",
            total, max_bytes
        )))
    } else {
        Ok(())
    }
}

fn file_entry(path: &Path, relative: &str, source_root: &Path) -> Result<FileEntry> {
    let meta = std::fs::metadata(path).map_err(NeuralinkError::Io)?;
    let modified = filetime::FileTime::from_last_modification_time(&meta).unix_seconds();
    #[cfg(unix)]
    let permissions = {
        use std::os::unix::fs::PermissionsExt;
        Some(meta.permissions().mode())
    };
    #[cfg(not(unix))]
    let permissions = None;

    Ok(FileEntry {
        relative_path: if relative.is_empty() {
            path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        } else {
            relative.to_string()
        },
        size: meta.len(),
        is_dir: false,
        modified: Some(modified),
        permissions,
        source_abs: Some(path.to_string_lossy().into_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn manifest_single_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("test.txt");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(b"hello").unwrap();
        let m = build_manifest(1, &path).unwrap();
        assert!(!m.is_directory);
        assert_eq!(m.files.len(), 1);
        assert_eq!(m.total_bytes, 5);
    }

    #[test]
    fn combined_manifest_multiple_files() {
        let dir = TempDir::new().unwrap();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        std::fs::write(&a, b"aa").unwrap();
        std::fs::write(&b, b"bbb").unwrap();
        let m = build_combined_manifest(2, &[a, b], 0).unwrap();
        assert_eq!(m.files.len(), 2);
        assert_eq!(m.total_bytes, 5);
    }
}
