use crate::file_picker::format_size;
use crate::send_session::SendSession;
use crate::theme::UiTheme;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

pub fn draw_send_review(f: &mut Frame, area: ratatui::layout::Rect, theme: &UiTheme, session: &SendSession) {
    let title = format!(
        " SHARE REVIEW — sending to {} ",
        session.target.display_name()
    );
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

    let items: Vec<ListItem> = if !session.manifest_ready {
        vec![ListItem::new(Span::styled(
            "Calculating transfer manifest...",
            theme.label_style(),
        ))]
    } else if session.staged_paths.is_empty() {
        vec![ListItem::new(Span::styled(
            "No files staged — press F2 to add files",
            theme.warn_style(),
        ))]
    } else if let Some(ref err) = session.manifest_error {
        vec![ListItem::new(Span::styled(err.clone(), theme.error_style()))]
    } else if session.rows.is_empty() {
        session
            .staged_paths
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.display().to_string());
                review_row(i, session.review_index, &name, path.is_dir(), 0, 0, theme)
            })
            .collect()
    } else {
        session
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                review_row(
                    i,
                    session.review_index,
                    &row.name,
                    row.is_dir,
                    row.size_bytes,
                    row.expanded_files,
                    theme,
                )
            })
            .collect()
    };

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::NONE)
            .style(theme.panel_style())
            .title(" #  Type   Name                              Size "),
    );
    f.render_widget(list, chunks[0]);

    let total_label = if session.manifest_ready && session.manifest_error.is_none() {
        format!(
            "Total: {} staged · {} files · {}",
            session.staged_paths.len(),
            session.file_count,
            format_size(session.total_bytes)
        )
    } else {
        format!("Staged: {} item(s)", session.staged_paths.len())
    };

    let share_hint = if session.can_share() {
        "F10 / Enter: SHARE"
    } else if session.staged_paths.is_empty() {
        "F2: add files"
    } else if !session.manifest_ready {
        "Validating..."
    } else {
        "Fix errors before sharing"
    };

    let footer = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("{} │ F2: add more · x: remove │ {}", total_label, share_hint),
            theme.label_style(),
        )),
        Line::from(Span::styled(
            "Esc: back to files · Ctrl+C: cancel from dashboard",
            theme.dim_style(),
        )),
    ])
    .style(theme.panel_style());
    f.render_widget(footer, chunks[1]);
}

fn review_row(
    index: usize,
    selected: usize,
    name: &str,
    is_dir: bool,
    size_bytes: u64,
    expanded_files: u32,
    theme: &UiTheme,
) -> ListItem<'static> {
    let cursor = if index == selected { "▶" } else { " " };
    let kind = if is_dir { "DIR " } else { "FILE" };
    let size = if is_dir && expanded_files > 0 {
        format!("{} ({} files)", format_size(size_bytes), expanded_files)
    } else {
        format_size(size_bytes)
    };
    let line = format!(
        "{} {:>2} {} {:<32} {}",
        cursor,
        index + 1,
        kind,
        truncate(name, 32),
        size
    );
    let style = if index == selected {
        Style::default()
            .fg(theme.cyan())
            .bg(theme.panel_bg())
            .add_modifier(Modifier::BOLD)
    } else {
        theme.value_style()
    };
    ListItem::new(line).style(style)
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max.saturating_sub(1)])
    }
}
