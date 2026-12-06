//! Session-free static projection for [`terminal_ui_contract::meter`].
//!
//! This adapter never creates a prompt session, enters raw mode, changes the
//! global console color policy, prints, flushes or starts a spinner. It returns
//! plain semantic spans and a caller-controlled styled projection. A consumer
//! that writes the returned string owns the final trusted ANSI boundary.
#![forbid(unsafe_code)]

use terminal_ui_contract::{
    meter::{MeterLayout, MeterTone},
    theme::ColorLevel,
};

/// One plain semantic run with a neutral meter tone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeterSpan {
    pub text: String,
    pub tone: MeterTone,
}

/// Static projection of one [`MeterLayout`]. No terminal state is owned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeterProjection {
    spans: Vec<MeterSpan>,
}

impl MeterProjection {
    /// Ordered semantic runs. Literal glyph text is unchanged.
    #[must_use]
    pub fn spans(&self) -> &[MeterSpan] {
        &self.spans
    }

    /// Plain glyph text without ANSI escapes.
    #[must_use]
    pub fn plain(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    /// Glyph text width in terminal display cells.
    #[must_use]
    pub fn width(&self) -> usize {
        terminal_ui_contract::text::display_width(&self.plain())
    }

    /// Styled glyph text using a consumer-supplied palette. The palette returns
    /// a foreground SGR prefix (or an empty string for no color); this adapter
    /// appends one reset after each colored run and never emits a background.
    #[must_use]
    pub fn styled(&self, palette: &dyn MeterPalette) -> String {
        let mut output = String::new();
        for span in &self.spans {
            let prefix = palette.sgr(span.tone);
            if prefix.is_empty() {
                output.push_str(&span.text);
            } else {
                output.push_str(prefix);
                output.push_str(&span.text);
                output.push_str("\x1b[0m");
            }
        }
        output
    }
}

/// Maps neutral meter tones to foreground SGR prefixes. The trait is open so a
/// product can supply its own theme mapping; the default implementation is only
/// a neutral TUC palette, not a product theme.
pub trait MeterPalette {
    /// Foreground SGR prefix, or `""` for no color. Must not set a background.
    fn sgr(&self, tone: MeterTone) -> &'static str;
}

/// Built-in neutral palette at one terminal color depth.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnsiMeterPalette {
    color_level: ColorLevel,
}

impl AnsiMeterPalette {
    #[must_use]
    pub const fn new(color_level: ColorLevel) -> Self {
        Self { color_level }
    }

    #[must_use]
    pub const fn color_level(self) -> ColorLevel {
        self.color_level
    }
}

impl Default for AnsiMeterPalette {
    fn default() -> Self {
        Self::new(ColorLevel::Ansi16)
    }
}

impl MeterPalette for AnsiMeterPalette {
    fn sgr(&self, tone: MeterTone) -> &'static str {
        match self.color_level {
            ColorLevel::None => "",
            ColorLevel::Ansi16 => ansi16(tone),
            ColorLevel::Ansi256 => ansi256(tone),
            ColorLevel::TrueColor => truecolor(tone),
        }
    }
}

fn ansi16(tone: MeterTone) -> &'static str {
    match tone {
        MeterTone::Neutral => "\x1b[37m",
        MeterTone::Progress => "\x1b[36m",
        MeterTone::Success => "\x1b[32m",
        MeterTone::Caution => "\x1b[33m",
        MeterTone::Warning => "\x1b[33m",
        MeterTone::Elevated => "\x1b[31m",
        MeterTone::Failure => "\x1b[31m",
        MeterTone::Unknown => "\x1b[37m",
    }
}

fn ansi256(tone: MeterTone) -> &'static str {
    match tone {
        MeterTone::Neutral => "\x1b[38;5;245m",
        MeterTone::Progress => "\x1b[38;5;33m",
        MeterTone::Success => "\x1b[38;5;78m",
        MeterTone::Caution => "\x1b[38;5;179m",
        MeterTone::Warning => "\x1b[38;5;214m",
        MeterTone::Elevated => "\x1b[38;5;208m",
        MeterTone::Failure => "\x1b[38;5;160m",
        MeterTone::Unknown => "\x1b[38;5;245m",
    }
}

fn truecolor(tone: MeterTone) -> &'static str {
    match tone {
        MeterTone::Neutral => "\x1b[38;2;170;170;170m",
        MeterTone::Progress => "\x1b[38;2;80;150;220m",
        MeterTone::Success => "\x1b[38;2;80;190;120m",
        MeterTone::Caution => "\x1b[38;2;230;190;80m",
        MeterTone::Warning => "\x1b[38;2;230;150;60m",
        MeterTone::Elevated => "\x1b[38;2;220;110;70m",
        MeterTone::Failure => "\x1b[38;2;215;70;70m",
        MeterTone::Unknown => "\x1b[38;2;140;140;140m",
    }
}

