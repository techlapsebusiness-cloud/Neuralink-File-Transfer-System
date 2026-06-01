use crate::file_picker::{format_size, FilePickerState};
use crate::theme::UiTheme;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

pub fn draw_file_picker(
    f: &mut Frame,
    area: ratatui::layout::Rect,
    theme: &UiTheme,
    picker: &FilePickerState,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border_style())
        .title(" FILE NAVIGATOR — F10: SEND SELECTED · Esc: CANCEL ");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(2)])
        .split(inner);

    let items: Vec<ListItem> = picker
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let checked = picker.checked.contains(&e.path);
            let mark = if checked { "[x]" } else { "[ ]" };
            let kind = if e.is_dir { "DIR " } else { "FILE" };
            let size = if e.is_dir { "—".to_string() } else { format_size(e.size) };
            let cursor = if i == picker.selected { "▶" } else { " " };
            let style = if i == picker.selected {
                Style::default().fg(theme.cyan()).add_modifier(Modifier::BOLD)
            } else if checked {
                theme.success_style()
            } else {
                theme.value_style()
            };
            ListItem::new(format!("{} {} {} {:<32} {}", cursor, mark, kind, e.name, size))
                .style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default().borders(Borders::NONE).title(format!(" {}", picker.current_dir.display())),
    );
    f.render_widget(list, chunks[0]);

    let footer = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Selected: {} items │ {}", picker.checked.len(), picker.status),
            theme.label_style(),
        )),
        Line::from(Span::styled(
            format!("Path: {}", picker.current_dir.display()),
            theme.dim_style(),
        )),
    ]);
    f.render_widget(footer, chunks[1]);
}

pub fn draw_device_select(
    f: &mut Frame,
    area: ratatui::layout::Rect,
    theme: &UiTheme,
    nodes: &[neuralink_shared::NodeInfo],
    selected: usize,
    path_count: usize,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border_style())
        .title(" SELECT TARGET DEVICE — Enter: SEND · Esc: BACK ");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items: Vec<ListItem> = if nodes.is_empty() {
        vec![ListItem::new(Span::styled(
            "No devices found — run scan or wait for discovery",
            theme.warn_style(),
        ))]
    } else {
        nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let cursor = if i == selected { "▶" } else { " " };
                let style = if i == selected {
                    Style::default().fg(theme.cyan()).add_modifier(Modifier::BOLD)
                } else {
                    theme.value_style()
                };
                ListItem::new(format!("{} {}", cursor, n.list_label())).style(style)
            })
            .collect()
    };

    let list = List::new(items).block(
        Block::default().borders(Borders::NONE).title(format!(" Sending {} item(s) ", path_count)),
    );
    f.render_widget(list, inner);
}
