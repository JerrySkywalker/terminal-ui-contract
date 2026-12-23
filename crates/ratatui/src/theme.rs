//! Neutral backend color fallback; all states also have text markers.
use ratatui::style::{Color, Style};
use terminal_ui_contract::{
    meter::MeterTone,
    theme::{
        ColorLevel, ComponentToken, ElevatedSurface, NeutralTheme, SemanticToken, SurfaceToken,
    },
};

pub fn semantic(theme: NeutralTheme, token: SemanticToken) -> Style {
    let (ansi, index, rgb) = match token {
        SemanticToken::Information => (Color::Blue, 33, (80, 150, 220)),
        SemanticToken::Attention => (Color::Yellow, 178, (210, 170, 60)),
        SemanticToken::Failure => (Color::Red, 160, (215, 70, 70)),
        SemanticToken::Unknown => (Color::Gray, 245, (140, 140, 140)),
    };
    color_style(theme, ansi, index, rgb)
}
pub fn component(theme: NeutralTheme, token: ComponentToken) -> Style {
    let color = match token {
        ComponentToken::FocusedBorder | ComponentToken::Selection => Color::Cyan,
        ComponentToken::Title => Color::White,
        ComponentToken::Border => Color::Gray,
    };
    color_style(
        theme,
        color,
        if color == Color::Cyan { 44 } else { 245 },
        if color == Color::Cyan {
            (80, 185, 185)
        } else {
            (150, 150, 150)
        },
    )
}
pub fn surface(theme: NeutralTheme, _token: SurfaceToken) -> Style {
    if theme.color_level == ColorLevel::None {
        Style::default()
    } else {
        Style::default().bg(Color::Reset)
    }
}

/// Elevated Layer-2 inline surface tokens (soft dark-gray background + cyan left accent).
pub fn elevated_surface(theme: NeutralTheme, token: ElevatedSurface) -> Style {
    if theme.color_level == ColorLevel::None {
        return Style::default();
    }
    match token {
        ElevatedSurface::Overlay => Style::default().bg(Color::Indexed(235)),
        ElevatedSurface::OverlaySelected => Style::default().bg(Color::Indexed(237)),
        ElevatedSurface::LeftAccent => Style::default().fg(Color::Cyan).bg(Color::Indexed(235)),
    }
}
/// Foreground-only meter tone mapping. The background remains terminal-default;
/// muted/16-color environments collapse tones while glyphs retain classification.
pub fn meter(theme: NeutralTheme, tone: MeterTone) -> Style {
    let (ansi, index, rgb) = match tone {
        MeterTone::Neutral => (Color::Gray, 245, (170, 170, 170)),
        MeterTone::Progress => (Color::Blue, 33, (80, 150, 220)),
        MeterTone::Success => (Color::Green, 78, (80, 190, 120)),
        MeterTone::Caution => (Color::Yellow, 179, (230, 190, 80)),
        MeterTone::Warning => (Color::Yellow, 214, (230, 150, 60)),
        MeterTone::Elevated => (Color::Red, 208, (220, 110, 70)),
        MeterTone::Failure => (Color::Red, 160, (215, 70, 70)),
        MeterTone::Unknown => (Color::Gray, 245, (140, 140, 140)),
    };
    color_style(theme, ansi, index, rgb)
}
fn color_style(theme: NeutralTheme, ansi: Color, index: u8, rgb: (u8, u8, u8)) -> Style {
    match theme.color_level {
        ColorLevel::None => Style::default(),
        ColorLevel::Ansi16 => Style::default().fg(ansi),
        ColorLevel::Ansi256 => Style::default().fg(Color::Indexed(index)),
        ColorLevel::TrueColor => Style::default().fg(Color::Rgb(rgb.0, rgb.1, rgb.2)),
    }
}
