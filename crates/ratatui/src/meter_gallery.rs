//! Synthetic SegmentedMeter gallery. Generic data only; no product, network,
//! terminal-session or private coordination content.
#![forbid(unsafe_code)]

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::{Block, Borders, Paragraph, Widget},
};
use terminal_ui_contract::{
    meter::{MeterBand, MeterCharset, MeterLayout, MeterSpec, MeterTone, MeterValue, layout_meter},
    theme::NeutralTheme,
};

use crate::meter::SegmentedMeter;

struct Example {
    title: &'static str,
    detail: String,
    spec: MeterSpec,
    value: MeterValue,
}

fn linear(min: f64, max: f64, bands: &[(f64, MeterTone)]) -> MeterSpec {
    MeterSpec::linear(
        min,
        max,
        bands
            .iter()
            .map(|(upper_bound, tone)| MeterBand {
                upper_bound: *upper_bound,
                tone: *tone,
            })
            .collect(),
    )
    .expect("synthetic linear spec")
}

fn examples() -> Vec<Example> {
    vec![
        Example {
            title: "Task completion",
            detail: "64 / 100 completed".into(),
            spec: linear(
                0.0,
                100.0,
                &[(70.0, MeterTone::Progress), (100.0, MeterTone::Success)],
            ),
            value: MeterValue::Numeric(64.0),
        },
        Example {
            title: "Storage capacity",
            detail: "62 / 100 used".into(),
            spec: linear(
                0.0,
                100.0,
                &[
                    (70.0, MeterTone::Success),
                    (90.0, MeterTone::Warning),
                    (100.0, MeterTone::Failure),
                ],
            ),
            value: MeterValue::Numeric(62.0),
        },
        Example {
            title: "Token budget",
            detail: "73 / 100 used".into(),
            spec: linear(
                0.0,
                100.0,
                &[
                    (80.0, MeterTone::Progress),
                    (95.0, MeterTone::Warning),
                    (100.0, MeterTone::Failure),
                ],
            ),
            value: MeterValue::Numeric(73.0),
        },
        Example {
            title: "Temperature",
            detail: "71 C".into(),
            spec: linear(
                20.0,
                100.0,
                &[
                    (60.0, MeterTone::Success),
                    (80.0, MeterTone::Caution),
                    (95.0, MeterTone::Failure),
                    (100.0, MeterTone::Failure),
                ],
            ),
            value: MeterValue::Numeric(71.0),
        },
        Example {
            title: "Network latency",
            detail: "140 ms".into(),
            spec: MeterSpec::equal_bands(
                vec![0.0, 20.0, 100.0, 300.0, 500.0],
                vec![
                    MeterTone::Success,
                    MeterTone::Caution,
                    MeterTone::Warning,
                    MeterTone::Failure,
                ],
            )
            .expect("synthetic equal-band spec"),
            value: MeterValue::Numeric(140.0),
        },
        Example {
            title: "Risk index",
            detail: "55 / 100 generic".into(),
            spec: linear(
                0.0,
                100.0,
                &[
                    (20.0, MeterTone::Success),
                    (60.0, MeterTone::Caution),
                    (90.0, MeterTone::Elevated),
                    (100.0, MeterTone::Failure),
                ],
            ),
            value: MeterValue::Numeric(55.0),
        },
        Example {
            title: "Ordinal class",
            detail: "category 2 / 4".into(),
            spec: MeterSpec::ordinal(
                4,
                vec![
                    MeterTone::Success,
                    MeterTone::Caution,
                    MeterTone::Warning,
                    MeterTone::Failure,
                ],
            )
            .expect("synthetic ordinal spec"),
            value: MeterValue::Category(2),
        },
        Example {
            title: "Unknown",
            detail: "not observed".into(),
            spec: linear(0.0, 100.0, &[(100.0, MeterTone::Progress)]),
            value: MeterValue::Unknown,
        },
        Example {
            title: "Equal bands",
            detail: "30 in [10,50)".into(),
            spec: MeterSpec::equal_bands(
                vec![0.0, 10.0, 50.0, 100.0],
                vec![MeterTone::Success, MeterTone::Caution, MeterTone::Failure],
            )
            .expect("synthetic equal-band spec"),
            value: MeterValue::Numeric(30.0),
        },
    ]
}

