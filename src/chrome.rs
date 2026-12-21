//! Semantic Human chrome tokens independent of a concrete terminal renderer.
use crate::locale::Locale;
use serde::{Deserialize, Serialize};

/// A user-facing color policy shared by terminal consumers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorPolicy {
    /// Enable color only for an interactive terminal that did not opt out.
    #[default]
    Auto,
    /// Enable color even for redirected Human output unless `NO_COLOR` is set.
    Always,
    /// Use terminal defaults only.
    Never,
}

impl ColorPolicy {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Always => "always",
            Self::Never => "never",
        }
    }
}

/// Shared four-mode rail visibility contract across Layer-1 outer command spines
/// (`┌`/`│`/`└`) and Layer-2 inner elevated overlay accents (`▎`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RailMode {
    /// Show both Layer-1 outer spine and Layer-2 inner accent edge (default).
    #[default]
    On,
    /// Hide both outer spine and inner accent edge (minimal borderless style).
    Off,
    /// Show Layer-1 outer spine only; hide Layer-2 inner accent edge.
    OuterOnly,
    /// Hide Layer-1 outer spine; show Layer-2 inner accent edge only (pure `/btw` style).
    InnerOnly,
}

impl RailMode {
    pub const ALL: [Self; 4] = [Self::On, Self::Off, Self::OuterOnly, Self::InnerOnly];

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "both" => Some(Self::On),
            "off" | "false" | "none" => Some(Self::Off),
            "outer-only" | "outer" => Some(Self::OuterOnly),
            "inner-only" | "inner" => Some(Self::InnerOnly),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::OuterOnly => "outer-only",
            Self::InnerOnly => "inner-only",
        }
    }

    pub const fn show_outer(self) -> bool {
        matches!(self, Self::On | Self::OuterOnly)
    }

    pub const fn show_inner(self) -> bool {
        matches!(self, Self::On | Self::InnerOnly)
    }

    /// Map legacy boolean `left_rail` settings (`true` -> `On`, `false` -> `Off`).
    pub const fn from_legacy_bool(enabled: bool) -> Self {
        if enabled { Self::On } else { Self::Off }
    }
}

/// Shared list/table layout density contract.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Density {
    #[default]
    Compact,
    Full,
}

impl Density {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "compact" => Some(Self::Compact),
            "full" => Some(Self::Full),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Full => "full",
        }
    }
}

/// Shared terminal progress animation / motion policy.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MotionPolicy {
    #[default]
    Auto,
    Always,
    Never,
}

impl MotionPolicy {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Always => "always",
            Self::Never => "never",
        }
    }
}

/// Pure, storage-agnostic appearance preferences shared by TUC consumers.
/// Each product remains responsible for its own persistence path, scope, and privilege boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppearancePrefs {
    pub locale: Locale,
    pub color: ColorPolicy,
    pub density: Density,
    pub motion: MotionPolicy,
    pub rail: RailMode,
}

impl Default for AppearancePrefs {
    fn default() -> Self {
        Self {
            locale: Locale::EnUs,
            color: ColorPolicy::Auto,
            density: Density::Compact,
            motion: MotionPolicy::Auto,
            rail: RailMode::On,
        }
    }
}

/// A chrome role which a consumer maps to its terminal library's style type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChromeToken {
    Base,
    HeaderTitle,
    Border,
    Footer,
    CurrentScreen,
    Overlay,
}

/// Returns whether the shared Human chrome may use color.
#[must_use]
pub const fn color_enabled(policy: ColorPolicy, is_terminal: bool, no_color_is_set: bool) -> bool {
    match policy {
        ColorPolicy::Never => false,
        ColorPolicy::Auto => is_terminal && !no_color_is_set,
        ColorPolicy::Always => !no_color_is_set,
    }
}

#[cfg(test)]
mod tests {
    use super::{AppearancePrefs, ColorPolicy, Density, MotionPolicy, RailMode, color_enabled};

    #[test]
    fn no_color_is_a_global_human_chrome_opt_out() {
        assert!(!color_enabled(ColorPolicy::Always, true, true));
        assert!(!color_enabled(ColorPolicy::Auto, true, true));
        assert!(!color_enabled(ColorPolicy::Never, true, false));
        assert!(color_enabled(ColorPolicy::Auto, true, false));
        assert!(color_enabled(ColorPolicy::Always, false, false));
    }

    #[test]
    fn rail_mode_four_states_and_legacy_mapping() {
        assert_eq!(RailMode::parse("on"), Some(RailMode::On));
        assert_eq!(RailMode::parse("off"), Some(RailMode::Off));
        assert_eq!(RailMode::parse("outer-only"), Some(RailMode::OuterOnly));
        assert_eq!(RailMode::parse("inner-only"), Some(RailMode::InnerOnly));
        assert_eq!(RailMode::parse("outer"), Some(RailMode::OuterOnly));
        assert_eq!(RailMode::parse("inner"), Some(RailMode::InnerOnly));
        assert_eq!(RailMode::parse("bogus"), None);

        assert!(RailMode::On.show_outer() && RailMode::On.show_inner());
        assert!(!RailMode::Off.show_outer() && !RailMode::Off.show_inner());
        assert!(RailMode::OuterOnly.show_outer() && !RailMode::OuterOnly.show_inner());
        assert!(!RailMode::InnerOnly.show_outer() && RailMode::InnerOnly.show_inner());

        assert_eq!(RailMode::from_legacy_bool(true), RailMode::On);
        assert_eq!(RailMode::from_legacy_bool(false), RailMode::Off);
        for mode in RailMode::ALL {
            assert_eq!(RailMode::parse(mode.as_str()), Some(mode));
        }

        let prefs = AppearancePrefs::default();
        assert_eq!(prefs.rail, RailMode::On);
        assert_eq!(prefs.density, Density::Compact);
        assert_eq!(prefs.motion, MotionPolicy::Auto);
    }
}
