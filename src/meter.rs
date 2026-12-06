//! Additive, backend-neutral segmented meter contract.
//!
//! This module is pure computation: no terminal, I/O, global state, product
//! thresholds or background worker. Adapters consume [`MeterLayout`] and map
//! [`MeterTone`] to their own foreground palette at the final render boundary.
#![forbid(unsafe_code)]

use std::fmt;

/// Maximum accepted meter width in display cells. This bounds allocation for
/// untrusted or accidental callers; terminal widths are normally far smaller.
pub const MAX_METER_WIDTH: usize = 65_536;
/// Maximum accepted bands/categories in one specification.
pub const MAX_METER_BANDS: usize = 256;

const UNICODE_EMPTY: char = '░';
const ASCII_EMPTY: char = '-';
const UNKNOWN_GLYPH: char = '?';
const UNICODE_EIGHTHS: [char; 8] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];

/// Neutral semantic tone. The core never chooses RGB, ANSI codes or a theme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeterTone {
    Neutral,
    Progress,
    Success,
    Caution,
    Warning,
    Elevated,
    Failure,
    Unknown,
}

/// Glyph family selected by the consumer's output mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeterCharset {
    Unicode,
    Ascii,
}

/// Scale identity carried by a layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeterScaleKind {
    Linear,
    EqualBands,
    Ordinal,
}

/// Public scale description. A validated [`MeterSpec`] always owns a valid
/// instance of this description, but constructing it does not create a meter.
#[derive(Clone, Debug, PartialEq)]
pub enum MeterScale {
    Linear { min: f64, max: f64 },
    EqualBands { boundaries: Vec<f64> },
    Ordinal { categories: usize },
}

/// One measured input value. Category indices are zero-based.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MeterValue {
    Numeric(f64),
    Category(usize),
    Unknown,
}

/// One numeric band. `upper_bound` is the exclusive upper bound except for the
/// final band, whose upper bound is the scale maximum and is inclusive at max.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterBand {
    pub upper_bound: f64,
    pub tone: MeterTone,
}

#[derive(Clone, Debug, PartialEq)]
enum SpecKind {
    Linear {
        min: f64,
        max: f64,
        bands: Vec<MeterBand>,
    },
    EqualBands {
        boundaries: Vec<f64>,
        tones: Vec<MeterTone>,
    },
    Ordinal {
        categories: usize,
        tones: Vec<MeterTone>,
    },
}

/// Validated meter specification. Invalid bounds, unordered thresholds,
/// non-finite values and mismatched category/tone counts cannot be constructed
/// through the public constructors.
#[derive(Clone, Debug, PartialEq)]
pub struct MeterSpec {
    kind: SpecKind,
}

/// One display cell in a [MeterLayout].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeterCellFill {
    Empty,
    /// One to seven eighths of the terminal cell (Unicode only).
    Partial(u8),
    Full,
    /// Unknown occupies cells with a `?` glyph; it is never rendered as zero.
    Unknown,
}

/// One display cell with its semantic tone and final glyph. The glyph is chosen
/// in Core so both adapters render the exact same visible sequence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MeterCell {
    pub fill: MeterCellFill,
    pub tone: MeterTone,
    pub glyph: char,
}

/// Deterministic backend-neutral result of [`layout_meter`].
#[derive(Clone, Debug, PartialEq)]
pub struct MeterLayout {
    pub cells: Vec<MeterCell>,
    /// Identity of the scale that produced this layout.
    pub scale: MeterScaleKind,
    /// Band/category index derived from the raw value, never from rounded fill.
    pub classification: Option<usize>,
    /// True only for [`MeterValue::Unknown`]. Unknown is not an error or zero.
    pub unknown: bool,
}

impl MeterLayout {
    /// Number of display cells (each glyph is one display cell).
    #[must_use]
    pub fn width(&self) -> usize {
        self.cells.len()
    }

    /// Whether this layout represents an unknown value.
    #[must_use]
    pub const fn is_unknown(&self) -> bool {
        self.unknown
    }

