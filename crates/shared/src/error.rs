use thiserror::Error;

pub type Result<T> = std::result::Result<T, NeuralinkError>;

#[derive(Debug, Error)]
pub enum NeuralinkError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("storage error: {0}")]
    Storage(String),

    #[error("network error: {0}")]
    Network(String),

    #[error("discovery error: {0}")]
    Discovery(String),

    #[error("security error: {0}")]
    Security(String),

    #[error("protocol error: {0}")]
    Protocol(String),

    #[error("transfer error: {0}")]
    Transfer(String),

    #[error("command error: {0}")]
    Command(String),

    #[error("device not found: {0}")]
    DeviceNotFound(String),

    #[error("ambiguous device match for '{query}': {candidates}")]
    AmbiguousDevice { query: String, candidates: String },

    #[error("device not paired: {0}")]
    NotPaired(String),

    #[error("transfer not found: {id}")]
    TransferNotFound { id: u64 },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("{0}")]
    Other(String),
}

impl NeuralinkError {
    pub fn config(msg: impl Into<String>) -> Self {
        Self::Config(msg.into())
    }

    pub fn network(msg: impl Into<String>) -> Self {
        Self::Network(msg.into())
    }

    pub fn transfer(msg: impl Into<String>) -> Self {
        Self::Transfer(msg.into())
    }

    pub fn not_paired(msg: impl Into<String>) -> Self {
        Self::NotPaired(msg.into())
    }
}
