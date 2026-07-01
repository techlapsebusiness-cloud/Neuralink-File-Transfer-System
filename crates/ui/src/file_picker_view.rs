use crate::app::DiscoveryUiStatus;
use crate::discovery_indicator::{discovery_device_select_message, discovery_footer_badge};
use crate::file_picker::{format_size, FilePickerState};
use crate::send_session::SendSession;
use crate::theme::UiTheme;
use neuralink_shared::DeviceId;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};
use std::collections::HashSet;

pub fn draw_file_picker(
    f: &mut Frame,
    area: ratatui::layout::Rect,
    theme: &UiTheme,
    picker: &FilePickerState,
    send_session: Option<&SendSession>,
) {
    let title = if let Some(session) = send_session {
        format!(
            " FILE NAVIGATOR — sending to {} · F10: review · Esc: change device ",
            session.target.display_name()
        )
    } else {
        " FILE NAVIGATOR — F10 / Ctrl+Enter: REVIEW · Esc: CANCEL ".to_string()
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border_style())
        .style(theme.panel_style())
        .title(title);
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
                Style::default()
                    .fg(theme.cyan())
                    .bg(theme.panel_bg())
                    .add_modifier(Modifier::BOLD)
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
        Block::default()
            .borders(Borders::NONE)
            .style(theme.panel_style())
            .title(format!(" {}", picker.current_dir.display())),
    );
    f.render_widget(list, chunks[0]);

    let staged_count = send_session.map(|s| s.staged_paths.len()).unwrap_or(0);
    let footer_line1 = if let Some(session) = send_session {
        format!(
            "Target: {} │ In folder: {} checked │ Staged total: {} │ {}",
            session.target.display_name(),
            picker.checked.len(),
            staged_count,
            picker.status
        )
    } else {
        format!("Selected: {} items │ {}", picker.checked.len(), picker.status)
    };

    let footer = Paragraph::new(vec![
        Line::from(Span::styled(footer_line1, theme.label_style())),
        Line::from(Span::styled(
            format!("Path: {}", picker.current_dir.display()),
            theme.dim_style(),
        )),
    ])
    .style(theme.panel_style());
    f.render_widget(footer, chunks[1]);
}

pub fn draw_device_select(
    f: &mut Frame,
    area: ratatui::layout::Rect,
    theme: &UiTheme,
    nodes: &[neuralink_shared::NodeInfo],
    selected: usize,
    trusted_ids: &HashSet<DeviceId>,
    connecting: bool,
    discovery_status: DiscoveryUiStatus,
    tick: u64,
) {
    let title = if connecting {
        " CONNECTING — Esc: CANCEL "
    } else {
        " SELECT DEVICE — press 1-9 or Enter · Esc: cancel "
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border_style())
        .style(theme.panel_style())
        .title(title);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(2)])
        .split(inner);

    let items: Vec<ListItem> = if connecting {
        vec![ListItem::new(Span::styled(
            "Establishing encrypted QUIC uplink...",
            theme.label_style(),
        ))]
    } else if nodes.is_empty() {
        let style = match discovery_status {
            DiscoveryUiStatus::Stopped => theme.warn_style(),
            DiscoveryUiStatus::Scanning => Style::default().fg(theme.cyan()),
            DiscoveryUiStatus::Online => theme.label_style(),
        };
        vec![ListItem::new(Span::styled(
            discovery_device_select_message(discovery_status, tick),
            style,
        ))]
    } else {
        nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let cursor = if i == selected { "▶" } else { " " };
                let online = if n.is_online() { "●" } else { "○" };
                let paired = trusted_ids.contains(&n.device_id);
                let trust = if paired { "[paired]" } else { "[unpaired]" };
                let number = if i < 9 {
                    format!("[{}]", i + 1)
                } else {
                    "   ".to_string()
                };
                let style = if i == selected {
                    Style::default()
                        .fg(theme.cyan())
                        .bg(theme.panel_bg())
                        .add_modifier(Modifier::BOLD)
                } else if !paired {
                    theme.warn_style()
                } else {
                    theme.value_style()
                };
                ListItem::new(format!(
                    "{} {} {} {} {}",
                    cursor, number, online, n.list_label(), trust
                ))
                .style(style)
            })
            .collect()
    };

    let subtitle = if nodes.len() > 9 {
        "Use ↑/↓ for devices 10 and above"
    } else if nodes.is_empty() {
        "Run scan or scan start to discover peers"
    } else {
        "Pick a device to start sharing"
    };

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::NONE)
            .style(theme.panel_style())
            .title(format!(" {} ", subtitle)),
    );
    f.render_widget(list, chunks[0]);

    let footer = Paragraph::new(vec![
        Line::from(Span::styled(
            discovery_footer_badge(discovery_status, tick),
            match discovery_status {
                DiscoveryUiStatus::Stopped => theme.warn_style(),
                DiscoveryUiStatus::Scanning => Style::default().fg(theme.cyan()),
                DiscoveryUiStatus::Online => theme.success_style(),
            },
        )),
        Line::from(Span::styled(
            "Unpaired devices require: pair <hostname>",
            theme.dim_style(),
        )),
    ])
    .style(theme.panel_style());
    f.render_widget(footer, chunks[1]);
}
