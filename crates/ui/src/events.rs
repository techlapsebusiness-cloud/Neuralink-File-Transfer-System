use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone)]
pub enum UiEvent {
    Tick,
    Key(KeyEvent),
    Resize(u16, u16),
    Quit,
}

pub fn map_key(key: KeyEvent) -> Option<UiEvent> {
    match key.code {
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(UiEvent::Quit),
        KeyCode::Char('q') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(UiEvent::Quit),
        KeyCode::Esc => Some(UiEvent::Quit),
        _ => Some(UiEvent::Key(key)),
    }
}
