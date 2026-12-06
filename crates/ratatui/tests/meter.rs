//! TestBackend assertions for the Ratatui SegmentedMeter widget.
use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};
use terminal_ui_contract::{
    meter::{MeterBand, MeterCharset, MeterSpec, MeterTone, MeterValue, layout_meter},
    theme::{ColorLevel, NeutralTheme},
};
use terminal_ui_ratatui::{meter::SegmentedMeter, theme};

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

#[test]
fn widget_writes_exact_core_cells_tones_and_reset_background() {
    let spec = spec();
    let theme = neutral(ColorLevel::TrueColor);
    let layout = layout_meter(&spec, MeterValue::Numeric(55.0), 12, MeterCharset::Unicode).unwrap();
    let mut buffer = Buffer::empty(Rect::new(0, 0, 12, 1));
    let area = buffer.area;
    SegmentedMeter::new(&spec, MeterValue::Numeric(55.0), theme)
        .unwrap()
        .render(area, &mut buffer);
    for (x, cell) in layout.cells.iter().enumerate() {
        assert_eq!(buffer[(x as u16, 0)].symbol(), cell.glyph.to_string());
        assert_eq!(
            buffer[(x as u16, 0)].fg,
            theme::meter(theme, cell.tone).fg.expect("meter foreground")
        );
        assert_eq!(buffer[(x as u16, 0)].bg, Color::Reset);
    }
    assert_eq!(
        (0..12)
            .map(|x| buffer[(x, 0)].symbol().to_owned())
            .collect::<String>(),
        layout.text()
    );
}

#[test]
fn unknown_ascii_and_no_color_are_explicit_and_distinct_from_zero() {
    let spec = spec();
    let no_color = neutral(ColorLevel::None);
    let mut unknown = Buffer::empty(Rect::new(0, 0, 8, 1));
    let area = unknown.area;
    SegmentedMeter::new(&spec, MeterValue::Unknown, no_color)
        .unwrap()
        .render(area, &mut unknown);
    assert_eq!(
        (0..8)
            .map(|x| unknown[(x, 0)].symbol().to_owned())
            .collect::<String>(),
        "????????"
    );
    assert_eq!(unknown[(0, 0)].fg, Color::Reset);

    let mut ascii = Buffer::empty(Rect::new(0, 0, 10, 1));
    let area = ascii.area;
    SegmentedMeter::new(&spec, MeterValue::Numeric(50.0), no_color)
        .unwrap()
        .with_charset(MeterCharset::Ascii)
        .render(area, &mut ascii);
    assert_eq!(
        (0..10)
            .map(|x| ascii[(x, 0)].symbol().to_owned())
            .collect::<String>(),
        "#####-----"
    );
    assert!(ascii.content.iter().all(|cell| cell.bg == Color::Reset));
}

#[test]
fn zero_size_clipping_and_resize_are_safe() {
    let spec = spec();
    let theme = neutral(ColorLevel::Ansi16);

    let mut empty = Buffer::empty(Rect::new(0, 0, 0, 0));
    let area = empty.area;
    SegmentedMeter::new(&spec, MeterValue::Numeric(0.0), theme)
        .unwrap()
        .render(area, &mut empty);
    assert!(empty.content.is_empty());

    let mut clipped = Buffer::empty(Rect::new(0, 0, 20, 4));
    let area = Rect::new(3, 1, 8, 1);
    SegmentedMeter::new(&spec, MeterValue::Numeric(100.0), theme)
        .unwrap()
        .render(area, &mut clipped);
    for y in 0..4 {
        for x in 0..20 {
            let inside = (3..11).contains(&x) && y == 1;
            if inside {
                assert_eq!(clipped[(x, y)].symbol(), "█");
            } else {
                assert_eq!(clipped[(x, y)].symbol(), " ");
                assert_eq!(clipped[(x, y)].fg, Color::Reset);
            }
        }
    }

    let mut resized = Buffer::empty(Rect::new(0, 0, 9, 1));
    let area = resized.area;
    SegmentedMeter::new(&spec, MeterValue::Numeric(55.0), theme)
        .unwrap()
        .render(area, &mut resized);
    let expected =
        layout_meter(&spec, MeterValue::Numeric(55.0), 9, MeterCharset::Unicode).unwrap();
    assert_eq!(
        (0..9)
            .map(|x| resized[(x, 0)].symbol().to_owned())
            .collect::<String>(),
        expected.text()
    );
}

#[test]
fn ansi256_and_truecolor_palettes_are_foreground_only() {
    let spec = spec();
    for level in [
        ColorLevel::Ansi16,
        ColorLevel::Ansi256,
        ColorLevel::TrueColor,
    ] {
        let theme = neutral(level);
        let style = theme::meter(theme, MeterTone::Failure);
        assert!(style.bg.is_none(), "meter style must not set a background");
        assert!(style.fg.is_some());
        let mut buffer = Buffer::empty(Rect::new(0, 0, 4, 1));
        let area = buffer.area;
        SegmentedMeter::new(&spec, MeterValue::Numeric(100.0), theme)
            .unwrap()
            .render(area, &mut buffer);
        assert_eq!(buffer[(0, 0)].bg, Color::Reset);
    }
}
