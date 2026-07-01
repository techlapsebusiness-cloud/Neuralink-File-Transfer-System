use neuralink_config::TransferSettings;
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct FilePickerState {
    pub current_dir: PathBuf,
    pub entries: Vec<DirEntry>,
    pub selected: usize,
    pub checked: HashSet<PathBuf>,
    pub show_hidden: bool,
    pub status: String,
}

impl FilePickerState {
    pub fn new(start: PathBuf, show_hidden: bool) -> Self {
        let mut s = Self {
            current_dir: start.clone(),
            entries: Vec::new(),
            selected: 0,
            checked: HashSet::new(),
            show_hidden,
            status: "Space: toggle · Enter: open/select · F10/Ctrl+Enter: send · Esc: back".into(),
        };
        s.refresh();
        s
    }

    pub fn from_settings(settings: &TransferSettings) -> Self {
        Self::new(settings.resolve_picker_start(), settings.show_hidden)
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        if self.current_dir.parent().is_some() {
            self.entries.push(DirEntry {
                name: "..".into(),
                path: self.current_dir.parent().unwrap().to_path_buf(),
                is_dir: true,
                size: 0,
            });
        }

        let mut items: Vec<DirEntry> = std::fs::read_dir(&self.current_dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let path = e.path();
                        let name = e.file_name().to_string_lossy().into_owned();
                        if !self.show_hidden && name.starts_with('.') {
                            return None;
                        }
                        let meta = e.metadata().ok()?;
                        Some(DirEntry {
                            name,
                            path,
                            is_dir: meta.is_dir(),
                            size: if meta.is_file() { meta.len() } else { 0 },
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        items.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        self.entries.extend(items);
        if self.selected >= self.entries.len() {
            self.selected = self.entries.len().saturating_sub(1);
        }
    }

    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if self.selected + 1 < self.entries.len() {
            self.selected += 1;
        }
    }

    pub fn toggle_check(&mut self) {
        let Some(entry) = self.entries.get(self.selected) else {
            return;
        };
        if entry.name == ".." {
            return;
        }
        if self.checked.contains(&entry.path) {
            self.checked.remove(&entry.path);
        } else {
            self.checked.insert(entry.path.clone());
        }
    }

    pub fn select_all_in_dir(&mut self) {
        for e in &self.entries {
            if e.name != ".." {
                self.checked.insert(e.path.clone());
            }
        }
    }

    pub fn clear_checks(&mut self) {
        self.checked.clear();
    }

    pub fn activate(&mut self) -> FilePickerAction {
        let Some(entry) = self.entries.get(self.selected).cloned() else {
            return FilePickerAction::None;
        };
        if entry.name == ".." {
            self.current_dir = entry.path;
            self.refresh();
            return FilePickerAction::None;
        }
        if entry.is_dir {
            self.current_dir = entry.path;
            self.refresh();
            FilePickerAction::None
        } else {
            if self.checked.contains(&entry.path) {
                self.checked.remove(&entry.path);
            } else {
                self.checked.insert(entry.path);
            }
            FilePickerAction::None
        }
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.checked.iter().cloned().collect()
    }

    pub fn has_selection(&self) -> bool {
        !self.checked.is_empty()
    }

    pub fn merge_checked_into(&self, session: &mut crate::send_session::SendSession) {
        session.add_paths(&self.selected_paths());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePickerAction {
    None,
    ConfirmSend,
    Cancel,
    NoSelection,
}

pub fn format_size(size: u64) -> String {
    if size >= 1_073_741_824 {
        format!("{:.1} GB", size as f64 / 1_073_741_824.0)
    } else if size >= 1_048_576 {
        format!("{:.1} MB", size as f64 / 1_048_576.0)
    } else if size >= 1024 {
        format!("{:.1} KB", size as f64 / 1024.0)
    } else if size > 0 {
        format!("{} B", size)
    } else {
        "—".into()
    }
}