/// Projects Core cells into plain semantic runs. Adjacent cells with the same
/// tone are coalesced; glyph text and order are never altered.
#[must_use]
pub fn project_meter(layout: &MeterLayout) -> MeterProjection {
    let mut spans: Vec<MeterSpan> = Vec::new();
    for cell in &layout.cells {
        let glyph = cell.glyph.to_string();
        match spans.last_mut() {
            Some(last) if last.tone == cell.tone => last.text.push_str(&glyph),
            _ => spans.push(MeterSpan {
                text: glyph,
                tone: cell.tone,
            }),
        }
    }
    MeterProjection { spans }
}

/// Convenience for a plain (unstyled) projection.
#[must_use]
pub fn render_meter_plain(layout: &MeterLayout) -> String {
    project_meter(layout).plain()
}

/// Convenience for a styled projection with an explicit palette.
#[must_use]
pub fn render_meter_styled(layout: &MeterLayout, palette: &dyn MeterPalette) -> String {
    project_meter(layout).styled(palette)
}

#[cfg(test)]
mod tests {
    use super::*;
    use terminal_ui_contract::meter::{
        MeterBand, MeterCharset, MeterSpec, MeterValue, layout_meter,
    };

    fn spec() -> MeterSpec {
        MeterSpec::linear(
            0.0,
            100.0,
            vec![
                MeterBand {
                    upper_bound: 20.0,
                    tone: MeterTone::Success,
                },
                MeterBand {
                    upper_bound: 60.0,
                    tone: MeterTone::Caution,
                },
                MeterBand {
                    upper_bound: 100.0,
                    tone: MeterTone::Failure,
                },
            ],
        )
        .unwrap()
    }

    #[test]
    fn static_projection_preserves_width_and_semantic_runs() {
        let layout = layout_meter(
            &spec(),
            MeterValue::Numeric(50.0),
            10,
            MeterCharset::Unicode,
        )
        .unwrap();
        let projection = project_meter(&layout);
        assert_eq!(projection.width(), 10);
        assert_eq!(projection.plain().chars().count(), 10);
        assert_eq!(projection.plain(), layout.text());
        assert_eq!(projection.spans().len(), 3);
        assert_eq!(projection.spans()[0].tone, MeterTone::Success);
        assert_eq!(projection.spans()[1].tone, MeterTone::Caution);
        assert_eq!(projection.spans()[2].tone, MeterTone::Neutral);
    }

    #[test]
    fn styled_projection_uses_foreground_only_palettes() {
        let layout = layout_meter(
            &spec(),
            MeterValue::Numeric(50.0),
            10,
            MeterCharset::Unicode,
        )
        .unwrap();
        let projection = project_meter(&layout);
        let plain = projection.plain();
        for level in [
            ColorLevel::Ansi16,
            ColorLevel::Ansi256,
            ColorLevel::TrueColor,
        ] {
            let styled = projection.styled(&AnsiMeterPalette::new(level));
            assert!(styled.contains("\x1b["));
            assert!(!styled.contains("\x1b[4"));
            let stripped = strip_sgr(&styled);
            assert_eq!(stripped, plain);
        }
        assert_eq!(
            projection.styled(&AnsiMeterPalette::new(ColorLevel::None)),
            plain
        );
    }

    #[test]
    fn unknown_is_visible_and_not_plain_zero() {
        let layout = layout_meter(&spec(), MeterValue::Unknown, 5, MeterCharset::Unicode).unwrap();
        assert_eq!(render_meter_plain(&layout), "?????");
        assert_eq!(project_meter(&layout).spans()[0].tone, MeterTone::Unknown);
    }

    #[test]
    fn no_console_global_state_is_touched_by_projection() {
        let layout =
            layout_meter(&spec(), MeterValue::Numeric(10.0), 4, MeterCharset::Ascii).unwrap();
        let before_stdout = console::colors_enabled();
        let before_stderr = console::colors_enabled_stderr();
        let projection = project_meter(&layout);
        let _ = projection.styled(&AnsiMeterPalette::new(ColorLevel::TrueColor));
        assert_eq!(console::colors_enabled(), before_stdout);
        assert_eq!(console::colors_enabled_stderr(), before_stderr);
    }

    fn strip_sgr(value: &str) -> String {
        let mut out = String::new();
        let mut chars = value.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                for next in chars.by_ref() {
                    if next == 'm' {
                        break;
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}