    /// Raw-value classification index, if the value was known.
    #[must_use]
    pub const fn classification(&self) -> Option<usize> {
        self.classification
    }

    /// Concatenates the final glyphs. Useful for static plain projections.
    #[must_use]
    pub fn text(&self) -> String {
        self.cells.iter().map(|cell| cell.glyph).collect()
    }
}

/// Explicit error vocabulary. Validation errors and value errors stay distinct.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeterError {
    /// A linear or equal-band scale is empty, reversed or not representable.
    InvalidScale,
    /// Numeric bands are empty, non-increasing, non-finite or do not end at max.
    InvalidBands,
    /// Ordinal/category or equal-band tone count does not match the declared bands.
    InvalidTones,
    /// A numeric value is NaN or infinite.
    NonFiniteValue,
    /// A numeric value was supplied to an ordinal scale, or a category to a
    /// numeric scale.
    ValueScaleMismatch,
    /// A known value lies outside the scale.
    ValueOutOfRange,
    /// Requested width exceeds [`MAX_METER_WIDTH`].
    WidthTooLarge,
}

impl fmt::Display for MeterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidScale => "invalid meter scale",
            Self::InvalidBands => "invalid meter bands",
            Self::InvalidTones => "invalid meter tones",
            Self::NonFiniteValue => "non-finite meter value",
            Self::ValueScaleMismatch => "meter value does not match scale kind",
            Self::ValueOutOfRange => "meter value is outside the scale",
            Self::WidthTooLarge => "meter width exceeds the bounded maximum",
        })
    }
}

impl std::error::Error for MeterError {}

fn finite(value: f64) -> bool {
    value.is_finite()
}

fn strict_increasing(values: &[f64]) -> bool {
    values.windows(2).all(|pair| pair[0] < pair[1])
}

fn adjacent_spans_finite(values: &[f64]) -> bool {
    values.windows(2).all(|pair| {
        let span = pair[1] - pair[0];
        finite(span) && span > 0.0
    })
}

impl MeterSpec {
    /// Constructs a validated linear meter.
    ///
    /// `bands` supplies the ordered upper bounds and tones. The first upper
    /// bound must be greater than `min`; the final upper bound must equal `max`.
    pub fn linear(min: f64, max: f64, bands: Vec<MeterBand>) -> Result<Self, MeterError> {
        if !finite(min) || !finite(max) || min >= max {
            return Err(MeterError::InvalidScale);
        }
        let span = max - min;
        let half_span = max / 2.0 - min / 2.0;
        if !((finite(span) && span > 0.0) || (finite(half_span) && half_span > 0.0)) {
            return Err(MeterError::InvalidScale);
        }
        if bands.is_empty()
            || bands.len() > MAX_METER_BANDS
            || !bands.iter().all(|band| finite(band.upper_bound))
            || !bands
                .windows(2)
                .all(|pair| pair[0].upper_bound < pair[1].upper_bound)
            || bands[0].upper_bound <= min
            || bands.last().is_some_and(|band| band.upper_bound != max)
        {
            return Err(MeterError::InvalidBands);
        }
        Ok(Self {
            kind: SpecKind::Linear { min, max, bands },
        })
    }

    /// Constructs a validated equal-band (non-linear visual) meter.
    ///
    /// `boundaries` must contain the scale minimum, every band boundary and the
    /// scale maximum; `tones` has exactly `boundaries.len() - 1` entries. Each
    /// band occupies an equal visual width and retains local relative position.
    pub fn equal_bands(boundaries: Vec<f64>, tones: Vec<MeterTone>) -> Result<Self, MeterError> {
        if boundaries.len() < 2
            || boundaries.len() > MAX_METER_BANDS + 1
            || !boundaries.iter().copied().all(finite)
            || !strict_increasing(&boundaries)
            || !adjacent_spans_finite(&boundaries)
        {
            return Err(MeterError::InvalidScale);
        }
        if tones.len() != boundaries.len() - 1 {
            return Err(MeterError::InvalidTones);
        }
        Ok(Self {
            kind: SpecKind::EqualBands { boundaries, tones },
        })
    }

