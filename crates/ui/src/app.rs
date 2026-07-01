use crate::boot::BootScreen;
use crate::file_picker::FilePickerState;
use crate::matrix::MatrixTransferState;
use crate::send_session::SendSession;
use crate::theme::UiTheme;
use neuralink_shared::{
    DeviceId, EventLogEntry, LogLevel, NetworkStats, NodeInfo, SystemMessage, TransferManifest,
    TransferProgress,
};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

const MAX_LOG: usize = 500;
const MAX_HISTORY: usize = 100;
const DISCOVERY_PULSE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryUiStatus {
    Stopped,
    Online,
    Scanning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiMode {
    Dashboard,
    FilePicker,
    DeviceSelect,
    SendReview,
    MatrixTransfer,
    TransferHistory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Full,
    Compact,
    Minimal,
}

#[derive(Debug, Clone)]
pub struct TransferHistoryEntry {
    pub direction: String,
    pub name: String,
    pub peer_name: String,
    pub bytes_total: u64,
    pub status: String,
    pub started_at: String,
}

#[derive(Debug)]
pub struct AppState {
    pub boot_complete: bool,
    pub boot_frame: u32,
    pub ui_mode: UiMode,
    pub nodes: Vec<NodeInfo>,
    pub transfers: Vec<TransferProgress>,
    pub event_log: VecDeque<EventLogEntry>,
    pub command_input: String,
    pub command_history: VecDeque<String>,
    pub history_index: Option<usize>,
    pub system_messages: VecDeque<SystemMessage>,
    pub network_stats: NetworkStats,
    pub tick: u64,
    pub discovery_status: DiscoveryUiStatus,
    pub discovery_pulse_until: Option<Instant>,
    pub status_line: String,
    pub pairing_pending: Option<String>,
    pub file_picker: Option<FilePickerState>,
    pub send_session: Option<SendSession>,
    pub pending_send_paths: Vec<PathBuf>,
    pub device_select_index: usize,
    pub matrix: Option<MatrixTransferState>,
    /// Incoming transfer awaiting y/n approval.
    pub approval_pending: Option<TransferApprovalPending>,
    pub transfer_history: Vec<TransferHistoryEntry>,
    pub layout_mode: LayoutMode,
    pub terminal_width: u16,
    pub terminal_height: u16,
    pub pairing_qr: Option<String>,
    pub trusted_device_ids: HashSet<DeviceId>,
    pub send_connecting: bool,
}

#[derive(Debug)]
pub struct TransferApprovalPending {
    pub manifest: TransferManifest,
    pub peer_name: String,
    pub tx: Option<oneshot::Sender<bool>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            boot_complete: false,
            boot_frame: 0,
            ui_mode: UiMode::Dashboard,
            nodes: Vec::new(),
            transfers: Vec::new(),
            event_log: VecDeque::new(),
            command_input: String::new(),
            command_history: VecDeque::new(),
            history_index: None,
            system_messages: VecDeque::new(),
            network_stats: NetworkStats {
                bytes_sent: 0,
                bytes_received: 0,
                active_transfers: 0,
                completed_transfers: 0,
                uptime_secs: 0,
            },
            tick: 0,
            discovery_status: DiscoveryUiStatus::Stopped,
            discovery_pulse_until: None,
            status_line: "SYSTEM ONLINE — F2: share files".into(),
            pairing_pending: None,
            file_picker: None,
            send_session: None,
            pending_send_paths: Vec::new(),
            device_select_index: 0,
            matrix: None,
            approval_pending: None,
            transfer_history: Vec::new(),
            layout_mode: LayoutMode::Full,
            terminal_width: 100,
            terminal_height: 30,
            pairing_qr: None,
            trusted_device_ids: HashSet::new(),
            send_connecting: false,
        }
    }
}

impl Clone for AppState {
    fn clone(&self) -> Self {
        Self {
            boot_complete: self.boot_complete,
            boot_frame: self.boot_frame,
            ui_mode: self.ui_mode,
            nodes: self.nodes.clone(),
            transfers: self.transfers.clone(),
            event_log: self.event_log.clone(),
            command_input: self.command_input.clone(),
            command_history: self.command_history.clone(),
            history_index: self.history_index,
            system_messages: self.system_messages.clone(),
            network_stats: self.network_stats.clone(),
            tick: self.tick,
            discovery_status: self.discovery_status,
            discovery_pulse_until: self.discovery_pulse_until,
            status_line: self.status_line.clone(),
            pairing_pending: self.pairing_pending.clone(),
            file_picker: self.file_picker.clone(),
            send_session: self.send_session.clone(),
            pending_send_paths: self.pending_send_paths.clone(),
            device_select_index: self.device_select_index,
            matrix: self.matrix.clone(),
            approval_pending: None,
            transfer_history: self.transfer_history.clone(),
            layout_mode: self.layout_mode,
            terminal_width: self.terminal_width,
            terminal_height: self.terminal_height,
            pairing_qr: self.pairing_qr.clone(),
            trusted_device_ids: self.trusted_device_ids.clone(),
            send_connecting: self.send_connecting,
        }
    }
}

impl AppState {
    pub fn resolve_approval(&mut self, approved: bool) {
        if let Some(mut pending) = self.approval_pending.take() {
            if let Some(tx) = pending.tx.take() {
                let _ = tx.send(approved);
            }
        }
    }
}

