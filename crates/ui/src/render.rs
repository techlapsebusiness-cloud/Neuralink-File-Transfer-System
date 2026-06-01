use crate::app::{UiApp, UiMode};
use crate::file_picker_view::{draw_device_select, draw_file_picker};
use crate::layout::compute;
use crate::matrix::draw_matrix;
use crate::widgets::{draw_boot, draw_hud, draw_scanlines, draw_transfer_history};
use ratatui::Frame;

pub fn draw(f: &mut Frame, app: &UiApp) {
    let area = f.area();
    if !app.state.boot_complete {
        draw_boot(f, &app.theme, app.state.boot_frame, area, &app.boot);
        return;
    }

    match app.state.ui_mode {
        UiMode::MatrixTransfer => {
            if let Some(ref matrix) = app.state.matrix {
                draw_matrix(f, area, matrix);
            }
        }
        UiMode::FilePicker => {
            if let Some(ref picker) = app.state.file_picker {
                draw_file_picker(f, area, &app.theme, picker);
            }
        }
        UiMode::DeviceSelect => {
            draw_device_select(
                f,
                area,
                &app.theme,
                &app.state.nodes,
                app.state.device_select_index,
                app.state.pending_send_paths.len(),
            );
        }
        UiMode::TransferHistory => {
            draw_transfer_history(f, area, &app.theme, &app.state.transfer_history);
        }
        UiMode::Dashboard => {
            let layout = compute(area);
            draw_hud(f, &app.theme, &layout, &app.state);
            if app.show_scanlines && app.state.layout_mode == crate::app::LayoutMode::Full {
                draw_scanlines(f, area, app.state.scanline_offset, &app.theme);
            }
        }
    }
}