    /// Constructs a validated ordinal meter. Each ordered category owns one tone.
    pub fn ordinal(categories: usize, tones: Vec<MeterTone>) -> Result<Self, MeterError> {
        if categories == 0 || categories > MAX_METER_BANDS {
            return Err(MeterError::InvalidScale);
        }
        if tones.len() != categories {
            return Err(MeterError::InvalidTones);
        }
        Ok(Self {
            kind: SpecKind::Ordinal { categories, tones },
        })
    }

    /// Public description of the validated scale.
    #[must_use]
    pub fn scale(&self) -> MeterScale {
        match &self.kind {
            SpecKind::Linear { min, max, .. } => MeterScale::Linear {
                min: *min,
                max: *max,
            },
            SpecKind::EqualBands { boundaries, .. } => MeterScale::EqualBands {
                boundaries: boundaries.clone(),
            },
            SpecKind::Ordinal { categories, .. } => MeterScale::Ordinal {
                categories: *categories,
            },
        }
    }

    /// Identity of the scale kind.
    #[must_use]
    pub const fn scale_kind(&self) -> MeterScaleKind {
        match &self.kind {
            SpecKind::Linear { .. } => MeterScaleKind::Linear,
            SpecKind::EqualBands { .. } => MeterScaleKind::EqualBands,
            SpecKind::Ordinal { .. } => MeterScaleKind::Ordinal,
        }
    }

    /// Number of numeric bands or ordinal categories.
    #[must_use]
    pub fn band_count(&self) -> usize {
        match &self.kind {
            SpecKind::Linear { bands, .. } => bands.len(),
            SpecKind::EqualBands { tones, .. } => tones.len(),
            SpecKind::Ordinal { categories, .. } => *categories,
        }
    }

    /// Numeric bands represented as one upper bound plus tone per band.
    ///
    /// Linear specifications return their stored bands; equal-band specifications
    /// derive the view from the single boundary source; ordinal scales return an
    /// empty list.
    #[must_use]
    pub fn bands(&self) -> Vec<MeterBand> {
        match &self.kind {
            SpecKind::Linear { bands, .. } => bands.clone(),
            SpecKind::EqualBands { boundaries, tones } => boundaries
                .windows(2)
                .zip(tones.iter().copied())
                .map(|(pair, tone)| MeterBand {
                    upper_bound: pair[1],
                    tone,
                })
                .collect(),
            SpecKind::Ordinal { .. } => Vec::new(),
        }
    }

    /// Ordered tones for ordinal and equal-band scales; linear returns its band tones.
    #[must_use]
    pub fn tones(&self) -> Vec<MeterTone> {
        match &self.kind {
            SpecKind::Linear { bands, .. } => bands.iter().map(|band| band.tone).collect(),
            SpecKind::EqualBands { tones, .. } => tones.clone(),
            SpecKind::Ordinal { tones, .. } => tones.clone(),
        }
    }

    /// Validates the value/scale pairing without computing geometry.
    pub fn validate_value(&self, value: MeterValue) -> Result<(), MeterError> {
        match (value, &self.kind) {
            (MeterValue::Unknown, _) => Ok(()),
            (MeterValue::Numeric(value), SpecKind::Linear { .. })
            | (MeterValue::Numeric(value), SpecKind::EqualBands { .. }) => {
                let (min, max) = match &self.kind {
                    SpecKind::Linear { min, max, .. } => (*min, *max),
                    SpecKind::EqualBands { boundaries, .. } => (
                        *boundaries.first().ok_or(MeterError::InvalidScale)?,
                        *boundaries.last().ok_or(MeterError::InvalidScale)?,
                    ),
                    SpecKind::Ordinal { .. } => return Err(MeterError::ValueScaleMismatch),
                };
                if !finite(value) {
                    Err(MeterError::NonFiniteValue)
                } else if value < min || value > max {
                    Err(MeterError::ValueOutOfRange)
                } else {
                    Ok(())
                }
            }
            (MeterValue::Category(index), SpecKind::Ordinal { categories, .. }) => {
                if index < *categories {
                    Ok(())
                } else {
                    Err(MeterError::ValueOutOfRange)
                }
            }
            _ => Err(MeterError::ValueScaleMismatch),
        }
    }

