//! Neutral semantic/component/surface tokens; no future CSIS theme dependency.
use crate::chrome::{ColorPolicy, color_enabled};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorLevel {
    None,
    Ansi16,
    Ansi256,
    TrueColor,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SemanticToken {
    Information,
    Attention,
    Failure,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentToken {
    Border,
    FocusedBorder,
    Title,
    Selection,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceToken {
    Base,
    Overlay,
    Footer,
}

/// Semantic inline text/status roles shared across CLI cards, progress rails, and overlays.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum InlineRole {
    #[default]
    Plain,
    Bold,
    Muted,
    Info,
    Success,
    Warning,
    Danger,
    Recovery,
}

impl InlineRole {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "bold" => Self::Bold,
            "muted" => Self::Muted,
            "info" => Self::Info,
            "success" => Self::Success,
            "warning" => Self::Warning,
            "danger" | "error" => Self::Danger,
            "recovery" => Self::Recovery,
            _ => Self::Plain,
        }
    }
}

/// Elevated inline surface tokens (e.g. Layer-2 `/btw` overlays with soft gray elevation).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElevatedSurface {
    Overlay,
    OverlaySelected,
    LeftAccent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NeutralTheme {
    pub color_level: ColorLevel,
}
pub struct ThemeResolver;
impl ThemeResolver {
    pub fn resolve(
        policy: ColorPolicy,
        is_terminal: bool,
        no_color: bool,
        capability: ColorLevel,
    ) -> NeutralTheme {
        NeutralTheme {
            color_level: if color_enabled(policy, is_terminal, no_color) {
                capability
            } else {
                ColorLevel::None
            },
        }
    }
}
