use crate::checkpoints::RepoCheckpointStore;
use crate::connect::{build_hello_from_state, connect_to_peer, peer_socket_addr};
use crate::state::{SharedState, SharedStateHandle};
use neuralink_audio::{AudioSystem, SoundEffect};
use neuralink_commands::{execute_hint, Command, CommandParser};
use neuralink_config::{load_or_create, save, AppSettings, Paths, Theme};
use neuralink_discovery::{DiscoveryEngine, DiscoveryEvent};
use neuralink_network::{
    client_pair, server_accept_stream, IncomingStream, QuicClient, QuicServer,
};
use neuralink_security::{Identity, PairingManager, TlsConfig};
use neuralink_shared::{
    DeviceId, LogLevel, NeuralinkError, Result, TransferDirection, TransferManifest,
    TransferProgress, TransferStatus,
};
use neuralink_storage::{repository::Repository, Database};
use neuralink_transfer_engine::{build_combined_manifest, TransferEngine};
use neuralink_ui::{
    device_index_from_number_key, AppState, FilePickerAction, FilePickerState, StagedRow,
    TransferApprovalPending, TransferHistoryEntry, UiApp, UiMode, UiTheme,
};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};
use tracing::info;

pub struct NeuralinkRuntime {
    pub paths: Paths,
    pub settings: AppSettings,
    pub state: SharedStateHandle,
    pub ui_state: Arc<parking_lot::RwLock<AppState>>,
    pub parser: CommandParser,
    pub audio: Arc<AudioSystem>,
    pub db: Database,
    discovery_tx: mpsc::UnboundedSender<DiscoveryEvent>,
    discovery_rx: Option<mpsc::UnboundedReceiver<DiscoveryEvent>>,
    quic_client: Option<QuicClient>,
    send_connect_cancel: Arc<AtomicBool>,
}

impl NeuralinkRuntime {
    pub async fn bootstrap(_debug: bool) -> Result<Self> {
        let paths = Paths::resolve()?;
        paths.ensure_all()?;

        let mut settings = load_or_create(&paths.config_file)?;
        let device_id = if settings.device_id().to_string().is_empty() {
            DeviceId::new()
        } else {
            settings.device_id()
        };

        if settings.device_id.is_none() {
            settings.device_id = Some(device_id.to_string());
            save(&paths.config_file, &settings)?;
        }

        let hostname = hostname::get()
            .map(|h| h.to_string_lossy().to_string())
            .unwrap_or_else(|_| "neuralink-node".into());

        if settings.device_nickname.is_none() {
            let short_id: String = device_id.to_string().chars().take(8).collect();
            settings.device_nickname = Some(format!("{}-{}", hostname, short_id));
            save(&paths.config_file, &settings)?;
        }

        let identity = Identity::load_or_generate(&paths.keys_dir, &hostname)?;
        let tls = Arc::new(TlsConfig::from_identity(&identity)?);

        let db = Database::open(&paths.db_path).await?;
        let repo = Repository::new(db.pool());
        let trusted = repo.list_trusted_devices().await.unwrap_or_default();

        let pairing = Arc::new(PairingManager::new());
        pairing.load_trusted(trusted);

        let discovery = Arc::new(DiscoveryEngine::new(
            device_id.clone(),
            hostname.clone(),
            settings.device_nickname.clone(),
            settings.network.quic_port,
        ));

        let downloads = paths.root.join(&settings.transfer.downloads_dir);
        std::fs::create_dir_all(&downloads).ok();

        let transfers = Arc::new(TransferEngine::new(
            settings.transfer.chunk_size,
            settings.transfer.compression,
            downloads,
            settings.transfer.auto_accept_from_trusted,
            settings.transfer.max_transfer_bytes,
            settings.transfer.parallel_streams,
        ));

        let shared = Arc::new(parking_lot::RwLock::new(SharedState {
            device_id,
            identity,
            tls: tls.clone(),
            discovery: discovery.clone(),
            transfers,
            pairing,
            started_at: std::time::Instant::now(),
            hostname,
        }));

        let theme = Theme::resolve(settings.ui.theme);
        let ui_theme = UiTheme::from_config(theme);
        let ui_app = UiApp::new(ui_theme, settings.ui.boot_animation);
        let ui_state = Arc::new(parking_lot::RwLock::new(ui_app.state));

        let audio = Arc::new(AudioSystem::new(settings.audio.clone()));

        let (discovery_tx, discovery_rx) = mpsc::unbounded_channel();

        let bind: SocketAddr =
            format!("{}:{}", settings.network.bind_address, settings.network.quic_port)
                .parse::<SocketAddr>()
                .map_err(|e: std::net::AddrParseError| NeuralinkError::Network(e.to_string()))?;

        let trusted_fps: Vec<String> = {
            let s = shared.read();
            s.pairing.trusted_fingerprints()
        };
        let client_tls = tls.build_client(&trusted_fps, false)?;
        let quic_server = QuicServer::bind(bind, tls.as_ref())?;
        let quic_client = QuicClient::new(client_tls)?;

        info!(addr = %quic_server.addr, "QUIC endpoint ready");

        let runtime = Self {
            paths,
            settings,
            state: shared,
            ui_state,
            parser: CommandParser::new(),
            audio,
            db,
            discovery_tx,
            discovery_rx: Some(discovery_rx),
            quic_client: Some(quic_client),
            send_connect_cancel: Arc::new(AtomicBool::new(false)),
        };

        runtime.spawn_accept_loop(quic_server);

        Ok(runtime)
    }

    fn spawn_accept_loop(&self, server: QuicServer) {
        let state = self.state.clone();
        let ui = self.ui_state.clone();
        let audio = self.audio.clone();
        let db = self.db.pool().clone();
        let auto_accept = self.settings.transfer.auto_accept_from_trusted;
        let require_approval = self.settings.security.require_transfer_approval;

        tokio::spawn(async move {
            accept_loop(server, state, ui, audio, auto_accept, require_approval, db).await;
        });
    }

