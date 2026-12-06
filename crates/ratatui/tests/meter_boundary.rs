//! Focused boundary regressions for the Ratatui SegmentedMeter widget and the
//! synthetic meter gallery. These tests deliberately pass Rects that are not
//! fully inside the Buffer area: Ratatui `Buffer::set_string` panics outside
//! the Buffer, so a widget must intersect its declared Rect before writing.
use ratatui::{
    buffer::{Buffer, Cell},
    layout::Rect,
    style::{Color, Style},
    widgets::Widget,
};
use terminal_ui_contract::{
    meter::{MeterBand, MeterCharset, MeterSpec, MeterTone, MeterValue, layout_meter},
    theme::{ColorLevel, NeutralTheme},
};
use terminal_ui_ratatui::{meter::SegmentedMeter, meter_gallery::draw_meter_gallery, theme};

const SENTINEL: &str = "~";
const SENTINEL_FG: Color = Color::Red;
const SENTINEL_BG: Color = Color::Blue;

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
    .expect("synthetic spec")
}

fn neutral(level: ColorLevel) -> NeutralTheme {
    NeutralTheme { color_level: level }
}

fn sentinel_buffer(area: Rect) -> Buffer {
    let mut buffer = Buffer::empty(area);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            buffer[(x, y)]
                .set_symbol(SENTINEL)
                .set_style(Style::default().fg(SENTINEL_FG).bg(SENTINEL_BG));
        }
    }
    buffer
}

fn assert_sentinel(cell: &Cell, x: u16, y: u16) {
    assert_eq!(
        cell.symbol(),
        SENTINEL,
        "outside cell ({x},{y}) was modified"
    );
    assert_eq!(cell.fg, SENTINEL_FG, "outside fg changed at ({x},{y})");
    assert_eq!(cell.bg, SENTINEL_BG, "outside bg changed at ({x},{y})");
}

fn assert_clipped(
    buffer: &Buffer,
    buffer_area: Rect,
    widget_area: Rect,
    level: ColorLevel,
    value: MeterValue,
    charset: MeterCharset,
) {
    let spec = spec();
    let layout = layout_meter(&spec, value, usize::from(widget_area.width), charset)
        .expect("declared-width layout");
    let row = Rect::new(widget_area.x, widget_area.y, widget_area.width, 1);
    let visible = row.intersection(buffer_area);
    let visible_cells = usize::from(visible.width);
    let visible_row = visible.height > 0;
    for y in buffer_area.top()..buffer_area.bottom() {
        for x in buffer_area.left()..buffer_area.right() {
            let inside = visible_row
                && visible_cells > 0
                && y == visible.y
                && x >= visible.x
                && x < visible.right()
                && x < widget_area.right();
            if inside {
                let index = usize::from(x - widget_area.x);
                assert!(
                    x < widget_area.right(),
                    "write outside declared width at ({x},{y})"
                );
                let expected = &layout.cells[index];
                assert_eq!(
                    buffer[(x, y)].symbol(),
                    expected.glyph.to_string(),
                    "glyph mismatch at ({x},{y})"
                );
                let style = theme::meter(neutral(level), expected.tone);
                assert_eq!(
                    buffer[(x, y)].fg,
                    style.fg.unwrap_or(SENTINEL_FG),
                    "fg mismatch at ({x},{y})"
                );
                // The widget is foreground-only: an existing preset background
                // must remain untouched inside as well as outside.
                assert_eq!(
                    buffer[(x, y)].bg,
                    SENTINEL_BG,
                    "meter must not paint a background at ({x},{y})"
                );
            } else {
                assert_sentinel(&buffer[(x, y)], x, y);
            }
        }
    }
}

fn render_widget(
    buffer_area: Rect,
    widget_area: Rect,
    level: ColorLevel,
    value: MeterValue,
    charset: MeterCharset,
) -> Buffer {
    let mut buffer = sentinel_buffer(buffer_area);
    SegmentedMeter::new(&spec(), value, neutral(level))
        .expect("valid widget")
        .with_charset(charset)
        .render(widget_area, &mut buffer);
    assert_clipped(&buffer, buffer_area, widget_area, level, value, charset);
    buffer
}

#[test]
fn fully_inside_with_nonzero_buffer_origin() {
    let buffer_area = Rect::new(10, 5, 20, 6);
    let widget_area = Rect::new(12, 7, 8, 1);
    let buffer = render_widget(
        buffer_area,
        widget_area,
        ColorLevel::Ansi16,
        MeterValue::Numeric(55.0),
        MeterCharset::Unicode,
    );
    assert_sentinel(&buffer[(10, 5)], 10, 5);
    assert_sentinel(&buffer[(29, 10)], 29, 10);
}

