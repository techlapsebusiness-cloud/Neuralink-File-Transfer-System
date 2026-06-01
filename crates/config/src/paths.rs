use neuralink_shared::{NeuralinkError, Result};
use std::path::PathBuf;

/// Standard application directories under `~/.neuralink-terminal/`.
#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub config_file: PathBuf,
    pub db_path: PathBuf,
    pub logs_dir: PathBuf,
    pub keys_dir: PathBuf,
    /// Custom theme TOML files (future: load user themes from this directory).
    pub themes_dir: PathBuf,
}

impl Paths {
    pub fn resolve() -> Result<Self> {
        let home = dirs::home_dir()
            .ok_or_else(|| NeuralinkError::config("cannot resolve home directory"))?;
        let root = home.join(".neuralink-terminal");
        Ok(Self {
            config_file: root.join("config.toml"),
            db_path: root.join("neuralink.db"),
            logs_dir: root.join("logs"),
            keys_dir: root.join("keys"),
            themes_dir: root.join("themes"),
            root,
        })
    }

    pub fn ensure_all(&self) -> Result<()> {
        for dir in [&self.root, &self.logs_dir, &self.keys_dir, &self.themes_dir] {
            std::fs::create_dir_all(dir).map_err(|e| NeuralinkError::config(e.to_string()))?;
        }
        Ok(())
    }
}
