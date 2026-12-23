//! Unicode display-cell-safe Human text helpers.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const ELLIPSIS: &str = "...";

/// Returns terminal display-cell width, not UTF-8 byte length.
#[must_use]
pub fn display_width(value: &str) -> usize {
    UnicodeWidthStr::width(value)
}

/// Truncates without splitting a grapheme cluster.
#[must_use]
pub fn truncate_to_width(value: &str, maximum_width: usize) -> String {
    take_display_width(value, maximum_width)
}

/// Fits text into a display-cell width, adding an ASCII ellipsis when needed.
#[must_use]
pub fn fit_display_width(value: &str, width: usize) -> String {
    if display_width(value) <= width {
        value.to_owned()
    } else if width < display_width(ELLIPSIS) {
        take_display_width(value, width)
    } else {
        format!(
            "{}{}",
            take_display_width(value, width - ELLIPSIS.len()),
            ELLIPSIS
        )
    }
}

/// Right-pads text without exceeding its requested display-cell width.
#[must_use]
pub fn pad_display_width(value: &str, width: usize) -> String {
    let value = fit_display_width(value, width);
    format!(
        "{value}{:width$}",
        "",
        width = width.saturating_sub(display_width(&value))
    )
}

fn take_display_width(value: &str, width: usize) -> String {
    let mut result = String::new();
    let mut used = 0;
    for grapheme in value.graphemes(true) {
        let grapheme_width = display_width(grapheme);
        if used + grapheme_width > width {
            break;
        }
        result.push_str(grapheme);
        used += grapheme_width;
    }
    result
}

/// Deterministic grapheme/cell reflow. The adapter renders these rows without
/// a second wrapping algorithm, so metrics and pixels have one source.
/// Tabs expand to four cells; a cluster wider than the whole pane is represented
/// by `?` rather than split or rendered as a blank. Width zero yields no rows.
#[must_use]
pub fn wrap_display_rows(value: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![];
    }
    let mut rows = vec![];
    for logical in value.split('\n') {
        let expanded = logical.replace('\t', "    ").replace('\r', "");
        let mut row = String::new();
        let mut used = 0;
        for grapheme in expanded.graphemes(true) {
            let cells = display_width(grapheme);
            if cells > width {
                if used == width {
                    rows.push(std::mem::take(&mut row));
                    used = 0;
                }
                row.push('?');
                used += 1;
            } else {
                if used + cells > width {
                    rows.push(std::mem::take(&mut row));
                    used = 0;
                }
                row.push_str(grapheme);
                used += cells;
            }
        }
        rows.push(row);
    }
    rows
}

/// Returns a visible slice of a single line in display cells. A grapheme
/// crossed by either edge becomes spaces over its visible cells, so the
/// following graphemes retain their original columns.
#[must_use]
pub fn clip_display_cells(value: &str, start: usize, width: usize) -> String {
    let end = start.saturating_add(width);
    let mut result = String::new();
    let mut x: usize = 0;
    for grapheme in value.graphemes(true) {
        if x >= end {
            break;
        }
        let next = x.saturating_add(display_width(grapheme));
        if x >= start && next <= end {
            result.push_str(grapheme);
        } else if next > start {
            result.push_str(&" ".repeat(next.min(end) - x.max(start)));
        }
        x = next;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{display_width, fit_display_width, pad_display_width, truncate_to_width};

    #[test]
    fn cjk_and_combining_graphemes_are_cell_safe() {
        assert_eq!(display_width("e\u{301}"), 1);
        assert_eq!(display_width("诊"), 2);
        assert_eq!(truncate_to_width("e\u{301}诊断", 3), "e\u{301}诊");
        assert_eq!(fit_display_width("可靠性中心", 7), "可靠...");
        assert_eq!(fit_display_width("e\u{301}x", 1), "e\u{301}");
        assert_eq!(display_width(&pad_display_width("诊", 4)), 4);
    }
}