impl AppState {
    pub fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.event_log.push_back(EventLogEntry {
            timestamp: chrono::Utc::now(),
            level,
            message: message.into(),
        });
        if self.event_log.len() > MAX_LOG {
            self.event_log.pop_front();
        }
    }

    pub fn ai_message(&mut self, text: impl Into<String>) {
        self.system_messages.push_back(SystemMessage { text: text.into(), priority: 1 });
        if self.system_messages.len() > 20 {
            self.system_messages.pop_front();
        }
    }

    pub fn push_history(&mut self, cmd: String) {
        if cmd.trim().is_empty() {
            return;
        }
        self.command_history.push_back(cmd);
        if self.command_history.len() > MAX_HISTORY {
            self.command_history.pop_front();
        }
        self.history_index = None;
    }

    pub fn history_up(&mut self) -> Option<String> {
        if self.command_history.is_empty() {
            return None;
        }
        let idx = match self.history_index {
            Some(i) if i > 0 => i - 1,
            None => self.command_history.len() - 1,
            Some(i) => i,
        };
        self.history_index = Some(idx);
        self.command_history.get(idx).cloned()
    }

    pub fn history_down(&mut self) -> Option<String> {
        let idx = self.history_index?;
        if idx + 1 >= self.command_history.len() {
            self.history_index = None;
            return Some(String::new());
        }
        let next = idx + 1;
        self.history_index = Some(next);
        self.command_history.get(next).cloned()
    }

    pub fn enter_matrix(&mut self, progress: TransferProgress, term_width: u16) {
        self.matrix = Some(MatrixTransferState::new(progress, term_width));
        self.ui_mode = UiMode::MatrixTransfer;
    }

    pub fn update_matrix(&mut self, progress: TransferProgress, term_width: u16) {
        if self.matrix.is_some() {
            if let Some(m) = &mut self.matrix {
                m.update_progress(progress.clone());
                m.tick(term_width);
            }
        } else {
            self.enter_matrix(progress.clone(), term_width);
        }
        self.transfers = vec![progress];
    }

    pub fn exit_matrix(&mut self) {
        self.matrix = None;
        self.ui_mode = UiMode::Dashboard;
        self.clear_send_session();
    }

    pub fn open_file_picker(&mut self, picker: FilePickerState) {
        self.file_picker = Some(picker);
        self.ui_mode = UiMode::FilePicker;
    }

    pub fn enter_device_select_for_share(&mut self) {
        self.device_select_index = 0;
        self.pending_send_paths.clear();
        self.ui_mode = UiMode::DeviceSelect;
    }

    pub fn bind_target_and_open_picker(&mut self, target: NodeInfo, picker: FilePickerState) {
        self.send_session = Some(SendSession::new(target.clone()));
        self.status_line = format!("Sharing to {} — select files", target.display_name());
        self.open_file_picker(picker);
    }

    pub fn enter_send_review(&mut self) {
        if let Some(ref mut session) = self.send_session {
            session.review_index = 0;
            session.mark_preview_loading();
        }
        self.ui_mode = UiMode::SendReview;
    }

    pub fn clear_send_session(&mut self) {
        self.send_session = None;
        self.pending_send_paths.clear();
        self.status_line = "SYSTEM ONLINE — F2: share files".into();
    }

    pub fn open_device_select(&mut self, paths: Vec<PathBuf>) {
        self.pending_send_paths = paths;
        self.device_select_index = 0;
        self.ui_mode = UiMode::DeviceSelect;
    }

    pub fn update_layout_mode(&mut self, width: u16, height: u16) {
        self.terminal_width = width;
        self.terminal_height = height;
        self.layout_mode = if width >= 100 && height >= 30 {
            LayoutMode::Full
        } else if width >= 80 && height >= 24 {
            LayoutMode::Compact
        } else {
            LayoutMode::Minimal
        };
    }

    pub fn show_transfer_history(&mut self, entries: Vec<TransferHistoryEntry>) {
        self.transfer_history = entries;
        self.ui_mode = UiMode::TransferHistory;
    }

    pub fn dismiss_overlay(&mut self) {
        if self.ui_mode == UiMode::TransferHistory {
            self.ui_mode = UiMode::Dashboard;
        }
        self.pairing_qr = None;
    }

    pub fn begin_discovery_pulse(&mut self) {
        self.discovery_status = DiscoveryUiStatus::Scanning;
        self.discovery_pulse_until = Some(Instant::now() + DISCOVERY_PULSE);
    }

    pub fn sync_discovery_status(&mut self, services_started: bool, active: bool) {
        if !services_started {
            self.discovery_status = DiscoveryUiStatus::Stopped;
            self.discovery_pulse_until = None;
            return;
        }
        if let Some(until) = self.discovery_pulse_until {
            if Instant::now() < until {
                self.discovery_status = DiscoveryUiStatus::Scanning;
                return;
            }
            self.discovery_pulse_until = None;
        }
        self.discovery_status = if active {
            DiscoveryUiStatus::Online
        } else {
            DiscoveryUiStatus::Stopped
        };
    }
}

pub struct UiApp {
    pub state: AppState,
    pub theme: UiTheme,
    pub boot: BootScreen,
}

impl UiApp {
    pub fn new(theme: UiTheme, boot_animation: bool) -> Self {
        Self {
            state: AppState::default(),
            theme,
            boot: BootScreen::new(boot_animation),
        }
    }

    pub fn on_tick(&mut self) {
        self.state.tick += 1;
        if !self.state.boot_complete {
            self.state.boot_frame += 1;
            if self.boot.advance(self.state.boot_frame) {
                self.state.boot_complete = true;
                self.state.log(LogLevel::System, "NEURALINK systems initialized");
                self.state.ai_message("Good evening. All systems operational.");
            }
        }
    }
}
