//! Cinematic terminal HUD renderer.

pub mod app;
pub mod boot;
pub mod events;
pub mod file_picker;
pub mod file_picker_view;
pub mod layout;
pub mod matrix;
pub mod qr;
pub mod render;
pub mod theme;
pub mod widgets;

pub use app::{AppState, LayoutMode, TransferApprovalPending, TransferHistoryEntry, UiApp, UiMode};
pub use events::UiEvent;
pub use file_picker::{FilePickerAction, FilePickerState};
pub use matrix::MatrixTransferState;
pub use render::draw;
pub use theme::UiTheme;
