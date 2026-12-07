//! Static table projection for inline reports, with no terminal/session access.

use terminal_ui_contract::{
    table::{TableLayout, TableRole},
    theme::{ColorLevel, SemanticToken},
};

/// Projects the Core lines with a caller-selected foreground palette.
/// Palette entries are trusted SGR prefixes; return an empty string for
/// unstyled roles. Cell text has already been normalized by Core.
#[must_use]
pub fn render_table_styled(
    layout: &TableLayout,
    palette: impl Fn(TableRole) -> &'static str,
) -> String {
    let mut output = String::new();
    for (index, line) in layout.lines().iter().enumerate() {
        if index > 0 {
            output.push('\n');
        }
        for span in line {
            let prefix = palette(span.role);
            if !prefix.is_empty() && !span.text.is_empty() {
                output.push_str(prefix);
                output.push_str(&span.text);
                output.push_str("\x1b[0m");
            } else {
                output.push_str(&span.text);
            }
        }
    }
    output
}

/// Default foreground SGR for each table role and capability.
#[must_use]
pub fn ansi_table_foreground(level: ColorLevel, role: TableRole) -> &'static str {
    let colors = match role {
        TableRole::Body => return "",
        TableRole::Header => ["\x1b[37m", "\x1b[38;5;252m", "\x1b[38;2;220;220;220m"],
        TableRole::Rule => ["\x1b[90m", "\x1b[38;5;245m", "\x1b[38;2;150;150;150m"],
        TableRole::Semantic(SemanticToken::Information) => {
            ["\x1b[34m", "\x1b[38;5;33m", "\x1b[38;2;80;150;220m"]
        }
        TableRole::Semantic(SemanticToken::Attention) => {
            ["\x1b[33m", "\x1b[38;5;178m", "\x1b[38;2;210;170;60m"]
        }
        TableRole::Semantic(SemanticToken::Failure) => {
            ["\x1b[31m", "\x1b[38;5;160m", "\x1b[38;2;215;70;70m"]
        }
        TableRole::Semantic(SemanticToken::Unknown) => {
            ["\x1b[90m", "\x1b[38;5;245m", "\x1b[38;2;140;140;140m"]
        }
    };
    match level {
        ColorLevel::None => "",
        ColorLevel::Ansi16 => colors[0],
        ColorLevel::Ansi256 => colors[1],
        ColorLevel::TrueColor => colors[2],
    }
}
