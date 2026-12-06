# Changelog

## 0.1.1

Adds the `meter` module with `SegmentedMeter`, a foreground-only Core
`MeterLayout` widget, and the generic `meter_gallery` synthetic examples.
Reconciles the exact Core `=0.2.1` candidate and the `=0.1.1` Runtime
development dependency. The cross-adapter parity test adds a dev-only
dependency from cliclack to this adapter. Existing components are unchanged.

## 0.1.0

Input adaptation, focus/hit geometry, bounded Unicode viewport rendering, shared
components and paired owned-terminal lifecycle. Synthetic dual-consumer Gallery
and visible nested example remain separate from physical input acceptance.
Requires terminal-ui-contract =0.2.0; synthetic examples use runtime =0.1.0.
Ratatui =0.30.2, Crossterm =0.29.0, Rust 1.97.1. Successful cleanup output is
insufficient to establish DEC private-mode state.
