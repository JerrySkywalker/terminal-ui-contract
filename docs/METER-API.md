# SegmentedMeter additive API (candidate 0.2.1 / adapters 0.1.1)

Status: source candidate for PR-B. This document describes the new additive
`terminal_ui_contract::meter` module and the two adapter entry points. It does
not change the frozen 0.2.0 API record; the candidate versions are not published
to crates.io by this work.

## Core API

```rust
use terminal_ui_contract::meter::{
    layout_meter, MeterBand, MeterCell, MeterCellFill, MeterCharset, MeterError,
    MeterLayout, MeterScale, MeterScaleKind, MeterSpec, MeterTone, MeterValue,
};

pub enum MeterScale {
    Linear { min: f64, max: f64 },
    EqualBands { boundaries: Vec<f64> },
    Ordinal { categories: usize },
}
pub enum MeterScaleKind { Linear, EqualBands, Ordinal }
pub enum MeterValue { Numeric(f64), Category(usize), Unknown }
pub enum MeterTone {
    Neutral, Progress, Success, Caution, Warning, Elevated, Failure, Unknown,
}
pub enum MeterCharset { Unicode, Ascii }
pub struct MeterBand { pub upper_bound: f64, pub tone: MeterTone }
pub struct MeterSpec { /* private validated representation */ }
pub struct MeterLayout {
    pub cells: Vec<MeterCell>,
    pub scale: MeterScaleKind,
    pub classification: Option<usize>,
    pub unknown: bool,
}
pub struct MeterCell {
    pub fill: MeterCellFill,
    pub tone: MeterTone,
    pub glyph: char,
}
pub enum MeterCellFill { Empty, Partial(u8), Full, Unknown }
pub enum MeterError {
    InvalidScale, InvalidBands, InvalidTones, NonFiniteValue,
    ValueScaleMismatch, ValueOutOfRange, WidthTooLarge,
}

pub fn layout_meter(
    spec: &MeterSpec,
    value: MeterValue,
    width: usize,
    charset: MeterCharset,
) -> Result<MeterLayout, MeterError>;
```

`MeterSpec` can only be built through validated constructors; its fields are
private so invalid bounds/thresholds cannot be admitted:

```rust
impl MeterSpec {
    pub fn linear(min: f64, max: f64, bands: Vec<MeterBand>) -> Result<Self, MeterError>;
    pub fn equal_bands(boundaries: Vec<f64>, tones: Vec<MeterTone>) -> Result<Self, MeterError>;
    pub fn ordinal(categories: usize, tones: Vec<MeterTone>) -> Result<Self, MeterError>;

    pub fn scale(&self) -> MeterScale;
    pub fn scale_kind(&self) -> MeterScaleKind;
    pub fn band_count(&self) -> usize;
    pub fn bands(&self) -> Vec<MeterBand>;
    pub fn tones(&self) -> Vec<MeterTone>;
    pub fn validate_value(&self, value: MeterValue) -> Result<(), MeterError>;
}
```

### Validation rules

- All scale bounds/bands/boundaries are finite; `min < max`; adjacent spans are
  finite and positive.
- Linear bands are strictly increasing; the first upper bound is greater than
  `min`; the final upper bound equals `max`.
- Equal-band boundaries are strictly increasing and include both the scale
  minimum and maximum; exactly `boundaries.len() - 1` tones are required.
- Ordinal categories are `1..=MAX_METER_BANDS`; exactly one tone per ordered
  category is required.
- `MAX_METER_WIDTH = 65_536`; larger widths return `WidthTooLarge`.
- `MAX_METER_BANDS = 256` bounds specification allocation.
- Numeric `NaN`/infinite values return `NonFiniteValue`; values outside the
  scale return `ValueOutOfRange`; numeric/category mismatches return
  `ValueScaleMismatch`. A non-numeric value on an ordinal scale is a scale
  mismatch before finiteness is considered.
- `MeterValue::Unknown` is valid for every scale. It is neither an error nor
  numeric zero.

### Scale semantics

- **Linear:** `p = (value - min) / (max - min)` with half-scale normalization for
  extreme finite ranges. Bands are lower-inclusive `[a, b)`, with the final band
  inclusive at `max`.
- **EqualBands:** for `N = boundaries.len() - 1`, a value in band `i` with local
  fraction `f` maps to `p = (i + f) / N`. Each band occupies an equal visual
  width while retaining local relative position. Classification is based on the
  raw value, not the rounded fill.
- **Ordinal:** `p = (index + 1) / N`; a category is a position, never a claimed
  measured percentage.

### Layout and glyphs

- Cumulative fill from the left; no line-and-dot pointer or marker.
- Unicode: one-eighth partial cells (`▏▎▍▌▋▊▉█`); empty `░`; unknown `?`.
- ASCII: whole cells (`#` full, `-` empty); unknown `?`.
- Total fill is rounded to the nearest eighth (Unicode) or whole cell (ASCII).
- Cell tone is sampled at the cell midpoint for widths above one; width one
  instead uses the raw-value classification tone so a single visible cell cannot
  misrepresent the band. Exact band classification is derived from the raw value
  first and returned as `classification`.
- Linear half-scale normalization requires either the full span or half span to
  be finite and positive; this admits subnormal spans when representable and
  refuses a scale whose normalization would be undefined.
- Unicode block glyphs are East Asian Width=Ambiguous (`█`, `▏`…); Core uses
  `unicode-width`'s one-cell policy. Terminals configured to render ambiguous
  characters as double-width may differ physically; ASCII mode is the fallback.
