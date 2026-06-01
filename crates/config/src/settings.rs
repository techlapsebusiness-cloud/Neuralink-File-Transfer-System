use crate::theme::ThemeId;
use neuralink_shared::{DeviceId, NeuralinkError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub device_id: Option<String>,
    pub device_nickname: Option<String>,
    pub ui: UiSettings,
    pub network: NetworkSettings,
    pub audio: AudioSettings,
    pub transfer: TransferSettings,
    pub security: SecuritySettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            device_id: None,
            device_nickname: None,
            ui: UiSettings::default(),
            network: NetworkSettings::default(),
            audio: AudioSettings::default(),
            transfer: TransferSettings::default(),
            security: SecuritySettings::default(),
        }
    }
}

impl AppSettings {
    pub fn device_id(&self) -> DeviceId {
        self.device_id.as_ref().and_then(|s| DeviceId::from_str(s)).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    pub theme: ThemeId,
    pub show_scanlines: bool,
    pub animation_fps: u8,
    pub boot_animation: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme: ThemeId::Jarvis,
            show_scanlines: true,
            animation_fps: 60,
            boot_animation: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    pub quic_port: u16,
    pub discovery_enabled: bool,
    pub mdns_enabled: bool,
    pub multicast_enabled: bool,
    pub bind_address: String,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            quic_port: neuralink_shared::DEFAULT_QUIC_PORT,
            discovery_enabled: true,
            mdns_enabled: true,
            multicast_enabled: true,
            bind_address: "0.0.0.0".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub enabled: bool,
    pub volume: f32,
    pub boot_sound: bool,
    pub transfer_complete: bool,
    pub scan_ping: bool,
    pub warnings: bool,
    pub pairing_confirm: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.7,
            boot_sound: true,
            transfer_complete: true,
            scan_ping: true,
            warnings: true,
            pairing_confirm: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TransferSettings {
    pub chunk_size: usize,
    pub parallel_streams: usize,
    pub compression: bool,
    pub compression_level: i32,
    pub auto_accept_from_trusted: bool,
    /// 0 = unlimited total transfer size
    pub max_transfer_bytes: u64,
    /// "~" for home, "cwd" for current working directory
    pub picker_start_dir: String,
    pub show_hidden: bool,
    pub downloads_dir: String,
}

impl Default for TransferSettings {
    fn default() -> Self {
        Self {
            chunk_size: neuralink_shared::CHUNK_SIZE_DEFAULT,
            parallel_streams: neuralink_shared::MAX_PARALLEL_STREAMS,
            compression: true,
            compression_level: 3,
            auto_accept_from_trusted: false,
            max_transfer_bytes: 0,
            picker_start_dir: "~".into(),
            show_hidden: false,
            downloads_dir: "downloads".into(),
        }
    }
}

impl TransferSettings {
    pub fn resolve_picker_start(&self) -> std::path::PathBuf {
        if self.picker_start_dir == "cwd" {
            std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("/"))
        } else if self.picker_start_dir == "~" {
            dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/"))
        } else {
            std::path::PathBuf::from(&self.picker_start_dir)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SecuritySettings {
    pub require_pairing: bool,
    pub require_transfer_approval: bool,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self { require_pairing: true, require_transfer_approval: true }
    }
}

impl AppSettings {
    pub fn set_theme(&mut self, name: &str) -> Result<()> {
        let id = match name.to_lowercase().as_str() {
            "jarvis" => ThemeId::Jarvis,
            "tron" => ThemeId::Tron,
            "tactical" => ThemeId::Tactical,
            "minimal" => ThemeId::Minimal,
            other => {
                return Err(NeuralinkError::config(format!(
                    "unknown theme '{}': use jarvis, tron, tactical, or minimal",
                    other
                )));
            }
        };
        self.ui.theme = id;
        Ok(())
    }
}