    fn trusted_fingerprints(&self) -> Vec<String> {
        self.state.read().pairing.trusted_fingerprints()
    }

    pub fn ui_app(&self) -> UiApp {
        let state = self.ui_state.read().clone();
        let theme = Theme::resolve(self.settings.ui.theme);
        let mut app = UiApp::new(
            UiTheme::from_config(theme),
            self.settings.ui.boot_animation,
        );
        app.state = state;
        app
    }

    pub fn sync_ui_from_services(&self) {
        let state = self.state.read();
        let services_started =
            self.settings.network.discovery_enabled && state.discovery.is_started();
        let active = state.discovery.is_active();
        let mut ui = self.ui_state.write();
        if ui.ui_mode == UiMode::Dashboard {
            ui.nodes = state.discovery.list_nodes();
        } else if ui.ui_mode == UiMode::DeviceSelect {
            ui.nodes = state.discovery.list_nodes();
        }
        if ui.ui_mode != UiMode::MatrixTransfer {
            ui.transfers = state.transfers.active();
        }
        ui.trusted_device_ids = state
            .pairing
            .trusted_devices()
            .into_iter()
            .map(|d| d.device_id)
            .collect();
        ui.network_stats.uptime_secs = state.uptime_secs();
        ui.sync_discovery_status(services_started, active);
    }

    pub fn write_ui<F: FnOnce(&mut AppState)>(&self, f: F) {
        let mut ui = self.ui_state.write();
        f(&mut ui);
    }

    pub fn open_device_select_for_share(&self) {
        self.sync_ui_from_services();
        self.write_ui(|ui| {
            ui.enter_device_select_for_share();
            ui.log(LogLevel::System, "Select a device to share files (press 1-9)");
        });
    }

    pub fn open_file_picker_for_session(&self) {
        let picker = FilePickerState::from_settings(&self.settings.transfer);
        self.write_ui(|ui| {
            ui.file_picker = Some(picker);
            ui.ui_mode = UiMode::FilePicker;
        });
    }