#[test]
fn partial_left_clips_without_recomputing_declared_ratio() {
    let buffer_area = Rect::new(10, 5, 20, 6);
    let widget_area = Rect::new(6, 7, 8, 1);
    let buffer = render_widget(
        buffer_area,
        widget_area,
        ColorLevel::Ansi16,
        MeterValue::Numeric(55.0),
        MeterCharset::Unicode,
    );
    // The 4 cells visible after a 4-cell left clip must be cells 4..8 of the
    // declared width-8 layout, not cells 0..4 of a width-4 recomputation.
    let declared =
        layout_meter(&spec(), MeterValue::Numeric(55.0), 8, MeterCharset::Unicode).unwrap();
    let expected: String = declared.text().chars().skip(4).take(4).collect();
    let actual: String = (10..14)
        .map(|x| buffer[(x, 7)].symbol().to_owned())
        .collect();
    assert_eq!(actual, expected);
    let recomputed = layout_meter(&spec(), MeterValue::Numeric(55.0), 4, MeterCharset::Unicode)
        .unwrap()
        .text();
    assert_ne!(
        expected, recomputed,
        "the fixture must distinguish both paths"
    );
    assert_sentinel(&buffer[(14, 7)], 14, 7);
}

#[test]
fn partial_right_clips_to_buffer_right_edge() {
    let buffer_area = Rect::new(10, 5, 20, 6);
    let widget_area = Rect::new(26, 7, 8, 1);
    let buffer = render_widget(
        buffer_area,
        widget_area,
        ColorLevel::Ansi16,
        MeterValue::Numeric(55.0),
        MeterCharset::Unicode,
    );
    let declared =
        layout_meter(&spec(), MeterValue::Numeric(55.0), 8, MeterCharset::Unicode).unwrap();
    let expected: String = declared.text().chars().take(4).collect();
    let actual: String = (26..30)
        .map(|x| buffer[(x, 7)].symbol().to_owned())
        .collect();
    assert_eq!(actual, expected);
    let recomputed = layout_meter(&spec(), MeterValue::Numeric(55.0), 4, MeterCharset::Unicode)
        .unwrap()
        .text();
    assert_ne!(
        expected, recomputed,
        "the fixture must distinguish both paths"
    );
    assert_sentinel(&buffer[(25, 7)], 25, 7);
    assert_sentinel(&buffer[(10, 8)], 10, 8);
}

#[test]
fn above_buffer_writes_nothing() {
    let buffer_area = Rect::new(10, 5, 20, 6);
    let widget_area = Rect::new(12, 2, 8, 1);
    let buffer = render_widget(
        buffer_area,
        widget_area,
        ColorLevel::Ansi16,
        MeterValue::Numeric(55.0),
        MeterCharset::Unicode,
    );
    assert_sentinel(&buffer[(10, 5)], 10, 5);
    assert_sentinel(&buffer[(19, 7)], 19, 7);
}

#[test]
fn below_buffer_writes_nothing() {
    let buffer_area = Rect::new(10, 5, 20, 6);
    let widget_area = Rect::new(12, 12, 8, 1);
    let buffer = render_widget(
        buffer_area,
        widget_area,
        ColorLevel::Ansi16,
        MeterValue::Numeric(55.0),
        MeterCharset::Unicode,
    );
    assert_sentinel(&buffer[(10, 5)], 10, 5);
    assert_sentinel(&buffer[(19, 10)], 19, 10);
}

#[test]
fn fully_disjoint_writes_nothing() {
    let buffer_area = Rect::new(10, 5, 20, 6);
    let widget_area = Rect::new(0, 0, 8, 1);
    let buffer = render_widget(
        buffer_area,
        widget_area,
        ColorLevel::Ansi16,
        MeterValue::Numeric(55.0),
        MeterCharset::Unicode,
    );
    for y in 5..11 {
        for x in 10..30 {
            assert_sentinel(&buffer[(x, y)], x, y);
        }
    }
}

#[test]
fn zero_width_and_height_write_nothing() {
    for widget_area in [Rect::new(12, 7, 0, 1), Rect::new(12, 7, 8, 0)] {
        let buffer_area = Rect::new(10, 5, 20, 6);
        let mut buffer = sentinel_buffer(buffer_area);
        SegmentedMeter::new(
            &spec(),
            MeterValue::Numeric(55.0),
            neutral(ColorLevel::Ansi16),
        )
        .unwrap()
        .render(widget_area, &mut buffer);
        for y in 5..11 {
            for x in 10..30 {
                assert_sentinel(&buffer[(x, y)], x, y);
            }
        }
    }
}