    fn classification_and_position(&self, value: MeterValue) -> Result<(usize, f64), MeterError> {
        self.validate_value(value)?;
        match (&self.kind, value) {
            (SpecKind::Linear { min, max, bands }, MeterValue::Numeric(value)) => {
                let mut index = bands.len() - 1;
                for (band_index, band) in bands.iter().enumerate() {
                    if value < band.upper_bound {
                        index = band_index;
                        break;
                    }
                }
                Ok((index, linear_position(*min, *max, value)))
            }
            (SpecKind::EqualBands { boundaries, .. }, MeterValue::Numeric(value)) => {
                let count = boundaries.len() - 1;
                let mut index = count - 1;
                for (boundary_index, boundary) in boundaries.iter().enumerate().skip(1) {
                    if value < *boundary {
                        index = boundary_index - 1;
                        break;
                    }
                }
                let lower = boundaries[index];
                let upper = boundaries[index + 1];
                let local = ((value - lower) / (upper - lower)).clamp(0.0, 1.0);
                Ok((index, (index as f64 + local) / count as f64))
            }
            (SpecKind::Ordinal { categories, .. }, MeterValue::Category(index)) => {
                Ok((index, (index as f64 + 1.0) / *categories as f64))
            }
            _ => Err(MeterError::ValueScaleMismatch),
        }
    }

    fn tone_at_position(&self, position: f64) -> MeterTone {
        let position = position.clamp(0.0, 1.0);
        match &self.kind {
            SpecKind::Linear { min, max, bands } => {
                let value = linear_value(*min, *max, position);
                let mut index = bands.len() - 1;
                for (band_index, band) in bands.iter().enumerate() {
                    if value < band.upper_bound {
                        index = band_index;
                        break;
                    }
                }
                bands[index].tone
            }
            SpecKind::EqualBands { tones, .. } => {
                let count = tones.len();
                let index = ((position * count as f64).floor() as usize).min(count - 1);
                tones[index]
            }
            SpecKind::Ordinal { tones, .. } => {
                let count = tones.len();
                let index = ((position * count as f64).floor() as usize).min(count - 1);
                tones[index]
            }
        }
    }

    fn tone_for_classification(&self, classification: usize) -> MeterTone {
        match &self.kind {
            SpecKind::Linear { bands, .. } => bands
                .get(classification)
                .map_or(MeterTone::Unknown, |band| band.tone),
            SpecKind::EqualBands { tones, .. } => tones
                .get(classification)
                .copied()
                .unwrap_or(MeterTone::Unknown),
            SpecKind::Ordinal { tones, .. } => tones
                .get(classification)
                .copied()
                .unwrap_or(MeterTone::Unknown),
        }
    }
}

fn linear_position(min: f64, max: f64, value: f64) -> f64 {
    let span = max - min;
    if finite(span) && span > 0.0 {
        ((value - min) / span).clamp(0.0, 1.0)
    } else {
        let half_span = max / 2.0 - min / 2.0;
        ((value / 2.0 - min / 2.0) / half_span).clamp(0.0, 1.0)
    }
}

fn linear_value(min: f64, max: f64, position: f64) -> f64 {
    let span = max - min;
    if finite(span) && span > 0.0 {
        min + position * span
    } else {
        let half_span = max / 2.0 - min / 2.0;
        (min / 2.0 + position * half_span) * 2.0
    }
}

fn empty_glyph(charset: MeterCharset) -> char {
    match charset {
        MeterCharset::Unicode => UNICODE_EMPTY,
        MeterCharset::Ascii => ASCII_EMPTY,
    }
}

fn full_glyph(charset: MeterCharset) -> char {
    match charset {
        MeterCharset::Unicode => UNICODE_EIGHTHS[7],
        MeterCharset::Ascii => '#',
    }
}

