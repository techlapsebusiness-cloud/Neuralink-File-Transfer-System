//! Application core: centralized state and service orchestration.

pub mod checkpoints;
pub mod connect;
pub mod runtime;
pub mod state;

pub use runtime::NeuralinkRuntime;
pub use state::SharedState;