    fn refresh_send_preview(&self) {
        let paths = {
            let ui = self.ui_state.read();
            ui.send_session
                .as_ref()
                .map(|s| s.staged_paths.clone())
                .unwrap_or_default()
        };
        if paths.is_empty() {
            self.write_ui(|ui| {
                if let Some(ref mut session) = ui.send_session {
                    session.set_preview_ok(0, 0, Vec::new());
                }
            });
            return;
        }

        let max_bytes = self.settings.transfer.max_transfer_bytes;
        let ui = self.ui_state.clone();
        tokio::task::spawn_blocking(move || {
            match build_combined_manifest(0, &paths, max_bytes) {
                Ok(manifest) => {
                    let mut rows = Vec::with_capacity(paths.len());
                    for path in &paths {
                        let sub = build_combined_manifest(0, std::slice::from_ref(path), 0);
                        let (size_bytes, expanded_files) = match sub {
                            Ok(s) => (s.total_bytes, s.files.len() as u32),
                            Err(_) => (0, 0),
                        };
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.display().to_string());
                        rows.push(StagedRow {
                            path: path.clone(),
                            name,
                            is_dir: path.is_dir(),
                            size_bytes,
                            expanded_files,
                        });
                    }
                    ui.write().send_session.as_mut().map(|session| {
                        session.set_preview_ok(manifest.total_bytes, manifest.files.len() as u32, rows);
                    });
                }
                Err(e) => {
                    ui.write().send_session.as_mut().map(|session| {
                        session.set_preview_error(e.to_string());
                    });
                }
            }
        });
    }

    async fn bind_send_target(&self, peer: neuralink_shared::NodeInfo) -> Result<()> {
        if self.settings.security.require_pairing {
            let trusted = self.state.read().pairing.is_trusted(&peer.device_id);
            if !trusted {
                self.write_ui(|ui| {
                    ui.log(
                        LogLevel::Error,
                        format!(
                            "peer {} is not paired — run `pair {}` first",
                            peer.display_name(),
                            peer.hostname
                        ),
                    );
                    ui.ai_message(format!("Pair first: pair {}", peer.hostname));
                });
                return Ok(());
            }
        }

        let pending = {
            let ui = self.ui_state.read();
            ui.pending_send_paths.clone()
        };
        let picker = FilePickerState::from_settings(&self.settings.transfer);
        let display = peer.display_name();
        let peer_for_bind = peer.clone();
        self.write_ui(|ui| {
            ui.bind_target_and_open_picker(peer_for_bind, picker);
            if !pending.is_empty() {
                if let Some(ref mut session) = ui.send_session {
                    session.add_paths(&pending);
                    session.mark_preview_loading();
                }
                ui.pending_send_paths.clear();
                ui.ui_mode = UiMode::SendReview;
            }
            ui.log(
                LogLevel::System,
                format!("Connected to {} — select files to share", display),
            );
            if ui.ui_mode == UiMode::SendReview {
                ui.ai_message("Review staged files, then F10 to share.");
            } else {
                ui.ai_message("File navigator opened — select files, then F10 to review.");
            }
        });
        if self.ui_state.read().ui_mode == UiMode::SendReview {
            self.refresh_send_preview();
        }
        Ok(())
    }

    async fn try_bind_device_at_index(&self, index: usize) -> Result<()> {
        let peer = {
            let ui = self.ui_state.read();
            ui.nodes.get(index).cloned()
        };
        if let Some(peer) = peer {
            self.bind_send_target(peer).await?;
        }
        Ok(())
    }

    async fn confirm_picker_to_review(&self) {
        let staged_after = {
            let mut ui = self.ui_state.write();
            if ui.file_picker.is_none() {
                return;
            }
            let paths_to_add = ui
                .file_picker
                .as_ref()
                .filter(|p| p.has_selection())
                .map(|p| p.selected_paths());
            if let Some(paths) = paths_to_add {
                if let Some(ref mut session) = ui.send_session {
                    session.add_paths(&paths);
                }
                if let Some(ref mut picker) = ui.file_picker {
                    picker.clear_checks();
                }
            }
            ui.send_session
                .as_ref()
                .map(|s| s.staged_paths.len())
                .unwrap_or(0)
        };

        if staged_after == 0 {
            self.write_ui(|ui| {
                ui.log(
                    LogLevel::Warn,
                    "No files staged — use Space to check items, then F10",
                );
            });
            return;
        }

        self.write_ui(|ui| {
            ui.enter_send_review();
            ui.log(
                LogLevel::System,
                format!("Review {} staged item(s) before sharing", staged_after),
            );
        });
        self.refresh_send_preview();
    }

    async fn share_from_review(&self) -> Result<()> {
        let (paths, peer, can_share) = {
            let ui = self.ui_state.read();
            let Some(ref session) = ui.send_session else {
                return Ok(());
            };
            (
                session.staged_paths.clone(),
                session.target.clone(),
                session.can_share(),
            )
        };

        if !can_share {
            self.write_ui(|ui| {
                ui.log(LogLevel::Warn, "Cannot share — fix staging errors first");
            });
            return Ok(());
        }

        self.start_send_paths(paths, peer).await
    }

    pub fn open_file_picker(&self) {
        self.open_device_select_for_share();
    }

    pub async fn start_services(&mut self) -> Result<()> {
        let discovery = self.state.read().discovery.clone();
        let tx = self.discovery_tx.clone();
        discovery
            .start(
                self.settings.network.discovery_enabled,
                self.settings.network.mdns_enabled,
                self.settings.network.multicast_enabled,
                tx,
            )
            .await?;

        if let Some(mut rx) = self.discovery_rx.take() {
            let ui = self.ui_state.clone();
            let audio = self.audio.clone();
            let state = self.state.clone();
            let config_path = self.paths.config_file.clone();
            tokio::spawn(async move {
                while let Some(evt) = rx.recv().await {
                    match evt {
                        DiscoveryEvent::NodeFound(node) | DiscoveryEvent::NodeUpdated(node) => {
                            state.read().discovery.upsert_node(node.clone());
                            ui.write().log(
                                LogLevel::Info,
                                format!("Node detected: {}", node.list_label()),
                            );
                            audio.play_async(SoundEffect::ScanPing);
                        }
                        DiscoveryEvent::NodeOffline(id) => {
                            state.read().discovery.nodes.remove(&id);
                            ui.write().log(LogLevel::Warn, format!("Node offline: {}", id));
                        }
                        DiscoveryEvent::DuplicateDeviceId(_remote) => {
                            let new_id = DeviceId::new();
                            let short: String = new_id.to_string().chars().take(8).collect();
                            let local = state.read().discovery.local_node();
                            let nickname = local.nickname.clone();
                            if let Ok(mut settings) = load_or_create(&config_path) {
                                settings.device_id = Some(new_id.to_string());
                                settings.device_nickname = nickname.clone();
                                let _ = save(&config_path, &settings);
                            }
                            {
                                let mut s = state.write();
                                s.device_id = new_id.clone();
                                s.discovery.update_local_identity(new_id, nickname.clone());
                            }
                            ui.write().log(
                                LogLevel::Warn,
                                "Another machine is using your device_id — generated a new identity",
                            );
                            if let Some(n) = nickname {
                                ui.write().log(
                                    LogLevel::System,
                                    format!("New identity: {} (id:{})", n, short),
                                );
                            }
                        }
                    }
                }
            });
        }

        let ui_boot = self.ui_state.clone();
        let state_boot = self.state.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let local = state_boot.read().discovery.local_node();
            let peers = state_boot.read().discovery.list_nodes().len();
            ui_boot
                .write()
                .log(LogLevel::System, format!("Local: {} — discovery active", local.list_label()));
            ui_boot.write().log(LogLevel::Info, format!("Peers: {} online", peers));
        });

        self.write_ui(|ui| {
            if self.settings.network.discovery_enabled {
                ui.sync_discovery_status(true, true);
                ui.log(LogLevel::System, "Discovery services online");
                ui.ai_message("LAN scan active. F2 to open file navigator.");
            } else {
                ui.sync_discovery_status(false, false);
                ui.log(LogLevel::Warn, "Discovery disabled in config");
                ui.ai_message("Enable discovery in config.toml to find LAN peers.");
            }
        });

        self.sync_ui_from_services();

        Ok(())
    }

    /// Handle keyboard in non-dashboard modes. Returns true if should quit.
    pub async fn handle_ui_key(&self, key: crossterm::event::KeyEvent) -> Result<bool> {
        use crossterm::event::{KeyCode, KeyModifiers};

        let mode = self.ui_state.read().ui_mode;

        match mode {
            UiMode::FilePicker => {
                let has_staged = self
                    .ui_state
                    .read()
                    .send_session
                    .as_ref()
                    .map(|s| s.has_staged_files())
                    .unwrap_or(false);
                let action = {
                    let mut ui = self.ui_state.write();
                    let Some(ref mut picker) = ui.file_picker else {
                        ui.ui_mode = UiMode::Dashboard;
                        return Ok(false);
                    };
                    match key.code {
                        KeyCode::Esc => FilePickerAction::Cancel,
                        KeyCode::Up => {
                            picker.move_up();
                            FilePickerAction::None
                        }
                        KeyCode::Down => {
                            picker.move_down();
                            FilePickerAction::None
                        }
                        KeyCode::Char(' ') => {
                            picker.toggle_check();
                            FilePickerAction::None
                        }
                        KeyCode::Enter => {
                            let has_checks = picker.has_selection();
                            if key.modifiers.contains(KeyModifiers::CONTROL) && (has_checks || has_staged)
                            {
                                FilePickerAction::ConfirmSend
                            } else if key.modifiers.contains(KeyModifiers::CONTROL) {
                                FilePickerAction::NoSelection
                            } else {
                                picker.activate();
                                FilePickerAction::None
                            }
                        }
                        KeyCode::Backspace => {
                            if picker.current_dir.parent().is_some() {
                                picker.current_dir =
                                    picker.current_dir.parent().unwrap().to_path_buf();
                                picker.refresh();
                            }
                            FilePickerAction::None
                        }
                        KeyCode::Char('a') | KeyCode::Char('A') => {
                            picker.select_all_in_dir();
                            FilePickerAction::None
                        }
                        KeyCode::Char('c') | KeyCode::Char('C') => {
                            picker.clear_checks();
                            FilePickerAction::None
                        }
                        KeyCode::F(10) => {
                            let has_checks = picker.has_selection();
                            if has_checks || has_staged {
                                FilePickerAction::ConfirmSend
                            } else {
                                FilePickerAction::NoSelection
                            }
                        }
                        _ => FilePickerAction::None,
                    }
                };
                match action {
                    FilePickerAction::Cancel => {
                        self.write_ui(|ui| {
                            if ui.send_session.is_some() {
                                ui.file_picker = None;
                                ui.ui_mode = UiMode::DeviceSelect;
                            } else {
                                ui.ui_mode = UiMode::Dashboard;
                                ui.file_picker = None;
                            }
                        });
                    }
                    FilePickerAction::ConfirmSend => {
                        self.confirm_picker_to_review().await;
                    }
                    FilePickerAction::NoSelection => {
                        self.write_ui(|ui| {
                            ui.log(
                                LogLevel::Warn,
                                "No files selected — use Space to check items first",
                            );
                        });
                    }
                    FilePickerAction::None => {}
                }
            }
            UiMode::DeviceSelect => match key.code {
                KeyCode::Esc => {
                    if self.ui_state.read().send_connecting {
                        self.send_connect_cancel.store(true, Ordering::Relaxed);
                        self.write_ui(|ui| {
                            ui.send_connecting = false;
                            ui.clear_send_session();
                            ui.log(LogLevel::Warn, "Connection cancelled");
                        });
                    } else {
                        self.write_ui(|ui| {
                            ui.ui_mode = UiMode::Dashboard;
                            ui.file_picker = None;
                            ui.clear_send_session();
                        });
                    }
                }
                KeyCode::Up => {
                    self.write_ui(|ui| {
                        if ui.device_select_index > 0 {
                            ui.device_select_index -= 1;
                        }
                    });
                }
                KeyCode::Down => {
                    self.write_ui(|ui| {
                        if ui.device_select_index + 1 < ui.nodes.len() {
                            ui.device_select_index += 1;
                        }
                    });
                }
                KeyCode::Char(c) if device_index_from_number_key(c).is_some() => {
                    if self.ui_state.read().send_connecting {
                        return Ok(false);
                    }
                    let index = device_index_from_number_key(c).unwrap();
                    self.write_ui(|ui| {
                        if index < ui.nodes.len() {
                            ui.device_select_index = index;
                        }
                    });
                    let node_count = self.ui_state.read().nodes.len();
                    if index < node_count {
                        self.try_bind_device_at_index(index).await?;
                    }
                }
                KeyCode::Enter => {
                    if self.ui_state.read().send_connecting {
                        return Ok(false);
                    }
                    let idx = self.ui_state.read().device_select_index;
                    self.try_bind_device_at_index(idx).await?;
                }
                _ => {}
            },
            UiMode::SendReview => match key.code {
                KeyCode::Esc => {
                    self.open_file_picker_for_session();
                }
                KeyCode::Up => {
                    self.write_ui(|ui| {
                        if let Some(ref mut session) = ui.send_session {
                            if session.review_index > 0 {
                                session.review_index -= 1;
                            }
                        }
                    });
                }
                KeyCode::Down => {
                    self.write_ui(|ui| {
                        if let Some(ref mut session) = ui.send_session {
                            if session.review_index + 1 < session.staged_paths.len() {
                                session.review_index += 1;
                            }
                        }
                    });
                }
                KeyCode::Char('x') | KeyCode::Char('X') | KeyCode::Delete => {
                    let removed = {
                        let mut ui = self.ui_state.write();
                        let Some(ref mut session) = ui.send_session else {
                            return Ok(false);
                        };
                        let idx = session.review_index;
                        if session.remove_at(idx) {
                            session.mark_preview_loading();
                            true
                        } else {
                            false
                        }
                    };
                    if removed {
                        self.refresh_send_preview();
                    }
                }
                KeyCode::F(2) => {
                    self.open_file_picker_for_session();
                }
                KeyCode::F(10) | KeyCode::Enter => {
                    self.share_from_review().await?;
                }
                _ => {}
            },
            UiMode::MatrixTransfer => {
                if key.code == KeyCode::Esc
                    || (key.code == KeyCode::Char('c')
                        && key.modifiers.contains(KeyModifiers::CONTROL))
                {
                    let done = self
                        .ui_state
                        .read()
                        .matrix
                        .as_ref()
                        .map(|m| {
                            matches!(
                                m.progress.status,
                                TransferStatus::Completed
                                    | TransferStatus::Failed
                                    | TransferStatus::Cancelled
                            )
                        })
                        .unwrap_or(true);
                    if done {
                        self.write_ui(|ui| ui.exit_matrix());
                    }
                }
            }
            UiMode::TransferHistory => {
                if key.code == KeyCode::Esc {
                    self.write_ui(|ui| ui.dismiss_overlay());
                }
            }
            UiMode::Dashboard => {
                if self.ui_state.read().approval_pending.is_some() {
                    match key.code {
                        KeyCode::Char('y') | KeyCode::Char('Y') => {
                            self.write_ui(|ui| {
                                ui.resolve_approval(true);
                                ui.log(LogLevel::Success, "Transfer accepted");
                            });
                        }
                        KeyCode::Char('n') | KeyCode::Char('N') => {
                            self.write_ui(|ui| {
                                ui.resolve_approval(false);
                                ui.log(LogLevel::Warn, "Transfer rejected");
                            });
                        }
                        _ => {}
                    }
                } else if key.code == KeyCode::F(2) {
                    self.open_device_select_for_share();
                }
            }
        }
        Ok(false)
    }

    pub async fn handle_command(&mut self, input: &str) -> Result<Option<Command>> {
        let parsed = self.parser.parse(input);
        let cmd = parsed.command.clone();

        self.write_ui(|ui| {
            ui.push_history(input.to_string());
            ui.log(LogLevel::Info, format!("> {}", input));
            ui.ai_message(execute_hint(&cmd));
        });

        match &cmd {
            Command::Send { paths, target } if !paths.is_empty() && !target.is_empty() => {
                if let Err(e) = self.execute_send(paths, target).await {
                    self.write_ui(|ui| ui.log(LogLevel::Error, e.to_string()));
                }
            }
            Command::Send { paths, target } if !paths.is_empty() && target.is_empty() => {
                let path_bufs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
                let has_session = self.ui_state.read().send_session.is_some();
                if has_session {
                    self.write_ui(|ui| {
                        if let Some(ref mut session) = ui.send_session {
                            session.add_paths(&path_bufs);
                            session.mark_preview_loading();
                        }
                        ui.enter_send_review();
                        ui.log(
                            LogLevel::System,
                            format!("Added {} path(s) to share staging", path_bufs.len()),
                        );
                    });
                    self.refresh_send_preview();
                } else {
                    self.open_device_select_for_share();
                    self.write_ui(|ui| {
                        ui.pending_send_paths = path_bufs;
                        ui.log(LogLevel::System, "Select a device first, then review staged paths");
                    });
                }
            }
            Command::Send { paths, .. } if paths.is_empty() => {
                self.open_device_select_for_share();
            }
            Command::Pick => {
                self.open_device_select_for_share();
            }
            Command::Scan => {
                self.state.read().discovery.resume();
                self.audio.play_async(SoundEffect::ScanPing);
                self.state.read().discovery.trigger_scan();
                self.write_ui(|ui| ui.begin_discovery_pulse());
                tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                self.sync_ui_from_services();
                let count = self.state.read().discovery.list_nodes().len();
                self.write_ui(|ui| {
                    ui.log(LogLevel::System, format!("Scan complete — {} peer(s) found", count));
                });
            }
            Command::ScanStop => {
                self.state.read().discovery.pause();
                self.write_ui(|ui| {
                    ui.discovery_pulse_until = None;
                    ui.log(LogLevel::Warn, "Discovery stopped");
                    ui.ai_message("LAN discovery paused. Run `scan start` to resume.");
                });
                self.sync_ui_from_services();
            }
            Command::ScanStart => {
                self.state.read().discovery.resume();
                self.write_ui(|ui| {
                    ui.log(LogLevel::System, "Discovery resumed");
                    ui.ai_message("LAN discovery active — listening for peers.");
                });
                self.sync_ui_from_services();
            }
            Command::Pair { target } if !target.is_empty() => {
                if let Err(e) = self.execute_pair(target).await {
                    self.write_ui(|ui| ui.log(LogLevel::Error, e.to_string()));
                }
            }
            Command::PairAccept { code } if !code.is_empty() => {
                self.state.read().pairing.arm_receiver_code(code.clone());
                self.write_ui(|ui| {
                    ui.log(LogLevel::System, "Ready to accept pairing — waiting for initiator");
                    ui.ai_message("Passphrase armed. Run `pair <device>` on the other machine.");
                });
            }
            Command::ShowTransfers => {
                self.sync_ui_from_services();
            }
            Command::Cancel { id } => {
                self.state.read().transfers.cancel(*id);
                self.write_ui(|ui| ui.log(LogLevel::Warn, format!("Transfer {} cancelled", id)));
            }
            Command::Pause { id } => {
                self.state.read().transfers.pause(*id);
                self.write_ui(|ui| {
                    ui.log(LogLevel::Warn, format!("Transfer {} paused", id));
                });
            }
            Command::Resume { id } => {
                self.state.read().transfers.resume(*id);
                self.write_ui(|ui| ui.log(LogLevel::Info, format!("Transfer {} resumed", id)));
            }
            Command::Devices => {
                self.sync_ui_from_services();
            }
            Command::Identity => {
                let local = self.state.read().discovery.local_node();
                self.write_ui(|ui| {
                    ui.log(LogLevel::System, format!("device_id: {}", local.device_id));
                    ui.log(LogLevel::System, format!("hostname: {}", local.hostname));
                    if let Some(n) = &local.nickname {
                        ui.log(LogLevel::System, format!("nickname: {}", n));
                    }
                    ui.log(LogLevel::System, format!("addresses: {}", local.addresses.join(", ")));
                    ui.log(LogLevel::System, format!("quic_port: {}", local.quic_port));
                    ui.log(LogLevel::System, format!("display: {}", local.list_label()));
                });
            }
            Command::Name { nickname } if !nickname.is_empty() => {
                let mut settings = self.settings.clone();
                settings.device_nickname = Some(nickname.clone());
                if let Err(e) = save(&self.paths.config_file, &settings) {
                    self.write_ui(|ui| ui.log(LogLevel::Error, e.to_string()));
                } else {
                    self.state.read().discovery.update_local_nickname(nickname.clone());
                    self.write_ui(|ui| {
                        ui.log(LogLevel::Success, format!("Device name set to \"{}\"", nickname));
                    });
                }
            }
            Command::Stats => {
                if let Err(e) = self.update_stats().await {
                    self.write_ui(|ui| ui.log(LogLevel::Error, e.to_string()));
                }
            }
            Command::Help => {
                self.write_ui(|ui| {
                    for line in CommandParser::help_text().lines() {
                        ui.log(LogLevel::System, line);
                    }
                });
            }
            Command::Clear => {
                self.write_ui(|ui| ui.event_log.clear());
            }
            Command::History => {
                let repo = Repository::new(self.db.pool());
                let records = repo.list_transfers(50).await?;
                let entries: Vec<TransferHistoryEntry> = records
                    .into_iter()
                    .map(|r| TransferHistoryEntry {
                        direction: r.direction,
                        name: r.name,
                        peer_name: r.peer_name,
                        bytes_total: r.bytes_total.max(0) as u64,
                        status: r.status,
                        started_at: r.started_at,
                    })
                    .collect();
                self.write_ui(|ui| ui.show_transfer_history(entries));
            }
            Command::Theme { name } if !name.is_empty() => {
                let mut settings = self.settings.clone();
                match settings.set_theme(name) {
                    Ok(()) => {
                        if let Err(e) = save(&self.paths.config_file, &settings) {
                            self.write_ui(|ui| ui.log(LogLevel::Error, e.to_string()));
                        } else {
                            self.settings = settings;
                            self.write_ui(|ui| {
                                ui.log(LogLevel::Success, format!("Theme switched to \"{}\"", name));
                            });
                        }
                    }
                    Err(e) => {
                        self.write_ui(|ui| ui.log(LogLevel::Error, e.to_string()));
                    }
                }
            }
            Command::Mute => {
                let enabled = self.audio.toggle_mute();
                self.write_ui(|ui| {
                    ui.log(LogLevel::System, if enabled { "Audio enabled" } else { "Audio muted" });
                });
            }
            Command::Quit => {}
            Command::Unknown(msg) if !msg.is_empty() => {
                self.write_ui(|ui| ui.log(LogLevel::Error, format!("Unknown command: {}", msg)));
            }
            _ => {}
        }

        Ok(Some(cmd))
    }

    pub async fn start_send_paths(
        &self,
        paths: Vec<PathBuf>,
        peer: neuralink_shared::NodeInfo,
    ) -> Result<()> {
        if self.settings.security.require_pairing {
            let trusted = self.state.read().pairing.is_trusted(&peer.device_id);
            if !trusted {
                let msg = format!(
                    "peer {} is not paired — run `pair {}` first",
                    peer.display_name(),
                    peer.hostname
                );
                self.write_ui(|ui| {
                    ui.log(LogLevel::Error, msg.clone());
                    ui.ai_message(format!("Pair first: pair {}", peer.hostname));
                });
                return Ok(());
            }
        }

        if self.ui_state.read().send_connecting {
            return Ok(());
        }

        let Some(client) = self.quic_client.clone() else {
            self.write_ui(|ui| {
                ui.log(LogLevel::Error, "QUIC client unavailable");
            });
            return Ok(());
        };

        self.send_connect_cancel.store(false, Ordering::Relaxed);
        let peer_name = peer.display_name().to_string();
        self.write_ui(|ui| {
            ui.send_connecting = true;
            ui.status_line = format!("Connecting to {}...", peer_name);
            ui.log(
                LogLevel::System,
                format!(
                    "Connecting to {} ({})...",
                    peer_name,
                    peer_socket_addr(&peer).map(|a| a.to_string()).unwrap_or_default()
                ),
            );
        });

        let tls = self.state.read().tls.clone();
        let trusted_fps = self.trusted_fingerprints();
        let hello = build_hello_from_state(&self.state);
        let transfers = self.state.read().transfers.clone();
        let ui = self.ui_state.clone();
        let audio = self.audio.clone();
        let db = self.db.pool().clone();
        let paths_clone = paths.clone();
        let peer_id = peer.device_id.clone();
        let peer_clone = peer.clone();
        let cancel = self.send_connect_cancel.clone();
        let path_count = paths.len();

        tokio::spawn(async move {
            if cancel.load(Ordering::Relaxed) {
                ui.write().send_connecting = false;
                return;
            }

            let conn_result =
                connect_to_peer(&client, &tls, &trusted_fps, &peer_clone, false).await;

            if cancel.load(Ordering::Relaxed) {
                ui.write().send_connecting = false;
                ui.write().status_line = "SYSTEM ONLINE — F2: file picker".into();
                ui.write().log(LogLevel::Warn, "Connection cancelled");
                return;
            }

            let conn = match conn_result {
                Ok(c) => c,
                Err(e) => {
                    ui.write().send_connecting = false;
                    ui.write().status_line = "SYSTEM ONLINE — F2: share files".into();
                    ui.write().log(LogLevel::Error, format!("Connection failed: {}", e));
                    audio.play_async(SoundEffect::Warning);
                    return;
                }
            };

            ui.write().send_connecting = false;
            ui.write().ui_mode = UiMode::Dashboard;
            ui.write().file_picker = None;
            ui.write().clear_send_session();
            ui.write().log(
                LogLevel::System,
                format!("Matrix uplink to {} established", peer_name),
            );

            let initial = TransferProgress {
                transfer_id: 0,
                name: format!("{} items", path_count),
                direction: TransferDirection::Send,
                status: TransferStatus::Active,
                bytes_done: 0,
                bytes_total: 0,
                speed_bps: 0,
                eta_secs: None,
                peer_name: peer_name.clone(),
            };
            ui.write().enter_matrix(initial, 80);

            let on_progress = {
                let ui = ui.clone();
                move |p: TransferProgress| {
                    ui.write().update_matrix(p, 80);
                }
            };

            let result = if paths_clone.len() == 1 {
                transfers
                    .send_to_peer(&conn, &paths_clone[0], &peer_clone, hello.clone(), on_progress)
                    .await
            } else {
                transfers
                    .send_paths_to_peer(&conn, &paths_clone, &peer_clone, hello, on_progress)
                    .await
            };

            match result {
                Ok(id) => {
                    audio.play_async(SoundEffect::TransferComplete);
                    ui.write().log(LogLevel::Success, format!("Transfer {} complete", id));
                    ui.write().exit_matrix();
                    let repo = Repository::new(&db);
                    let _ = repo
                        .insert_transfer(
                            &format!("{} files", paths_clone.len()),
                            TransferDirection::Send,
                            0,
                            &peer_id,
                            &peer_name,
                        )
                        .await;
                }
                Err(e) => {
                    ui.write().log(LogLevel::Error, format!("Transfer failed: {}", e));
                    ui.write().exit_matrix();
                    audio.play_async(SoundEffect::Warning);
                }
            }
        });

        Ok(())
    }

    async fn execute_send(&self, paths: &[String], target: &str) -> Result<()> {
        let path_bufs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        if path_bufs.is_empty() || !path_bufs[0].exists() {
            return Err(NeuralinkError::Transfer(format!(
                "path not found: {}",
                path_bufs.first().map(|p| p.display().to_string()).unwrap_or_default()
            )));
        }

        let state = self.state.read();
        let nodes = state.discovery.list_nodes();
        let peer = TransferEngine::resolve_peer(&nodes, target)?.clone();
        drop(state);

        if path_bufs.len() == 1 {
            self.start_send_paths(path_bufs, peer).await
        } else {
            self.start_send_paths(path_bufs, peer).await
        }
    }

    async fn execute_pair(&self, target: &str) -> Result<()> {
        let (peer, session, device_id, hostname, local_fp) = {
            let state = self.state.read();
            let nodes = state.discovery.list_nodes();
            let peer = TransferEngine::resolve_peer(&nodes, target)?.clone();
            let session =
                state.pairing.generate_passphrase(peer.device_id.clone(), peer.hostname.clone());
            (
                peer,
                session,
                state.device_id.to_string(),
                state.hostname.clone(),
                state.tls.fingerprint.clone(),
            )
        };

        self.write_ui(|ui| {
            ui.pairing_pending = Some(peer.display_name().to_string());
            ui.pairing_qr = Some(neuralink_ui::qr::render_qr(&session.passphrase));
            ui.log(LogLevel::System, format!("Pairing passphrase: {}", session.passphrase));
            ui.ai_message(format!(
                "On {}, run: pair accept {}",
                peer.display_name(),
                session.passphrase
            ));
        });

        let client = self
            .quic_client
            .as_ref()
            .ok_or_else(|| NeuralinkError::Network("QUIC client unavailable".into()))?;

        let tls = self.state.read().tls.clone();
        let trusted_fps = self.trusted_fingerprints();
        let conn = connect_to_peer(client, &tls, &trusted_fps, &peer, true).await?;
        let (mut send, mut recv) =
            conn.open_bi().await.map_err(|e| NeuralinkError::Network(e.to_string()))?;

        let peer_fp = client_pair(
            &mut send,
            &mut recv,
            &device_id,
            &hostname,
            &local_fp,
            &session.passphrase,
        )
        .await?;

        let trusted = {
            let state = self.state.read();
            state.pairing.complete_pairing(
                peer.device_id.clone(),
                peer.hostname.clone(),
                peer.nickname.clone(),
                peer_fp,
            )
        };

        let repo = Repository::new(self.db.pool());
        repo.save_trusted_device(&trusted).await?;

        self.write_ui(|ui| {
            ui.pairing_pending = None;
            ui.pairing_qr = None;
            ui.log(
                LogLevel::Success,
                format!("Paired with {} (fingerprint pinned)", peer.display_name()),
            );
        });
        self.audio.play_async(SoundEffect::PairingConfirm);
        Ok(())
    }

    async fn update_stats(&self) -> Result<()> {
        let repo = Repository::new(self.db.pool());
        let (sent, recv, active, completed) = repo.network_stats().await?;
        self.write_ui(|ui| {
            ui.network_stats.bytes_sent = sent;
            ui.network_stats.bytes_received = recv;
            ui.network_stats.active_transfers = active;
            ui.network_stats.completed_transfers = completed;
            ui.log(
                LogLevel::Info,
                format!("↑ {} ↓ {} │ active: {} │ done: {}", sent, recv, active, completed),
            );
        });
        Ok(())
    }

    pub fn play_boot_sound(&self) {
        self.audio.play_async(SoundEffect::Boot);
    }

    pub fn tick_matrix(&self, width: u16) {
        let mut ui = self.ui_state.write();
        if ui.ui_mode == UiMode::MatrixTransfer {
            if let Some(ref mut m) = ui.matrix {
                m.tick(width);
            }
        }
    }
}

