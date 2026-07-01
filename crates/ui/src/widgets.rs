use crate::app::{DiscoveryUiStatus, LayoutMode, TransferHistoryEntry};
use crate::discovery_indicator::{
    discovery_empty_message, discovery_panel_title, discovery_status_line,
};
use crate::layout::HudLayout;
use crate::theme::UiTheme;
use neuralink_shared::{EventLogEntry, LogLevel, NodeInfo, TransferProgress, APP_NAME};
use ratatui::{
    layout::Alignment,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn draw_boot(
    f: &mut Frame,
    theme: &UiTheme,
    frame: u32,
    area: ratatui::layout::Rect,
    boot: &crate::boot::BootScreen,
) {
    let lines: Vec<Line> = boot
        .lines(frame)
        .into_iter()
        .map(|l| Line::from(Span::styled(l, Style::default().fg(theme.cyan()))))
        .collect();
    let p = Paragraph::new(lines).alignment(Alignment::Center).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .style(theme.panel_style())
            .title(" BOOT SEQUENCE "),
    );
    f.render_widget(p, area);
}

pub fn draw_hud(f: &mut Frame, theme: &UiTheme, layout: &HudLayout, state: &crate::app::AppState) {
    if state.layout_mode == LayoutMode::Minimal {
        let msg = Paragraph::new(vec![
            Line::from(Span::styled(
                "[compact mode — terminal too small for full HUD]",
                theme.warn_style(),
            )),
            Line::from(format!("jarvis> {}", state.command_input)),
        ])
        .block(panel_block(" NEURALINK ", theme));
        f.render_widget(msg, f.area());
        return;
    }

    let log_limit = if state.layout_mode == LayoutMode::Compact { 3 } else { 50 };
    // Header
    let header = Paragraph::new(vec![Line::from(vec![
        Span::styled("◆ ", Style::default().fg(theme.cyan())),
        Span::styled(APP_NAME, theme.title_style()),
        Span::styled(" ◆", Style::default().fg(theme.cyan())),
    ])])
    .alignment(Alignment::Center)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .style(theme.panel_style()),
    );
    f.render_widget(header, layout.header);

    // Status panel
    let online = state.nodes.iter().filter(|n| n.is_online()).count();
    let approval = state
        .approval_pending
        .as_ref()
        .map(|p| {
            format!(
                " │ INCOMING: {} from {} — press Y accept / N reject",
                p.manifest.root_name, p.peer_name
            )
        })
        .unwrap_or_default();
    let discovery_line = discovery_status_line(state.discovery_status, state.tick);
    let status_text = format!(
        "{} │ NETWORK: ENCRYPTED QUIC │ NODES: {} online / {} │ TRANSFERS: {} active │ UP: {}s │ {}{}",
        discovery_line,
        online,
        state.nodes.len(),
        state.transfers.len(),
        state.network_stats.uptime_secs,
        state.status_line,
        approval
    );
    let status = Paragraph::new(status_text)
        .style(theme.label_style())
        .block(panel_block(" STATUS PANEL ", theme));
    f.render_widget(status, layout.status);

    // Discovery
    let discovery_title = discovery_panel_title(state.discovery_status, state.tick);
    let empty_style = match state.discovery_status {
        DiscoveryUiStatus::Online => theme.success_style(),
        DiscoveryUiStatus::Scanning => Style::default().fg(theme.cyan()),
        DiscoveryUiStatus::Stopped => theme.warn_style(),
    };
    let device_items: Vec<ListItem> = if state.nodes.is_empty() {
        vec![ListItem::new(Span::styled(
            discovery_empty_message(state.discovery_status, state.tick),
            empty_style,
        ))]
    } else {
        state.nodes.iter().enumerate().map(|(i, n)| node_item(n, i, theme)).collect()
    };
    let discovery = List::new(device_items).block(panel_block(&discovery_title, theme));
    f.render_widget(discovery, layout.discovery);

    // Transfers
    let transfer_items: Vec<ListItem> = if state.transfers.is_empty() {
        vec![ListItem::new(Span::styled("No active transfers", theme.dim_style()))]
    } else {
        state.transfers.iter().map(|t| transfer_item(t, theme)).collect()
    };
    let transfers = List::new(transfer_items).block(panel_block(" ACTIVE TRANSFERS ", theme));
    f.render_widget(transfers, layout.transfers);

    // Progress gauges for active transfers
    for (i, t) in state.transfers.iter().enumerate() {
        if i >= 3 {
            break;
        }
        let gauge_area = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Vertical)
            .constraints([ratatui::layout::Constraint::Length(1)])
            .split(layout.transfers)[0];
        let gauge = Gauge::default()
            .ratio((t.percent() / 100.0).min(1.0))
            .label(format!("{} {:.1}%", t.name, t.percent()))
            .gauge_style(theme.success_style())
            .block(Block::default().borders(Borders::NONE));
        if i == 0 {
            f.render_widget(gauge, gauge_area);
        }
    }

    // Event log
    let log_items: Vec<ListItem> =
        state.event_log.iter().rev().take(log_limit).map(|e| log_item(e, theme)).collect();
    let log = List::new(log_items).block(panel_block(" EVENT LOG ", theme));
    f.render_widget(log, layout.log);

    // AI messages overlay in log header area
    if let Some(msg) = state.system_messages.back() {
        let ai = Paragraph::new(format!("JARVIS: {}", msg.text))
            .style(Style::default().fg(theme.cyan()))
            .wrap(Wrap { trim: true });
        let ai_area = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Vertical)
            .margin(1)
            .constraints([ratatui::layout::Constraint::Length(1)])
            .split(layout.log)[0];
        f.render_widget(ai, ai_area);
    }

    // Command terminal
    let cmd = Paragraph::new(format!("jarvis> {}", state.command_input))
        .style(theme.value_style())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_style())
                .style(theme.panel_style())
                .title(" COMMAND TERMINAL "),
        );
    f.render_widget(cmd, layout.command);

    if let Some(ref qr) = state.pairing_qr {
        draw_pairing_qr(f, theme, qr, state.pairing_pending.as_deref());
    }
}

