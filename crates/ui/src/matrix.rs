use neuralink_shared::{TransferDirection, TransferProgress};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph},
    Frame,
};

const GLYPHS: &[char] = &[
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F', 'Z', 'X', 'ア',
    'イ', 'ウ', 'エ', 'オ',
];

#[derive(Debug, Clone)]
pub struct MatrixTransferState {
    pub progress: TransferProgress,
    pub columns: Vec<MatrixColumn>,
    pub tick: u64,
}

#[derive(Debug, Clone)]
pub struct MatrixColumn {
    pub chars: Vec<char>,
    pub offset: f32,
    pub speed: f32,
}

impl MatrixTransferState {
    pub fn new(progress: TransferProgress, width: u16) -> Self {
        let cols = (width as usize).max(20);
        let columns = (0..cols)
            .map(|i| MatrixColumn {
                chars: random_column(8 + (i % 12)),
                offset: (i as f32 * 0.3) % 1.0,
                speed: 0.15 + (i % 5) as f32 * 0.05,
            })
            .collect();
        Self { progress, columns, tick: 0 }
    }

    pub fn tick(&mut self, width: u16) {
        self.tick += 1;
        let speed_factor = (self.progress.speed_bps as f32 / 1_000_000.0).clamp(0.2, 3.0);
        for col in &mut self.columns {
            col.offset += col.speed * speed_factor * 0.08;
            if col.offset >= 1.0 {
                col.offset -= 1.0;
                col.chars.rotate_left(1);
                let last = col.chars.len().saturating_sub(1);
                col.chars[last] = random_glyph(self.tick);
            }
        }
        if self.columns.len() != width as usize {
            *self = Self::new(self.progress.clone(), width);
        }
    }

    pub fn update_progress(&mut self, p: TransferProgress) {
        self.progress = p;
    }
}

fn random_column(len: usize) -> Vec<char> {
    (0..len).map(|i| random_glyph(i as u64)).collect()
}

fn random_glyph(seed: u64) -> char {
    GLYPHS[(seed as usize) % GLYPHS.len()]
}

pub fn draw_matrix(f: &mut Frame, area: Rect, state: &MatrixTransferState) {
    let is_send = state.progress.direction == TransferDirection::Send;
    let (primary, secondary, title) = if is_send {
        (Color::Rgb(0, 255, 255), Color::Rgb(30, 120, 255), "MATRIX UPLINK")
    } else {
        (Color::Rgb(0, 255, 128), Color::Rgb(0, 180, 80), "MATRIX DOWNLINK")
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(primary))
        .style(Style::default().bg(Color::Rgb(0, 5, 10)));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let h = inner.height as usize;
    let w = inner.width as usize;
    let mut lines: Vec<Line> = Vec::with_capacity(h);

    for row in 0..h {
        let mut spans = Vec::new();
        for (col_i, col) in state.columns.iter().take(w).enumerate() {
            let idx = ((row as f32 / h as f32 + col.offset) * col.chars.len() as f32) as usize
                % col.chars.len();
            let ch = col.chars[idx];
            let fade = if is_send { row as f32 / h as f32 } else { 1.0 - row as f32 / h as f32 };
            let color = if fade > 0.7 {
                primary
            } else if fade > 0.3 {
                secondary
            } else {
                Color::Rgb(0, 40, 60)
            };
            spans.push(Span::styled(ch.to_string(), Style::default().fg(color)));
            if col_i + 1 < w {
                spans.push(Span::raw(" "));
            }
        }
        lines.push(Line::from(spans));
    }

    f.render_widget(Paragraph::new(lines), inner);

    let overlay = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0), Constraint::Length(5)])
        .split(inner);

    let header = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("▓▓ {} ▓▓", title),
            Style::default().fg(primary).add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled(format!(" {} ", state.progress.peer_name), Style::default().fg(secondary)),
            Span::styled(format!("{} ", state.progress.name), Style::default().fg(Color::White)),
            Span::styled(format!("{:.1}%", state.progress.percent()), Style::default().fg(primary)),
            Span::styled(
                format!("  {}", format_speed(state.progress.speed_bps)),
                Style::default().fg(Color::Rgb(255, 140, 0)),
            ),
        ]),
    ])
    .alignment(Alignment::Center);
    f.render_widget(header, overlay[0]);

    let ratio = if state.progress.bytes_total == 0 {
        0.0
    } else {
        (state.progress.bytes_done as f64 / state.progress.bytes_total as f64).min(1.0)
    };
    let gauge = Gauge::default()
        .ratio(ratio)
        .label(format!(
            "{} / {}",
            format_bytes(state.progress.bytes_done),
            format_bytes(state.progress.bytes_total)
        ))
        .gauge_style(Style::default().fg(if is_send { primary } else { secondary }))
        .block(Block::default().borders(Borders::TOP).border_style(Style::default().fg(primary)));
    f.render_widget(gauge, overlay[2]);
}

fn format_speed(bps: u64) -> String {
    if bps >= 1_000_000 {
        format!("{:.1} MB/s", bps as f64 / 1_000_000.0)
    } else if bps >= 1_000 {
        format!("{:.1} KB/s", bps as f64 / 1_000.0)
    } else {
        format!("{} B/s", bps)
    }
}

fn format_bytes(b: u64) -> String {
    if b >= 1_073_741_824 {
        format!("{:.1} GB", b as f64 / 1_073_741_824.0)
    } else if b >= 1_048_576 {
        format!("{:.1} MB", b as f64 / 1_048_576.0)
    } else if b >= 1024 {
        format!("{:.1} KB", b as f64 / 1024.0)
    } else {
        format!("{} B", b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neuralink_shared::TransferStatus;

    #[test]
    fn matrix_progress_percent() {
        let p = TransferProgress {
            transfer_id: 1,
            name: "test".into(),
            direction: TransferDirection::Send,
            status: TransferStatus::Active,
            bytes_done: 50,
            bytes_total: 100,
            speed_bps: 1000,
            eta_secs: Some(1),
            peer_name: "peer".into(),
        };
        let m = MatrixTransferState::new(p, 80);
        assert_eq!(m.progress.percent(), 50.0);
    }
}
