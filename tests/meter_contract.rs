//! Public meter contract vectors and cross-width properties.
use terminal_ui_contract::meter::{
    MeterBand, MeterCellFill, MeterCharset, MeterError, MeterScaleKind, MeterSpec, MeterTone,
    MeterValue, layout_meter,
};

fn linear() -> MeterSpec {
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
    .expect("valid linear spec")
}

#[test]
fn widths_zero_one_two_and_large_are_bounded_and_cell_exact() {
    let spec = linear();
    for width in [0, 1, 2, 8, 16, 32, 64, 80] {
        let layout = layout_meter(
            &spec,
            MeterValue::Numeric(55.0),
            width,
            MeterCharset::Unicode,
        )
        .expect("layout");
        assert_eq!(layout.width(), width);
        assert_eq!(layout.scale, MeterScaleKind::Linear);
        assert_eq!(layout.classification(), Some(1));
        assert_eq!(
            terminal_ui_contract::text::display_width(&layout.text()),
            width
        );
        assert!(layout.cells.iter().all(|cell| matches!(
            cell.fill,
            MeterCellFill::Empty | MeterCellFill::Partial(_) | MeterCellFill::Full
        )));
    }
}

#[test]
fn monotonic_fill_and_threshold_classification_are_independent_of_rounding() {
    let spec = linear();
    let mut last_filled = 0;
    for step in 0..=200 {
        let value = f64::from(step) / 2.0;
        let layout = layout_meter(&spec, MeterValue::Numeric(value), 32, MeterCharset::Unicode)
            .expect("layout");
        let filled = layout
            .cells
            .iter()
            .filter(|cell| cell.fill != MeterCellFill::Empty)
            .count();
        assert!(filled >= last_filled, "value={value}");
        last_filled = filled;
        let expected = if value < 20.0 {
            0
        } else if value < 60.0 {
            1
        } else {
            2
        };
        assert_eq!(layout.classification(), Some(expected), "value={value}");
    }
}

#[test]
fn equal_bands_and_ordinal_are_not_silently_linear() {
    let equal = MeterSpec::equal_bands(
        vec![0.0, 10.0, 50.0, 100.0],
        vec![MeterTone::Success, MeterTone::Caution, MeterTone::Failure],
    )
    .expect("equal bands");
    let layout =
        layout_meter(&equal, MeterValue::Numeric(30.0), 12, MeterCharset::Unicode).expect("layout");
    assert_eq!(layout.scale, MeterScaleKind::EqualBands);
    assert_eq!(layout.classification(), Some(1));
    assert_eq!(
        layout_meter(&equal, MeterValue::Category(1), 12, MeterCharset::Unicode).err(),
        Some(MeterError::ValueScaleMismatch)
    );

    let ordinal = MeterSpec::ordinal(
        3,
        vec![MeterTone::Success, MeterTone::Caution, MeterTone::Failure],
    )
    .expect("ordinal");
    let layout =
        layout_meter(&ordinal, MeterValue::Category(1), 9, MeterCharset::Unicode).expect("layout");
    assert_eq!(layout.scale, MeterScaleKind::Ordinal);
    assert_eq!(layout.classification(), Some(1));
    assert_eq!(layout.text().chars().filter(|c| *c == '█').count(), 6);
    assert_eq!(
        layout_meter(&ordinal, MeterValue::Numeric(1.0), 9, MeterCharset::Unicode).err(),
        Some(MeterError::ValueScaleMismatch)
    );
}

#[test]
fn v3_representative_golden_fixtures_match() {
    let spec = MeterSpec::linear(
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
                upper_bound: 90.0,
                tone: MeterTone::Elevated,
            },
            MeterBand {
                upper_bound: 100.0,
                tone: MeterTone::Failure,
            },
        ],
    )
    .expect("valid spec");
    let golden = include_str!("fixtures/meter-v3-golden.txt")
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(
        layout_meter(&spec, MeterValue::Numeric(55.0), 80, MeterCharset::Unicode)
            .expect("layout")
            .text(),
        golden[0]
    );
    assert_eq!(
        layout_meter(&spec, MeterValue::Numeric(55.0), 80, MeterCharset::Ascii)
            .expect("layout")
            .text(),
        golden[1]
    );
    assert_eq!(
        layout_meter(&spec, MeterValue::Unknown, 8, MeterCharset::Unicode)
            .expect("layout")
            .text(),
        golden[2]
    );
}

#[test]
fn unknown_error_and_zero_are_three_distinct_states() {
    let spec = linear();
    let unknown = layout_meter(&spec, MeterValue::Unknown, 8, MeterCharset::Unicode).unwrap();
    assert!(unknown.unknown);
    assert_eq!(unknown.classification(), None);
    assert_eq!(unknown.text(), "????????");

    let zero = layout_meter(&spec, MeterValue::Numeric(0.0), 8, MeterCharset::Unicode).unwrap();
    assert!(!zero.unknown);
    assert_eq!(zero.classification(), Some(0));
    assert_eq!(zero.text(), "░░░░░░░░");

    assert_eq!(
        layout_meter(&spec, MeterValue::Unknown, 8, MeterCharset::Unicode)
            .unwrap()
            .width(),
        8
    );
    assert_eq!(
        layout_meter(
            &spec,
            MeterValue::Numeric(f64::NAN),
            8,
            MeterCharset::Unicode
        )
        .err(),
        Some(MeterError::NonFiniteValue)
    );
}