pub fn draw_transfer_history(
    f: &mut Frame,
    area: ratatui::layout::Rect,
    theme: &UiTheme,
    history: &[TransferHistoryEntry],
) {
    let rows: Vec<ListItem> = history
        .iter()
        .map(|h| {
            ListItem::new(format!(
                "{:<8} {:<20} {:<16} {:>8} {:<10} {}",
                h.direction,
                truncate(&h.name, 20),
                truncate(&h.peer_name, 16),
                format_bytes(h.bytes_total),
                h.status,
                h.started_at
            ))
            .style(theme.value_style())
        })
        .collect();
    let table = List::new(rows).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .style(theme.panel_style())
            .title(" TRANSFER HISTORY (Esc to close) "),
    );
    f.render_widget(table, area);
}

fn draw_pairing_qr(f: &mut Frame, theme: &UiTheme, qr: &str, passphrase: Option<&str>) {
    let area = centered_rect(60, 60, f.area());
    let mut lines: Vec<Line> = vec![Line::from(Span::styled("Scan to pair", theme.title_style()))];
    if let Some(code) = passphrase {
        lines.push(Line::from(format!("Or enter manually: {}", code)));
    }
    for line in qr.lines() {
        lines.push(Line::from(Span::styled(line, Style::default().fg(theme.cyan()))));
    }
    let p = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .style(theme.panel_style())
            .title(" PAIRING "),
    );
    f.render_widget(p, area);
}

fn centered_rect(
    percent_x: u16,
    percent_y: u16,
    r: ratatui::layout::Rect,
) -> ratatui::layout::Rect {
    use ratatui::layout::{Constraint, Direction, Layout};
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max.saturating_sub(1)])
    }
}

fn panel_block<'a>(title: &'a str, theme: &UiTheme) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border_style())
        .style(theme.panel_style())
        .title(title)
}

fn node_item(node: &NodeInfo, index: usize, theme: &UiTheme) -> ListItem<'static> {
    let status = if node.is_online() { "●" } else { "○" };
    let prefix = if index < 9 {
        format!("[{}] ", index + 1)
    } else {
        String::new()
    };
    let line = format!("{}{} {}", prefix, status, node.list_label());
    let style = if node.is_online() {
        theme.value_style()
    } else {
        theme.dim_style()
    };
    ListItem::new(line).style(style)
}

fn transfer_item(t: &TransferProgress, theme: &UiTheme) -> ListItem<'static> {
    let speed = format_bytes(t.speed_bps);
    let eta = t.eta_secs.map(|s| format!("ETA {}s", s)).unwrap_or_else(|| "ETA --".into());
    let style = match t.status {
        neuralink_shared::TransferStatus::Failed => theme.error_style(),
        neuralink_shared::TransferStatus::Paused => theme.warn_style(),
        neuralink_shared::TransferStatus::Completed => theme.success_style(),
        _ => theme.value_style(),
    };
    ListItem::new(format!(
        "#{} {} → {} │ {:.1}% │ {} │ {}",
        t.transfer_id,
        t.name,
        t.peer_name,
        t.percent(),
        speed,
        eta
    ))
    .style(style)
}

fn log_item(e: &EventLogEntry, theme: &UiTheme) -> ListItem<'static> {
    let style = match e.level {
        LogLevel::Error => theme.error_style(),
        LogLevel::Warn => theme.warn_style(),
        LogLevel::Success => theme.success_style(),
        LogLevel::System => Style::default().fg(theme.cyan()),
        LogLevel::Info => theme.value_style(),
    };
    let ts = e.timestamp.format("%H:%M:%S");
    ListItem::new(format!("[{}] {}", ts, e.message)).style(style)
}

fn format_bytes(bps: u64) -> String {
    if bps >= 1_000_000 {
        format!("{:.1} MB/s", bps as f64 / 1_000_000.0)
    } else if bps >= 1_000 {
        format!("{:.1} KB/s", bps as f64 / 1_000.0)
    } else {
        format!("{} B/s", bps)
    }
}