#[test]
fn resize_then_clip_uses_declared_width_and_buffer_intersection() {
    let mut buffer = sentinel_buffer(Rect::new(10, 5, 20, 6));
    buffer.resize(Rect::new(12, 6, 8, 2));
    for y in 6..8 {
        for x in 12..20 {
            buffer[(x, y)]
                .set_symbol(SENTINEL)
                .set_style(Style::default().fg(SENTINEL_FG).bg(SENTINEL_BG));
        }
    }
    let widget_area = Rect::new(10, 6, 20, 1);
    SegmentedMeter::new(
        &spec(),
        MeterValue::Numeric(100.0),
        neutral(ColorLevel::Ansi16),
    )
    .unwrap()
    .render(widget_area, &mut buffer);
    assert_clipped(
        &buffer,
        Rect::new(12, 6, 8, 2),
        widget_area,
        ColorLevel::Ansi16,
        MeterValue::Numeric(100.0),
        MeterCharset::Unicode,
    );
}

#[test]
fn no_color_path_keeps_presets_outside_and_inside() {
    let buffer_area = Rect::new(10, 5, 20, 6);
    let widget_area = Rect::new(12, 7, 8, 1);
    let buffer = render_widget(
        buffer_area,
        widget_area,
        ColorLevel::None,
        MeterValue::Unknown,
        MeterCharset::Unicode,
    );
    assert_eq!(buffer[(12, 7)].fg, SENTINEL_FG);
    assert_eq!(buffer[(12, 7)].bg, SENTINEL_BG);
    assert_sentinel(&buffer[(11, 7)], 11, 7);
    assert_sentinel(&buffer[(20, 7)], 20, 7);
}

#[test]
fn gallery_partial_outside_does_not_panic_or_write_outside_intersection() {
    let buffer_area = Rect::new(0, 10, 40, 20);
    let gallery_area = Rect::new(5, 5, 30, 15);
    let mut buffer = sentinel_buffer(buffer_area);
    draw_meter_gallery(neutral(ColorLevel::None), gallery_area, &mut buffer);
    let visible = gallery_area.intersection(buffer_area);
    for y in buffer_area.top()..buffer_area.bottom() {
        for x in buffer_area.left()..buffer_area.right() {
            let inside =
                x >= visible.x && x < visible.right() && y >= visible.y && y < visible.bottom();
            if !inside {
                assert_sentinel(&buffer[(x, y)], x, y);
            }
        }
    }
}

#[test]
fn gallery_fallback_partial_outside_does_not_panic() {
    let buffer_area = Rect::new(10, 10, 20, 20);
    // Intersection is (10,11,5,10), width 5 and height 10: this reaches the
    // small-area fallback path with a non-empty clipped area after the fix.
    let gallery_area = Rect::new(5, 11, 10, 10);
    let mut buffer = sentinel_buffer(buffer_area);
    draw_meter_gallery(neutral(ColorLevel::None), gallery_area, &mut buffer);
    let visible = gallery_area.intersection(buffer_area);
    assert!(visible.width > 0 && visible.height > 0);
    for y in buffer_area.top()..buffer_area.bottom() {
        for x in buffer_area.left()..buffer_area.right() {
            let inside =
                x >= visible.x && x < visible.right() && y >= visible.y && y < visible.bottom();
            if !inside {
                assert_sentinel(&buffer[(x, y)], x, y);
            }
        }
    }
}

#[test]
fn gallery_horizontal_clip_does_not_write_outside_intersection() {
    let buffer_area = Rect::new(10, 10, 20, 20);
    let gallery_area = Rect::new(5, 12, 30, 12);
    let mut buffer = sentinel_buffer(buffer_area);
    draw_meter_gallery(neutral(ColorLevel::None), gallery_area, &mut buffer);
    let visible = gallery_area.intersection(buffer_area);
    assert!(visible.width > 0 && visible.height > 0);
    for y in buffer_area.top()..buffer_area.bottom() {
        for x in buffer_area.left()..buffer_area.right() {
            let inside =
                x >= visible.x && x < visible.right() && y >= visible.y && y < visible.bottom();
            if !inside {
                assert_sentinel(&buffer[(x, y)], x, y);
            }
        }
    }
}

#[test]
fn gallery_fully_disjoint_preserves_buffer() {
    let buffer_area = Rect::new(10, 10, 20, 20);
    let gallery_area = Rect::new(50, 50, 30, 15);
    let mut buffer = sentinel_buffer(buffer_area);
    draw_meter_gallery(neutral(ColorLevel::None), gallery_area, &mut buffer);
    for y in 10..30 {
        for x in 10..30 {
            assert_sentinel(&buffer[(x, y)], x, y);
        }
    }
}
