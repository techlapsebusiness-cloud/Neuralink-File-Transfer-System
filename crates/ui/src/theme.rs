use neuralink_config::Theme;
use ratatui::style::{Color, Modifier, Style};

pub struct UiTheme {
    pub inner: Theme,
}

impl UiTheme {
    pub fn from_config(theme: Theme) -> Self {
        Self { inner: theme }
    }

    pub fn bg(&self) -> Color {
        rgb(self.inner.background)
    }

    pub fn fg(&self) -> Color {
        rgb(self.inner.foreground)
    }

    pub fn cyan(&self) -> Color {
        rgb(self.inner.cyan)
    }

    pub fn blue(&self) -> Color {
        rgb(self.inner.blue)
    }

    pub fn orange(&self) -> Color {
        rgb(self.inner.orange)
    }

    pub fn green(&self) -> Color {
        rgb(self.inner.green)
    }

    pub fn red(&self) -> Color {
        rgb(self.inner.red)
    }

    pub fn border(&self) -> Color {
        rgb(self.inner.border_glow)
    }

    pub fn panel_bg(&self) -> Color {
        rgb(self.inner.panel_bg)
    }

    pub fn title_style(&self) -> Style {
        Style::default().fg(self.cyan()).add_modifier(Modifier::BOLD)
    }

    pub fn border_style(&self) -> Style {
        Style::default().fg(self.border())
    }

    pub fn label_style(&self) -> Style {
        Style::default().fg(self.blue()).bg(self.panel_bg())
    }

    pub fn value_style(&self) -> Style {
        Style::default().fg(self.fg()).bg(self.panel_bg())
    }

    pub fn success_style(&self) -> Style {
        Style::default().fg(self.green()).bg(self.panel_bg())
    }

    pub fn warn_style(&self) -> Style {
        Style::default().fg(self.orange()).bg(self.panel_bg())
    }

    pub fn error_style(&self) -> Style {
        Style::default().fg(self.red()).bg(self.panel_bg())
    }

    pub fn dim_style(&self) -> Style {
        Style::default().fg(Color::DarkGray).bg(self.panel_bg())
    }

    pub fn background_style(&self) -> Style {
        Style::default().bg(self.bg())
    }

    pub fn panel_style(&self) -> Style {
        Style::default().fg(self.fg()).bg(self.panel_bg())
    }
}

fn rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::Rgb(r, g, b)
}