- `MeterLayout` is an output type. Hand-constructing its public fields bypasses
  Core validation; adapters treat a hand-built layout as a trusted boundary and
  do not re-validate glyph text.
- Width `0`, `1` and `2` are supported; each glyph is exactly one display cell.
- Empty cells use `MeterTone::Neutral`; unknown cells use `MeterTone::Unknown`.
- No labels, units or percentages are generated by Core; consumers own those.
- Pure computation: no I/O, terminal, global state, threads or product data.

## Static inline CLI adapter (`terminal-ui-cliclack`)

```rust
pub trait MeterPalette {
    fn sgr(&self, tone: MeterTone) -> &'static str; // foreground prefix or ""
}
pub struct AnsiMeterPalette { /* ColorLevel */ }
impl AnsiMeterPalette {
    pub const fn new(color_level: ColorLevel) -> Self;
    pub const fn color_level(self) -> ColorLevel;
}
pub struct MeterSpan { pub text: String, pub tone: MeterTone }
pub struct MeterProjection { /* private spans */ }
impl MeterProjection {
    pub fn spans(&self) -> &[MeterSpan];
    pub fn plain(&self) -> String;
    pub fn width(&self) -> usize;
    pub fn styled(&self, palette: &dyn MeterPalette) -> String;
}
pub fn project_meter(layout: &MeterLayout) -> MeterProjection;
pub fn render_meter_plain(layout: &MeterLayout) -> String;
pub fn render_meter_styled(layout: &MeterLayout, palette: &dyn MeterPalette) -> String;
```

- Re-exports the Core meter types from the crate root.
- No `PromptSession`, raw mode, console global mutation, print, flush, cursor,
  spinner or terminal ownership. The consumer writes the returned string and
  owns the final trusted ANSI boundary.
- `AnsiMeterPalette` supports no color (`ColorLevel::None`), ANSI 16, ANSI 256
  and truecolor; it emits foreground SGR only and one reset per colored run.
- `MeterProjection::spans()` is the no-ANSI semantic fragment path intended for
  a future `jerry-cli-ui` typed-line bridge.

Example:

```rust
let layout = terminal_ui_contract::meter::layout_meter(
    &spec,
    MeterValue::Numeric(55.0),
    32,
    MeterCharset::Unicode,
)?;
println!("{}", terminal_ui_cliclack::render_meter_plain(&layout));
println!(
    "{}",
    terminal_ui_cliclack::render_meter_styled(
        &layout,
        &terminal_ui_cliclack::AnsiMeterPalette::new(ColorLevel::Ansi16)
    )
);
```

Run `cargo run --locked -p terminal-ui-cliclack --example inline_meter`.

## Ratatui adapter (`terminal-ui-ratatui`)

```rust
pub struct SegmentedMeter<'a> { /* spec, value, theme, charset */ }
impl<'a> SegmentedMeter<'a> {
    pub fn new(
        spec: &'a MeterSpec,
        value: MeterValue,
        theme: NeutralTheme,
    ) -> Result<Self, MeterError>;
    pub fn with_charset(self, charset: MeterCharset) -> Self;
    pub fn charset(&self) -> MeterCharset;
    pub fn layout(&self, width: u16) -> Result<MeterLayout, MeterError>;
    pub fn layout_text(&self, width: u16) -> Result<String, MeterError>;
}
impl Widget for SegmentedMeter<'_> { /* exact Core cells only */ }
```

- The widget asks Core for a fresh `MeterLayout` using the current `Rect.width`
  on every render; resizing needs no separate path.
- Before writing, it intersects its one-row declared `Rect` with `Buffer::area`.
  A Rect partially or completely outside the Buffer is clipped without panic,
  and writes never occur outside the declared Rect or the available Buffer.
  Clipping skips already-computed leading/trailing cells; it does not recompute
  the meter ratio from the visible width.
- It returns without writing for zero width/height.
- Foreground-only style mapping lives in `terminal_ui_ratatui::theme::meter`;
  `ColorLevel::None` returns no style, ANSI 16/256/truecolor use foreground
  only, and the background stays terminal-default.
- `SegmentedMeter` is defined in `terminal_ui_ratatui::meter` and is not
  re-exported at the crate root.

Example:

```sh
cargo run --locked -p terminal-ui-ratatui --example ratatui_meter -- --size 100x30 --no-color
cargo run --locked -p terminal-ui-ratatui --example gallery -- --meters --size 100x30 --no-color
```

The synthetic `meter_gallery` covers task completion, storage, token budget,
temperature, network latency, a generic risk-like score, ordinal, unknown and
equal-band cases. All data is synthetic; no product thresholds or private data
are part of the public example. The gallery clips its declared area to the
Buffer before Layout/Block/Paragraph rendering, so an off-buffer area cannot
cause a child widget to index outside the Buffer.

## Compatibility and versioning

- Existing `SemanticToken`, `NeutralTheme`, `PromptSession`, Runtime lifecycle,
  Ratatui components and frozen 0.2.0 Core behavior are unchanged.
- The new module is additive. Candidate workspace versions:
  `terminal-ui-contract 0.2.1`, `terminal-ui-runtime 0.1.1`,
  `terminal-ui-cliclack 0.1.1`, `terminal-ui-ratatui 0.1.1`.
- The 0.2.0/0.1.0 published identities remain the historical release records.
  No crates.io publish, tag or release is part of this candidate.
- A consumer can adopt this candidate through one exact Git revision of
  `terminal-ui-contract`; Core and cliclack must use the same Git URL/revision
  so Cargo has a single Core identity.
