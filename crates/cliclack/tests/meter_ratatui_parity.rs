//! Cross-adapter parity: the Ratatui widget and the inline static projection
//! must consume the exact same Core MeterLayout and emit identical glyphs.
use terminal_ui_cliclack::project_meter;
use terminal_ui_contract::{
    meter::{MeterBand, MeterCharset, MeterSpec, MeterTone, MeterValue, layout_meter},
    theme::{ColorLevel, NeutralTheme},
};
use terminal_ui_ratatui::meter::SegmentedMeter;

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

fn ratatui_text(spec: &MeterSpec, value: MeterValue, width: u16, charset: MeterCharset) -> String {
    SegmentedMeter::new(
        spec,
        value,
        NeutralTheme {
            color_level: ColorLevel::None,
        },
    )
    .expect("widget")
    .with_charset(charset)
    .layout_text(width)
    .expect("layout")
}

#[test]
fn both_adapters_render_identical_visible_cells() {
    let spec = spec();
    for width in [0, 1, 2, 8, 16, 32, 64, 80] {
        for value in [
            MeterValue::Numeric(0.0),
            MeterValue::Numeric(12.5),
            MeterValue::Numeric(55.0),
            MeterValue::Numeric(100.0),
            MeterValue::Unknown,
        ] {
            for charset in [MeterCharset::Unicode, MeterCharset::Ascii] {
                let layout = layout_meter(&spec, value, width, charset).expect("layout");
                let inline = project_meter(&layout).plain();
                let ratatui = ratatui_text(&spec, value, width as u16, charset);
                assert_eq!(
                    ratatui, inline,
                    "width={width} value={value:?} charset={charset:?}"
                );
                assert_eq!(inline, layout.text());
                assert_eq!(terminal_ui_contract::text::display_width(&inline), width);
            }
        }
    }
}
