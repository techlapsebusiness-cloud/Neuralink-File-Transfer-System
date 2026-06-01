use ratatui::layout::{Constraint, Direction, Layout, Rect};

pub struct HudLayout {
    pub header: Rect,
    pub status: Rect,
    pub discovery: Rect,
    pub transfers: Rect,
    pub log: Rect,
    pub command: Rect,
}

pub fn compute(area: Rect) -> HudLayout {
    let main = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(6),
            Constraint::Percentage(25),
            Constraint::Percentage(30),
            Constraint::Min(6),
            Constraint::Length(3),
        ])
        .split(area);

    HudLayout {
        header: main[0],
        status: main[1],
        discovery: main[2],
        transfers: main[3],
        log: main[4],
        command: main[5],
    }
}
