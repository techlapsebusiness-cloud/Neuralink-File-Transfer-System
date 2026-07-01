//! Cinematic terminal HUD renderer.

pub mod send_review_view;
pub mod send_session;
pub mod discovery_indicator;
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

pub use app::{
    AppState, DiscoveryUiStatus, LayoutMode, TransferApprovalPending, TransferHistoryEntry, UiApp,
    UiMode,
};
pub use events::UiEvent;
pub use file_picker::{FilePickerAction, FilePickerState};
pub use matrix::MatrixTransferState;
pub use render::draw;
pub use send_session::{device_index_from_number_key, SendSession, StagedRow};
pub use theme::UiTheme;
