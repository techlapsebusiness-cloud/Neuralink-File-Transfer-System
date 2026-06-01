//! TOML configuration and path resolution (~/.neuralink-terminal/).

pub mod paths;
pub mod settings;
pub mod theme;

pub use paths::Paths;
pub use settings::{AppSettings, AudioSettings, NetworkSettings, TransferSettings, UiSettings};
pub use theme::{Theme, ThemeId};

use neuralink_shared::{NeuralinkError, Result};
use std::path::Path;

/// Load or create default application settings.
///
/// Missing fields in older `config.toml` files are filled from [`AppSettings::default`]
/// via `#[serde(default)]`, then the file is rewritten so new keys are persisted.
pub fn load_or_create(config_path: &Path) -> Result<AppSettings> {
    if config_path.exists() {
        let content = std::fs::read_to_string(config_path)
            .map_err(|e| NeuralinkError::config(e.to_string()))?;
        let settings: AppSettings =
            toml::from_str(&content).map_err(|e| NeuralinkError::config(e.to_string()))?;
        save(config_path, &settings)?;
        Ok(settings)
    } else {
        let settings = AppSettings::default();
        save(config_path, &settings)?;
        Ok(settings)
    }
}

/// Persist settings to disk.
pub fn save(config_path: &Path, settings: &AppSettings) -> Result<()> {
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| NeuralinkError::config(e.to_string()))?;
    }
    let content =
        toml::to_string_pretty(settings).map_err(|e| NeuralinkError::config(e.to_string()))?;
    std::fs::write(config_path, content).map_err(|e| NeuralinkError::config(e.to_string()))?;
    Ok(())
}