fn partial_glyph(eighths: u8) -> char {
    UNICODE_EIGHTHS[usize::from(eighths.saturating_sub(1).min(7))]
}

/// Computes the single authoritative meter layout.
///
/// The function is deterministic, has no I/O or global state, rejects invalid
/// specifications/values and never panics on bounded input. Unicode uses
/// one-eighth partial cells; ASCII uses whole cells; unknown uses `?` cells and
/// never becomes numeric zero.
pub fn layout_meter(
    spec: &MeterSpec,
    value: MeterValue,
    width: usize,
    charset: MeterCharset,
) -> Result<MeterLayout, MeterError> {
    if width > MAX_METER_WIDTH {
        return Err(MeterError::WidthTooLarge);
    }
    spec.validate_value(value)?;
    let scale = spec.scale_kind();

    if matches!(value, MeterValue::Unknown) {
        return Ok(MeterLayout {
            cells: vec![
                MeterCell {
                    fill: MeterCellFill::Unknown,
                    tone: MeterTone::Unknown,
                    glyph: UNKNOWN_GLYPH,
                };
                width
            ],
            scale,
            classification: None,
            unknown: true,
        });
    }

    let (classification, position) = spec.classification_and_position(value)?;
    let mut cells = vec![
        MeterCell {
            fill: MeterCellFill::Empty,
            tone: MeterTone::Neutral,
            glyph: empty_glyph(charset),
        };
        width
    ];
    if width == 0 {
        return Ok(MeterLayout {
            cells,
            scale,
            classification: Some(classification),
            unknown: false,
        });
    }

    match charset {
        MeterCharset::Unicode => {
            let scaled = position * width as f64 * 8.0;
            let total_eighths = scaled.round().clamp(0.0, (width * 8) as f64) as usize;
            for (index, cell) in cells.iter_mut().enumerate() {
                let filled = total_eighths.saturating_sub(index.saturating_mul(8)).min(8) as u8;
                if filled == 0 {
                    continue;
                }
                let tone = if width == 1 {
                    spec.tone_for_classification(classification)
                } else {
                    spec.tone_at_position((index as f64 + 0.5) / width as f64)
                };
                if filled == 8 {
                    *cell = MeterCell {
                        fill: MeterCellFill::Full,
                        tone,
                        glyph: full_glyph(charset),
                    };
                } else {
                    *cell = MeterCell {
                        fill: MeterCellFill::Partial(filled),
                        tone,
                        glyph: partial_glyph(filled),
                    };
                }
            }
        }
        MeterCharset::Ascii => {
            let total_cells = (position * width as f64).round().clamp(0.0, width as f64) as usize;
            for (index, cell) in cells.iter_mut().enumerate().take(total_cells) {
                let tone = if width == 1 {
                    spec.tone_for_classification(classification)
                } else {
                    spec.tone_at_position((index as f64 + 0.5) / width as f64)
                };
                *cell = MeterCell {
                    fill: MeterCellFill::Full,
                    tone,
                    glyph: full_glyph(charset),
                };
            }
        }
    }

    Ok(MeterLayout {
        cells,
        scale,
        classification: Some(classification),
        unknown: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::display_width;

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
        .unwrap()
    }

    fn equal_bands() -> MeterSpec {
        MeterSpec::equal_bands(
            vec![0.0, 10.0, 50.0, 100.0],
            vec![MeterTone::Success, MeterTone::Caution, MeterTone::Failure],
        )
        .unwrap()
    }

    fn ordinal() -> MeterSpec {
        MeterSpec::ordinal(
            4,
            vec![
                MeterTone::Success,
                MeterTone::Caution,
                MeterTone::Warning,
                MeterTone::Failure,
            ],
        )
        .unwrap()
    }

    #[test]
    fn invalid_specs_are_refused() {
        assert_eq!(
            MeterSpec::linear(1.0, 1.0, vec![]).err(),
            Some(MeterError::InvalidScale)
        );
        assert_eq!(
            MeterSpec::linear(0.0, f64::INFINITY, vec![]).err(),
            Some(MeterError::InvalidScale)
        );
        assert_eq!(
            MeterSpec::linear(
                0.0,
                100.0,
                vec![MeterBand {
                    upper_bound: 50.0,
                    tone: MeterTone::Success,
                }]
            )
            .err(),
            Some(MeterError::InvalidBands)
        );
        assert_eq!(
            MeterSpec::linear(
                0.0,
                100.0,
                vec![
                    MeterBand {
                        upper_bound: 60.0,
                        tone: MeterTone::Success
                    },
                    MeterBand {
                        upper_bound: 20.0,
                        tone: MeterTone::Failure
                    }
                ]
            )
            .err(),
            Some(MeterError::InvalidBands)
        );
        assert_eq!(
            MeterSpec::equal_bands(vec![0.0, 0.0, 100.0], vec![MeterTone::Success; 2]).err(),
            Some(MeterError::InvalidScale)
        );
        assert_eq!(
            MeterSpec::equal_bands(vec![0.0, 100.0], vec![]).err(),
            Some(MeterError::InvalidTones)
        );
        assert_eq!(
            MeterSpec::ordinal(3, vec![MeterTone::Success]).err(),
            Some(MeterError::InvalidTones)
        );
    }

    #[test]
    fn thresholds_are_lower_inclusive_and_final_is_inclusive() {
        let spec = linear();
        for (value, index) in [
            (0.0, 0),
            (19.999, 0),
            (20.0, 1),
            (59.999, 1),
            (60.0, 2),
            (99.999, 2),
            (100.0, 2),
        ] {
            let layout =
                layout_meter(&spec, MeterValue::Numeric(value), 8, MeterCharset::Unicode).unwrap();
            assert_eq!(layout.classification(), Some(index), "value={value}");
        }
    }

    #[test]
    fn fill_is_monotonic_and_ascii_uses_whole_cells() {
        let spec = linear();
        let mut previous = 0;
        for step in 0..=100 {
            let layout = layout_meter(
                &spec,
                MeterValue::Numeric(f64::from(step)),
                20,
                MeterCharset::Ascii,
            )
            .unwrap();
            let filled = layout
                .cells
                .iter()
                .filter(|cell| cell.fill == MeterCellFill::Full)
                .count();
            assert!(filled >= previous);
            previous = filled;
            assert_eq!(layout.width(), 20);
            assert!(
                layout
                    .cells
                    .iter()
                    .all(|cell| display_width(&cell.glyph.to_string()) == 1)
            );
        }
        let half = layout_meter(&spec, MeterValue::Numeric(50.0), 10, MeterCharset::Ascii).unwrap();
        assert_eq!(half.text(), "#####-----");
    }

    #[test]
    fn unicode_partial_fill_is_one_eighth_and_widths_zero_one_two_work() {
        let spec = linear();
        let layout =
            layout_meter(&spec, MeterValue::Numeric(1.5625), 8, MeterCharset::Unicode).unwrap();
        assert_eq!(layout.cells[0].fill, MeterCellFill::Partial(1));
        assert_eq!(layout.cells[0].glyph, '▏');
        assert_eq!(layout.cells[1].fill, MeterCellFill::Empty);
        assert_eq!(
            layout_meter(&spec, MeterValue::Numeric(0.0), 0, MeterCharset::Unicode)
                .unwrap()
                .width(),
            0
        );
        assert_eq!(
            layout_meter(&spec, MeterValue::Numeric(100.0), 1, MeterCharset::Unicode)
                .unwrap()
                .text(),
            "█"
        );
        assert_eq!(
            layout_meter(&spec, MeterValue::Numeric(100.0), 2, MeterCharset::Unicode)
                .unwrap()
                .text(),
            "██"
        );
    }

    #[test]
    fn unknown_is_not_zero_and_never_invalid() {
        let spec = linear();
        let zero = layout_meter(&spec, MeterValue::Numeric(0.0), 6, MeterCharset::Unicode).unwrap();
        let unknown = layout_meter(&spec, MeterValue::Unknown, 6, MeterCharset::Unicode).unwrap();
        assert!(!zero.unknown);
        assert!(unknown.unknown);
        assert_eq!(zero.text(), "░░░░░░");
        assert_eq!(unknown.text(), "??????");
        assert_eq!(unknown.classification(), None);
        assert!(unknown.unknown);
    }

    #[test]
    fn equal_bands_and_ordinal_positions_are_defined() {
        let equal = equal_bands();
        let layout =
            layout_meter(&equal, MeterValue::Numeric(30.0), 6, MeterCharset::Unicode).unwrap();
        assert_eq!(layout.classification(), Some(1));
        assert_eq!(layout.scale, MeterScaleKind::EqualBands);
        assert_eq!(layout.text(), "███░░░");
        let ordinal = ordinal();
        assert_eq!(
            layout_meter(&ordinal, MeterValue::Category(0), 8, MeterCharset::Unicode)
                .unwrap()
                .text(),
            "██░░░░░░"
        );
        assert_eq!(
            layout_meter(&ordinal, MeterValue::Category(3), 8, MeterCharset::Unicode)
                .unwrap()
                .text(),
            "████████"
        );
        assert_eq!(
            layout_meter(&ordinal, MeterValue::Numeric(1.0), 8, MeterCharset::Unicode).err(),
            Some(MeterError::ValueScaleMismatch)
        );
    }

    #[test]
    fn width_one_uses_raw_classification_tone() {
        let spec = linear();
        let full =
            layout_meter(&spec, MeterValue::Numeric(100.0), 1, MeterCharset::Unicode).unwrap();
        assert_eq!(full.cells[0].tone, MeterTone::Failure);
        assert_eq!(full.classification(), Some(2));
        let ordinal = ordinal();
        let first =
            layout_meter(&ordinal, MeterValue::Category(0), 1, MeterCharset::Unicode).unwrap();
        assert_eq!(first.cells[0].tone, MeterTone::Success);
        assert_eq!(first.classification(), Some(0));
    }

    #[test]
    fn subnormal_linear_span_is_representable() {
        let subnormal = MeterSpec::linear(
            0.0,
            5e-324,
            vec![MeterBand {
                upper_bound: 5e-324,
                tone: MeterTone::Progress,
            }],
        )
        .unwrap();
        let layout = layout_meter(
            &subnormal,
            MeterValue::Numeric(0.0),
            8,
            MeterCharset::Unicode,
        )
        .unwrap();
        assert_eq!(layout.classification(), Some(0));
        assert_eq!(layout.text(), "░░░░░░░░");
    }

    #[test]
    fn value_validation_and_bounded_width_are_explicit() {
        let spec = linear();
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
        assert_eq!(
            layout_meter(&spec, MeterValue::Numeric(-1.0), 8, MeterCharset::Unicode).err(),
            Some(MeterError::ValueOutOfRange)
        );
        assert_eq!(
            layout_meter(
                &spec,
                MeterValue::Numeric(1.0),
                MAX_METER_WIDTH + 1,
                MeterCharset::Unicode
            )
            .err(),
            Some(MeterError::WidthTooLarge)
        );
    }

    #[test]
    fn extreme_finite_ranges_do_not_panic() {
        let tiny = MeterSpec::linear(
            0.0,
            1e-300,
            vec![MeterBand {
                upper_bound: 1e-300,
                tone: MeterTone::Progress,
            }],
        )
        .unwrap();
        let layout =
            layout_meter(&tiny, MeterValue::Numeric(5e-301), 8, MeterCharset::Unicode).unwrap();
        assert_eq!(layout.classification(), Some(0));
        let wide = MeterSpec::linear(
            -1e308,
            1e308,
            vec![MeterBand {
                upper_bound: 1e308,
                tone: MeterTone::Progress,
            }],
        )
        .unwrap();
        assert_eq!(
            layout_meter(&wide, MeterValue::Numeric(0.0), 8, MeterCharset::Unicode)
                .unwrap()
                .classification(),
            Some(0)
        );
    }
}