async fn accept_loop(
    server: QuicServer,
    state: SharedStateHandle,
    ui: Arc<parking_lot::RwLock<AppState>>,
    audio: Arc<AudioSystem>,
    auto_accept_trusted: bool,
    require_approval: bool,
    db: sqlx::SqlitePool,
) {
    loop {
        match server.accept().await {
            Ok(incoming) => {
                let state = state.clone();
                let ui = ui.clone();
                let audio = audio.clone();
                let db = db.clone();
                let auto_accept_trusted = auto_accept_trusted;
                let require_approval = require_approval;
                ui.write().log(LogLevel::Info, "Incoming QUIC connection");
                tokio::spawn(async move {
                    let Ok(conn) = incoming.await else {
                        return;
                    };
                    let peer_addr = conn.remote_address().to_string();
                    ui.write().log(LogLevel::System, format!("Peer connected: {}", peer_addr));

                    let local_fp = state.read().tls.fingerprint.clone();
                    let pairing = state.read().pairing.clone();

                    let verify = {
                        let pairing = pairing.clone();
                        move |device_id: &str, code: &str| {
                            DeviceId::from_str(device_id)
                                .map(|id| pairing.verify_incoming_pair(&id, code))
                                .unwrap_or(false)
                        }
                    };

                    let stream_result = server_accept_stream(&conn, &local_fp, verify).await;

                    match stream_result {
                        Ok(IncomingStream::PairComplete {
                            device_id,
                            hostname,
                            peer_fingerprint,
                        }) => {
                            if peer_fingerprint.is_empty() {
                                ui.write()
                                    .log(LogLevel::Warn, "Pairing ok but no peer fingerprint sent");
                                return;
                            }
                            let device_id = match DeviceId::from_str(&device_id) {
                                Some(id) => id,
                                None => {
                                    ui.write()
                                        .log(LogLevel::Error, "Invalid device id in pair request");
                                    return;
                                }
                            };
                            let trusted = pairing.complete_pairing(
                                device_id,
                                hostname,
                                None,
                                peer_fingerprint,
                            );
                            let repo = Repository::new(&db);
                            if let Err(e) = repo.save_trusted_device(&trusted).await {
                                ui.write()
                                    .log(LogLevel::Error, format!("Failed to save trust: {}", e));
                            } else {
                                ui.write().log(
                                    LogLevel::Success,
                                    format!("Paired with {} — trust saved", trusted.hostname),
                                );
                                audio.play_async(SoundEffect::PairingConfirm);
                            }
                        }
                        Ok(IncomingStream::Transfer { peer_hello, send, recv }) => {
                            let peer_name = peer_hello.hostname.clone();
                            let peer_fp = peer_hello.fingerprint.clone();
                            let peer_device = DeviceId::from_str(&peer_hello.device_id);

                            let trusted_dev = peer_device
                                .as_ref()
                                .map(|id| pairing.is_trusted(id))
                                .unwrap_or(false);
                            let trusted_fp = pairing.is_trusted_fingerprint(&peer_fp);
                            let auto_ok = auto_accept_trusted && (trusted_dev || trusted_fp);

                            let transfers = state.read().transfers.clone();
                            let ui_recv = ui.clone();
                            let audio_recv = audio.clone();

                            let initial = TransferProgress {
                                transfer_id: 0,
                                name: "incoming".into(),
                                direction: TransferDirection::Receive,
                                status: TransferStatus::Active,
                                bytes_done: 0,
                                bytes_total: 0,
                                speed_bps: 0,
                                eta_secs: None,
                                peer_name: peer_name.clone(),
                            };
                            ui.write().enter_matrix(initial, 80);

                            let on_progress = {
                                let ui = ui_recv.clone();
                                move |p: TransferProgress| {
                                    ui.write().update_matrix(p, 80);
                                }
                            };

                            let on_offer = {
                                let ui = ui_recv.clone();
                                let require_approval = require_approval;
                                let auto_ok = auto_ok;
                                let peer_name = peer_name.clone();
                                move |m: &TransferManifest| {
                                    let ui = ui.clone();
                                    let peer_name = peer_name.clone();
                                    let require_approval = require_approval;
                                    let auto_ok = auto_ok;
                                    let manifest = m.clone();
                                    async move {
                                        if auto_ok || !require_approval {
                                            return true;
                                        }
                                        let (tx, rx) = oneshot::channel();
                                        ui.write().approval_pending =
                                            Some(TransferApprovalPending {
                                                manifest: manifest.clone(),
                                                peer_name: peer_name.clone(),
                                                tx: Some(tx),
                                            });
                                        ui.write().ai_message(format!(
                                            "Incoming {} ({} bytes) — Y accept / N reject",
                                            manifest.root_name, manifest.total_bytes
                                        ));
                                        rx.await.unwrap_or(false)
                                    }
                                }
                            };

                            let checkpoints = RepoCheckpointStore::new(db.clone());

                            match transfers
                                .receiver
                                .handle_after_hello(
                                    &conn,
                                    peer_name.clone(),
                                    send,
                                    recv,
                                    on_progress,
                                    on_offer,
                                    Some(checkpoints),
                                )
                                .await
                            {
                                Ok(()) => {
                                    audio_recv.play_async(SoundEffect::TransferComplete);
                                    ui_recv.write().log(LogLevel::Success, "Receive complete");
                                    ui_recv.write().exit_matrix();
                                    let repo = Repository::new(&db);
                                    let peer_id = peer_device.unwrap_or_else(DeviceId::new);
                                    let _ = repo
                                        .insert_transfer(
                                            "received",
                                            TransferDirection::Receive,
                                            0,
                                            &peer_id,
                                            &peer_name,
                                        )
                                        .await;
                                }
                                Err(e) => {
                                    ui_recv
                                        .write()
                                        .log(LogLevel::Error, format!("Receive failed: {}", e));
                                    ui_recv.write().exit_matrix();
                                    audio_recv.play_async(SoundEffect::Warning);
                                }
                            }
                        }
                        Err(e) => {
                            ui.write()
                                .log(LogLevel::Error, format!("Inbound stream failed: {}", e));
                            audio.play_async(SoundEffect::Warning);
                        }
                    }
                });
            }
            Err(e) => {
                tracing::warn!(error = %e, "accept failed — continuing");
            }
        }
    }
}
