use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    #[default]
    Jarvis,
    Tron,
    Tactical,
    Minimal,
}

/// Terminal color theme definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Theme {
    pub id: ThemeId,
    pub name: String,
    pub background: (u8, u8, u8),
    pub foreground: (u8, u8, u8),
    pub cyan: (u8, u8, u8),
    pub blue: (u8, u8, u8),
    pub orange: (u8, u8, u8),
    pub green: (u8, u8, u8),
    pub red: (u8, u8, u8),
    pub border_glow: (u8, u8, u8),
    pub panel_bg: (u8, u8, u8),
}

impl Theme {
    pub fn jarvis() -> Self {
        Self {
            id: ThemeId::Jarvis,
            name: "JARVIS Cinematic Tactical".into(),
            background: (5, 8, 12),
            foreground: (180, 220, 255),
            cyan: (0, 255, 255),
            blue: (30, 120, 255),
            orange: (255, 140, 0),
            green: (0, 255, 128),
            red: (255, 60, 60),
            border_glow: (0, 200, 255),
            panel_bg: (10, 18, 28),
        }
    }

    pub fn tron() -> Self {
        Self {
            id: ThemeId::Tron,
            name: "Tron Legacy".into(),
            background: (0, 0, 0),
            foreground: (200, 255, 255),
            cyan: (0, 255, 255),
            blue: (0, 128, 255),
            orange: (255, 100, 0),
            green: (0, 255, 200),
            red: (255, 0, 80),
            border_glow: (0, 255, 255),
            panel_bg: (0, 10, 20),
        }
    }

    pub fn resolve(id: ThemeId) -> Self {
        match id {
            ThemeId::Jarvis => Self::jarvis(),
            ThemeId::Tron => Self::tron(),
            ThemeId::Tactical => Self::jarvis(),
            ThemeId::Minimal => Self {
                id: ThemeId::Minimal,
                name: "Minimal".into(),
                background: (20, 20, 20),
                foreground: (220, 220, 220),
                cyan: (100, 200, 200),
                blue: (100, 150, 255),
                orange: (255, 180, 100),
                green: (100, 255, 100),
                red: (255, 100, 100),
                border_glow: (80, 80, 80),
                panel_bg: (30, 30, 30),
            },
        }
    }
}
