//! Inline CLI consumer example for the static SegmentedMeter projection.
//! It creates no PromptSession, enters no raw mode, prints no terminal control
//! sequences itself and uses only synthetic generic data.
use terminal_ui_cliclack::{
    AnsiMeterPalette, MeterBand, MeterCharset, MeterSpec, MeterTone, MeterValue, project_meter,
};
use terminal_ui_contract::theme::ColorLevel;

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

fn main() {
    let spec = spec();
    for (label, value) in [
        ("low", MeterValue::Numeric(12.0)),
        ("mid", MeterValue::Numeric(38.0)),
        ("high", MeterValue::Numeric(78.0)),
        ("unknown", MeterValue::Unknown),
    ] {
        let layout =
            terminal_ui_contract::meter::layout_meter(&spec, value, 32, MeterCharset::Unicode)
                .expect("synthetic layout");
        let projection = project_meter(&layout);
        println!("{label:8} plain   |{}|", projection.plain());
        println!(
            "{label:8} ansi16  |{}|",
            projection.styled(&AnsiMeterPalette::new(ColorLevel::Ansi16))
        );
        println!(
            "{label:8} ansi256 |{}|",
            projection.styled(&AnsiMeterPalette::new(ColorLevel::Ansi256))
        );
        println!(
            "{label:8} true    |{}|",
            projection.styled(&AnsiMeterPalette::new(ColorLevel::TrueColor))
        );
        println!(
            "{label:8} none    |{}|",
            projection.styled(&AnsiMeterPalette::new(ColorLevel::None))
        );
        println!(
            "{label:8} ascii   |{}|",
            terminal_ui_cliclack::render_meter_plain(
                &terminal_ui_contract::meter::layout_meter(&spec, value, 32, MeterCharset::Ascii)
                    .expect("synthetic ascii layout")
            )
        );
    }
}
