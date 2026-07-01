use neuralink_shared::NodeInfo;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct StagedRow {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub expanded_files: u32,
}

#[derive(Debug, Clone)]
pub struct SendSession {
    pub target: NodeInfo,
    pub staged_paths: Vec<PathBuf>,
    pub rows: Vec<StagedRow>,
    pub review_index: usize,
    pub manifest_ready: bool,
    pub manifest_error: Option<String>,
    pub total_bytes: u64,
    pub file_count: u32,
}

impl SendSession {
    pub fn new(target: NodeInfo) -> Self {
        Self {
            target,
            staged_paths: Vec::new(),
            rows: Vec::new(),
            review_index: 0,
            manifest_ready: true,
            manifest_error: None,
            total_bytes: 0,
            file_count: 0,
        }
    }

    pub fn add_paths(&mut self, paths: &[PathBuf]) {
        for path in paths {
            if !self.staged_paths.iter().any(|p| p == path) {
                self.staged_paths.push(path.clone());
            }
        }
        if self.review_index >= self.staged_paths.len() {
            self.review_index = self.staged_paths.len().saturating_sub(1);
        }
    }

    pub fn remove_at(&mut self, index: usize) -> bool {
        if index >= self.staged_paths.len() {
            return false;
        }
        self.staged_paths.remove(index);
        if self.staged_paths.is_empty() {
            self.review_index = 0;
        } else if self.review_index >= self.staged_paths.len() {
            self.review_index = self.staged_paths.len() - 1;
        }
        true
    }

    pub fn mark_preview_loading(&mut self) {
        self.manifest_ready = false;
        self.manifest_error = None;
    }

    pub fn set_preview_ok(&mut self, total_bytes: u64, file_count: u32, rows: Vec<StagedRow>) {
        self.total_bytes = total_bytes;
        self.file_count = file_count;
        self.rows = rows;
        self.manifest_ready = true;
        self.manifest_error = None;
    }

    pub fn set_preview_error(&mut self, message: String) {
        self.manifest_ready = true;
        self.manifest_error = Some(message);
        self.rows.clear();
        self.total_bytes = 0;
        self.file_count = 0;
    }

    pub fn has_staged_files(&self) -> bool {
        !self.staged_paths.is_empty()
    }

    pub fn can_share(&self) -> bool {
        self.has_staged_files() && self.manifest_ready && self.manifest_error.is_none()
    }
}

/// Map number key `1`–`9` to zero-based device list index.
pub fn device_index_from_number_key(c: char) -> Option<usize> {
    match c {
        '1'..='9' => Some((c as u8 - b'1') as usize),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neuralink_shared::{DeviceId, NodeInfo, OSType, TransferCapabilities};

    fn sample_node() -> NodeInfo {
        NodeInfo {
            device_id: DeviceId::new(),
            hostname: "test".into(),
            nickname: None,
            os: OSType::Linux,
            app_version: "0.1.0".into(),
            quic_port: 47789,
            addresses: vec!["127.0.0.1".into()],
            capabilities: TransferCapabilities::default(),
            encryption_support: true,
            last_seen: chrono::Utc::now(),
        }
    }

    #[test]
    fn add_paths_dedupes_preserving_order() {
        let mut session = SendSession::new(sample_node());
        let a = PathBuf::from("/tmp/a");
        let b = PathBuf::from("/tmp/b");
        session.add_paths(&[a.clone(), b.clone()]);
        session.add_paths(&[b, a.clone()]);
        assert_eq!(session.staged_paths.len(), 2);
        assert_eq!(session.staged_paths[0], a);
    }

    #[test]
    fn remove_at_updates_index() {
        let mut session = SendSession::new(sample_node());
        session.add_paths(&[
            PathBuf::from("/a"),
            PathBuf::from("/b"),
            PathBuf::from("/c"),
        ]);
        session.review_index = 2;
        assert!(session.remove_at(1));
        assert_eq!(session.staged_paths.len(), 2);
        assert_eq!(session.review_index, 1);
    }

    #[test]
    fn number_keys_map_to_indices() {
        assert_eq!(device_index_from_number_key('1'), Some(0));
        assert_eq!(device_index_from_number_key('9'), Some(8));
        assert_eq!(device_index_from_number_key('0'), None);
    }
}