/// Draws nine generic meter examples in a 3×3 pane gallery.
pub fn draw_meter_gallery(theme: NeutralTheme, area: Rect, buffer: &mut Buffer) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    // Gallery panes are presentation-only; clip the declared area to the
    // Buffer before Layout/Block/Paragraph rendering. Child widgets then never
    // receive an off-buffer Rect and cannot panic in Buffer indexing.
    let area = area.intersection(buffer.area);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let examples = examples();
    if area.width < 24 || area.height < 6 {
        let layout = layout_meter(
            &examples[0].spec,
            examples[0].value,
            usize::from(area.width),
            MeterCharset::Unicode,
        )
        .expect("fallback layout");
        render_layout(&layout, area, buffer, theme);
        return;
    }
    let rows = Layout::vertical([Constraint::Ratio(1, 3); 3]).split(area);
    for (row, row_area) in rows.iter().enumerate() {
        let columns = Layout::horizontal([Constraint::Ratio(1, 3); 3]).split(*row_area);
        for (column, cell) in columns.iter().enumerate() {
            let index = row * 3 + column;
            if let Some(example) = examples.get(index) {
                draw_example(example, *cell, buffer, theme);
            }
        }
    }
}

fn draw_example(example: &Example, area: Rect, buffer: &mut Buffer, theme: NeutralTheme) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let block = Block::default().borders(Borders::ALL).title(example.title);
    let inner = block.inner(area);
    block.render(area, buffer);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let rows = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(inner);
    if inner.height >= 2 {
        Paragraph::new(example.detail.clone()).render(rows[0], buffer);
    }
    let meter =
        SegmentedMeter::new(&example.spec, example.value, theme).expect("synthetic gallery value");
    meter.render(rows[1], buffer);
}

fn render_layout(layout: &MeterLayout, area: Rect, buffer: &mut Buffer, theme: NeutralTheme) {
    for (x, cell) in layout.cells.iter().enumerate() {
        if x >= usize::from(area.width) {
            break;
        }
        buffer.set_string(
            area.x.saturating_add(x as u16),
            area.y,
            cell.glyph.to_string(),
            crate::theme::meter(theme, cell.tone),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;
    use terminal_ui_contract::theme::ColorLevel;

    #[test]
    fn gallery_covers_nine_generic_examples() {
        assert_eq!(examples().len(), 9);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 100, 30));
        let area = buffer.area;
        draw_meter_gallery(
            NeutralTheme {
                color_level: ColorLevel::None,
            },
            area,
            &mut buffer,
        );
        let text: String = buffer
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<Vec<_>>()
            .join("");
        assert!(text.contains("Task completion"));
        assert!(text.contains("Unknown"));
        assert!(text.contains('?'));
        assert!(text.contains('█') || text.contains('#'));
    }

    #[test]
    fn zero_area_does_not_write_outside_rect() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 12, 4));
        let area = Rect::new(0, 2, 12, 0);
        draw_meter_gallery(
            NeutralTheme {
                color_level: ColorLevel::None,
            },
            area,
            &mut buffer,
        );
        assert!(buffer.content.iter().all(|cell| cell.symbol() == " "));
    }

    #[test]
    fn tiny_area_falls_back_without_panicking() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 12, 4));
        let area = buffer.area;
        draw_meter_gallery(
            NeutralTheme {
                color_level: ColorLevel::None,
            },
            area,
            &mut buffer,
        );
        assert!(buffer.content.iter().any(|cell| cell.symbol() != " "));
    }
}
