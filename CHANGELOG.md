# Changelog

## 0.2.1

Adds the additive `terminal_ui_contract::meter` module: validated linear,
equal-band and ordinal scales, `MeterTone`/`MeterBand`/`MeterValue`, deterministic
Unicode/ASCII `MeterLayout` geometry and explicit errors. Existing frozen Core
APIs, `SemanticToken`, `NeutralTheme` and adapter behavior are unchanged.
Candidate companion versions: `terminal-ui-cliclack` 0.1.1,
`terminal-ui-ratatui` 0.1.1 and `terminal-ui-runtime` 0.1.1 (Runtime changes
only its exact Core dependency). These candidate versions are not published by
this branch.

## Unreleased

Adds `terminal-ui-cliclack` 0.1.0 as a Git-only workspace package for inline
select, multi-select, input, confirmation and progress. Core, Runtime and
Ratatui retain their registry versions.

## 0.2.0

Core preserves the 0.1 public APIs and adds neutral input, Standard/Vim
modal keymaps with typed intents and TOML overlays, pane focus, bounded
viewports, responsive policy, semantic documents and themes.

The same source release also provided `terminal-ui-runtime` 0.1.0 and
`terminal-ui-ratatui` 0.1.0 on crates.io.
