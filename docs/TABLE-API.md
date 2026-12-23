# Responsive report table

The Core [table module](../src/table.rs) takes labeled columns and rectangular
rows. Each column has left or right alignment. Each cell carries its display
text and an optional semantic tone. Keep observed, unknown, blocked and other
states readable in the cell text for monochrome output. Consumers own data
selection, localization, row order and any domain-specific transposition.

- A full grid uses natural display-cell column widths.
- Tables with an explicit first-column row label can split a wide grid into
  consecutive column groups with those labels repeated.
- If a group cannot fit, or row labels were not declared, the compact layout
  wraps each labeled field and keeps records in order.
- Width zero produces no lines. At width one, a grapheme wider than the pane
  uses the same replacement as the other Core text layouts.
- The ASCII option changes separators. It preserves the product's language.

The inline [adapter](../crates/cliclack/src/table.rs) projects the same cells to
plain text or styled foreground SGR without opening a terminal session. The
[Ratatui widget](../crates/ratatui/src/table.rs) uses the supplied rectangle's
width and clips rows to its height. The app owns scrolling.

```sh
cargo run --locked -p terminal-ui-cliclack --example report_table -- 120
cargo run --locked -p terminal-ui-cliclack --example report_table -- 70
cargo run --locked -p terminal-ui-cliclack --example report_table -- 36 --ascii --no-color
```
