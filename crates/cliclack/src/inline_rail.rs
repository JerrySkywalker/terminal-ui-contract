//! Shared non-interactive column-0 rail chrome and inline semantic styling.
//!
//! Respects `RailMode::show_outer()` consistently across CLI cards, progress streams,
//! error cards, and settled overlay summaries.
use terminal_ui_contract::{chrome::RailMode, theme::InlineRole};

/// Style text using the shared TUC inline semantic palette.
pub fn style_inline_role(text: &str, role: InlineRole, color: bool) -> String {
    if !color {
        return text.to_owned();
    }
    let code = match role {
        InlineRole::Plain => return text.to_owned(),
        InlineRole::Bold => "\x1b[1m",
        InlineRole::Muted => "\x1b[90m",
        InlineRole::Info => "\x1b[36m",
        InlineRole::Success => "\x1b[32m",
        InlineRole::Warning => "\x1b[33m",
        InlineRole::Danger => "\x1b[31m",
        InlineRole::Recovery => "\x1b[35m",
    };
    format!("{code}{text}\x1b[0m")
}

/// Column-0 outer rail helper respecting `RailMode`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RailChrome {
    pub rail: RailMode,
    pub color: bool,
}

impl RailChrome {
    pub const fn new(rail: RailMode, color: bool) -> Self {
        Self { rail, color }
    }

    pub const fn show_outer(self) -> bool {
        self.rail.show_outer()
    }

    pub const fn show_inner(self) -> bool {
        self.rail.show_inner()
    }

    /// Leading start marker (`┌  ` when outer rail is visible, else empty).
    pub fn start_prefix(self) -> String {
        if self.show_outer() {
            format!(
                "{}  ",
                style_inline_role("┌", InlineRole::Muted, self.color)
            )
        } else {
            String::new()
        }
    }

    /// Standalone vertical spine line (`│` when outer rail is visible, else empty).
    pub fn bar_line(self) -> String {
        if self.show_outer() {
            style_inline_role("│", InlineRole::Muted, self.color)
        } else {
            String::new()
        }
    }

    /// Content row prefix (`│  ` when outer rail is visible, else 3-space aligned indent).
    pub fn body_prefix(self) -> String {
        if self.show_outer() {
            format!(
                "{}  ",
                style_inline_role("│", InlineRole::Muted, self.color)
            )
        } else {
            "   ".to_owned()
        }
    }

    /// Closing footer marker (`└  ` when outer rail is visible, else empty).
    pub fn end_prefix(self) -> String {
        if self.show_outer() {
            format!(
                "{}  ",
                style_inline_role("└", InlineRole::Muted, self.color)
            )
        } else {
            String::new()
        }
    }

    /// Bare closing corner (`└` when outer rail is visible, else empty).
    pub fn end_cap(self) -> String {
        if self.show_outer() {
            style_inline_role("└", InlineRole::Muted, self.color)
        } else {
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_chrome_respects_all_four_modes() {
        let on = RailChrome::new(RailMode::On, false);
        assert_eq!(on.start_prefix(), "┌  ");
        assert_eq!(on.bar_line(), "│");
        assert_eq!(on.body_prefix(), "│  ");
        assert_eq!(on.end_prefix(), "└  ");

        let outer = RailChrome::new(RailMode::OuterOnly, false);
        assert!(outer.show_outer() && !outer.show_inner());
        assert_eq!(outer.body_prefix(), "│  ");

        let inner = RailChrome::new(RailMode::InnerOnly, false);
        assert!(!inner.show_outer() && inner.show_inner());
        assert_eq!(inner.start_prefix(), "");
        assert_eq!(inner.bar_line(), "");
        assert_eq!(inner.body_prefix(), "   ");
        assert_eq!(inner.end_prefix(), "");

        let off = RailChrome::new(RailMode::Off, false);
        assert!(!off.show_outer() && !off.show_inner());
        assert_eq!(off.body_prefix(), "   ");
    }
}
