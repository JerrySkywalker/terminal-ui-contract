//! Ratatui widget for the shared, responsive report table.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};
use terminal_ui_contract::{
    table::{Table, TableCharset, TableRole},
    text::{clip_display_cells, display_width},
    theme::{ComponentToken, NeutralTheme},
};

use crate::theme;

/// Draws the Core layout for the declared width. The caller owns vertical
/// viewport and scroll policy; rows outside the supplied rectangle are clipped.
pub struct ReportTable<'a> {
    table: Table<'a>,
    theme: NeutralTheme,
    charset: TableCharset,
}

impl<'a> ReportTable<'a> {
    #[must_use]
    pub const fn new(table: Table<'a>, theme: NeutralTheme) -> Self {
        Self {
            table,
            theme,
            charset: TableCharset::Unicode,
        }
    }

    #[must_use]
    pub const fn with_charset(mut self, charset: TableCharset) -> Self {
        self.charset = charset;
        self
    }
}

impl Widget for ReportTable<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let visible = area.intersection(buffer.area);
        if visible.is_empty() {
            return;
        }
        let layout = self.table.layout(usize::from(area.width), self.charset);
        let left = usize::from(visible.x - area.x);
        let right = left + usize::from(visible.width);
        let lines: Vec<_> = layout
            .into_lines()
            .into_iter()
            .skip(usize::from(visible.y - area.y))
            .take(usize::from(visible.height))
            .map(|line| {
                let mut x = 0;
                Line::from(
                    line.into_iter()
                        .filter_map(|span| {
                            let span_start = x;
                            x += display_width(&span.text);
                            let start = span_start.max(left);
                            let end = x.min(right);
                            if start >= end {
                                return None;
                            }
                            let text = if start == span_start && end == x {
                                span.text
                            } else {
                                clip_display_cells(&span.text, start - span_start, end - start)
                            };
                            let style = match span.role {
                                TableRole::Header => {
                                    theme::component(self.theme, ComponentToken::Title)
                                }
                                TableRole::Rule => {
                                    theme::component(self.theme, ComponentToken::Border)
                                }
                                TableRole::Body => ratatui::style::Style::default(),
                                TableRole::Semantic(token) => theme::semantic(self.theme, token),
                            };
                            Some(Span::styled(text, style))
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        Paragraph::new(lines).render(visible, buffer);
    }
}
