//! Segmented meter widget consuming the one Core layout algorithm.
//!
//! The widget never computes scale, fill or glyph geometry itself: it asks
//! `terminal_ui_contract::meter::layout_meter` for the current Rect width on
//! every render, so resize is an ordinary recomputation. It writes only inside
//! the supplied Rect and leaves the terminal background untouched. The declared
//! one-row Rect is intersected with `Buffer::area` before writing, so partial or
//! completely off-buffer Rects clip without panicking.
#![forbid(unsafe_code)]

use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};
use terminal_ui_contract::{
    meter::{MeterCharset, MeterError, MeterLayout, MeterSpec, MeterValue, layout_meter},
    theme::NeutralTheme,
};

use crate::theme;

/// A reusable foreground-only segmented meter widget.
pub struct SegmentedMeter<'a> {
    spec: &'a MeterSpec,
    value: MeterValue,
    theme: NeutralTheme,
    charset: MeterCharset,
}

impl<'a> SegmentedMeter<'a> {
    /// Creates a widget after validating the value against the specification.
    /// `Unknown` is valid for every scale; invalid/out-of-range values are not
    /// silently coerced.
    pub fn new(
        spec: &'a MeterSpec,
        value: MeterValue,
        theme: NeutralTheme,
    ) -> Result<Self, MeterError> {
        spec.validate_value(value)?;
        Ok(Self {
            spec,
            value,
            theme,
            charset: MeterCharset::Unicode,
        })
    }

    /// Selects Unicode eighth blocks (default) or whole-cell ASCII output.
    #[must_use]
    pub const fn with_charset(mut self, charset: MeterCharset) -> Self {
        self.charset = charset;
        self
    }

    /// Current charset selected for this widget.
    #[must_use]
    pub const fn charset(&self) -> MeterCharset {
        self.charset
    }

    /// Computes the exact Core layout that [`Widget::render`] will write.
    /// Exposed for TestBackend parity checks and product preflight.
    pub fn layout(&self, width: u16) -> Result<MeterLayout, MeterError> {
        layout_meter(self.spec, self.value, usize::from(width), self.charset)
    }

    /// Visible glyph text for a width, derived from the same Core layout.
    /// Consumers that only need a plain row can use this without a Buffer.
    pub fn layout_text(&self, width: u16) -> Result<String, MeterError> {
        self.layout(width).map(|layout| layout.text())
    }
}

impl Widget for SegmentedMeter<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        // Only the widget's single visible row is rendered. Intersect that row
        // with the Buffer before writing: Buffer::set_string panics outside the
        // Buffer, and a Rect may be partially or completely off-buffer. The
        // Core layout is still computed from the declared Rect width; clipping
        // only skips already-computed leading/trailing cells, so the numeric
        // proportion is never recomputed from the visible width.
        let row = Rect::new(area.x, area.y, area.width, 1);
        let visible = row.intersection(buffer.area);
        if visible.width == 0 || visible.height == 0 {
            return;
        }
        let Ok(layout) = self.layout(area.width) else {
            return;
        };
        let first = usize::from(visible.x - area.x);
        let count = usize::from(visible.width);
        for (offset, cell) in layout.cells.iter().enumerate().skip(first).take(count) {
            let x = visible
                .x
                .saturating_add(u16::try_from(offset - first).unwrap_or(u16::MAX));
            buffer.set_string(
                x,
                visible.y,
                cell.glyph.to_string(),
                theme::meter(self.theme, cell.tone),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terminal_ui_contract::meter::{MeterBand, MeterTone};

    fn spec() -> MeterSpec {
        MeterSpec::linear(
            0.0,
            100.0,
            vec![
                MeterBand {
                    upper_bound: 50.0,
                    tone: MeterTone::Success,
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
    fn widget_layout_uses_exact_core_width_at_each_rect() {
        let spec = spec();
        let widget = SegmentedMeter::new(
            &spec,
            MeterValue::Numeric(50.0),
            NeutralTheme {
                color_level: terminal_ui_contract::theme::ColorLevel::None,
            },
        )
        .unwrap();
        assert_eq!(widget.layout(0).unwrap().width(), 0);
        assert_eq!(widget.layout(1).unwrap().width(), 1);
        assert_eq!(widget.layout(17).unwrap().width(), 17);
    }

    #[test]
    fn invalid_value_is_reported_at_construction() {
        let spec = spec();
        let result = SegmentedMeter::new(
            &spec,
            MeterValue::Numeric(101.0),
            NeutralTheme {
                color_level: terminal_ui_contract::theme::ColorLevel::None,
            },
        );
        assert!(matches!(result, Err(MeterError::ValueOutOfRange)));
    }
}
