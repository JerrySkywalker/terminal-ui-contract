# Changelog

## 0.1.1

Adds the session-free static meter projection: Core meter re-exports,
`MeterProjection`/`MeterSpan`, the open `MeterPalette` trait,
`AnsiMeterPalette` (none/16/256/truecolor foreground-only SGR), and
`project_meter`/`render_meter_plain`/`render_meter_styled`. Existing prompt
session behavior is unchanged. Candidate Core dependency is `=0.2.1`.

## 0.1.0

Initial Git-only inline CLI adapter for cliclack 0.5.6 using Core 0.2.0.
