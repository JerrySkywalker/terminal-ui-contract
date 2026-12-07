//! Width-aware, backend-neutral report tables.
//!
//! Products own their labels, row order and semantic status text. Core owns
//! display-cell geometry, keeping plain, ANSI and widget projections aligned.

use std::{borrow::Cow, error::Error, fmt};

use crate::{
    text::{display_width, wrap_display_rows},
    theme::SemanticToken,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TableAlignment {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableColumn<'a> {
    pub header: &'a str,
    pub alignment: TableAlignment,
}

impl<'a> TableColumn<'a> {
    #[must_use]
    pub const fn new(header: &'a str) -> Self {
        Self {
            header,
            alignment: TableAlignment::Left,
        }
    }

    #[must_use]
    pub const fn right_aligned(mut self) -> Self {
        self.alignment = TableAlignment::Right;
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableCell<'a> {
    pub text: &'a str,
    pub tone: Option<SemanticToken>,
}

impl<'a> TableCell<'a> {
    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self { text, tone: None }
    }

    /// Color reinforces explicit text supplied by the product.
    #[must_use]
    pub const fn with_tone(mut self, tone: SemanticToken) -> Self {
        self.tone = Some(tone);
        self
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TableCharset {
    #[default]
    Unicode,
    /// ASCII separators. Product text is still Unicode.
    Ascii,
}

impl TableCharset {
    const fn separators(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Unicode => (" │ ", "─", "─┼─"),
            Self::Ascii => (" | ", "-", "-+-"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableMode {
    Grid,
    Grouped,
    Compact,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableRole {
    Header,
    Rule,
    Body,
    Semantic(SemanticToken),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableSpan {
    pub text: String,
    pub role: TableRole,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableLayout {
    mode: TableMode,
    lines: Vec<Vec<TableSpan>>,
}

impl TableLayout {
    #[must_use]
    pub const fn mode(&self) -> TableMode {
        self.mode
    }

    #[must_use]
    pub fn lines(&self) -> &[Vec<TableSpan>] {
        &self.lines
    }

    #[must_use]
    pub fn into_lines(self) -> Vec<Vec<TableSpan>> {
        self.lines
    }
    #[must_use]
    pub fn plain(&self) -> String {
        self.lines
            .iter()
            .map(|line| {
                line.iter()
                    .map(|span| span.text.as_str())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableError {
    MissingColumns,
    EmptyHeader {
        column: usize,
    },
    WrongCellCount {
        row: usize,
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for TableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingColumns => formatter.write_str("table requires at least one column"),
            Self::EmptyHeader { column } => write!(formatter, "column {column} requires a header"),
            Self::WrongCellCount {
                row,
                expected,
                actual,
            } => {
                write!(
                    formatter,
                    "row {row} has {actual} cells; expected {expected}"
                )
            }
        }
    }
}

impl Error for TableError {}

/// A validated rectangular table. Row and column error indices are zero-based.
#[derive(Clone, Copy, Debug)]
pub struct Table<'a> {
    columns: &'a [TableColumn<'a>],
    rows: &'a [Vec<TableCell<'a>>],
    repeat_first_column: bool,
}

impl<'a> Table<'a> {
    pub fn new(
        columns: &'a [TableColumn<'a>],
        rows: &'a [Vec<TableCell<'a>>],
    ) -> Result<Self, TableError> {
        if columns.is_empty() {
            return Err(TableError::MissingColumns);
        }
        for (column, spec) in columns.iter().enumerate() {
            if visible_text(spec.header).trim().is_empty() {
                return Err(TableError::EmptyHeader { column });
            }
        }
        for (row, cells) in rows.iter().enumerate() {
            if cells.len() != columns.len() {
                return Err(TableError::WrongCellCount {
                    row,
                    expected: columns.len(),
                    actual: cells.len(),
                });
            }
        }
        Ok(Self {
            columns,
            rows,
            repeat_first_column: false,
        })
    }

    /// Use the first column as row labels in width-constrained column groups.
    #[must_use]
    pub const fn with_repeated_row_labels(mut self) -> Self {
        self.repeat_first_column = true;
        self
    }

    /// Show a grid when all natural column widths fit. Otherwise repeat the
    /// headers as labels for every record, with a gap between records. Values
    /// wrap with the same display-cell rules as other TUC text. At width one,
    /// clusters wider than the viewport use the existing replacement marker.
    #[must_use]
    pub fn layout(self, width: usize, charset: TableCharset) -> TableLayout {
        if width == 0 {
            return TableLayout {
                mode: TableMode::Compact,
                lines: Vec::new(),
            };
        }

        let headers: Vec<_> = self
            .columns
            .iter()
            .map(|column| visible_text(column.header))
            .collect();
        let rows: Vec<Vec<_>> = self
            .rows
            .iter()
            .map(|row| row.iter().map(|cell| visible_text(cell.text)).collect())
            .collect();
        let mut widths: Vec<_> = headers.iter().map(|header| natural_width(header)).collect();
        for row in &rows {
            for (column_width, cell) in widths.iter_mut().zip(row) {
                *column_width = (*column_width).max(natural_width(cell));
            }
        }
        let separator = charset.separators().0;
        let grid_width =
            widths.iter().sum::<usize>() + (widths.len() - 1) * display_width(separator);
        if grid_width <= width || widths.len() == 1 {
            widths[0] = widths[0].min(width);
            let indices: Vec<_> = (0..widths.len()).collect();
            return TableLayout {
                mode: TableMode::Grid,
                lines: self.grid(&headers, &rows, &widths, &indices, charset),
            };
        }
        let separator_width = display_width(separator);
        if self.repeat_first_column
            && widths[1..]
                .iter()
                .all(|column| widths[0] + separator_width + column <= width)
        {
            let mut lines = Vec::new();
            let mut start = 1;
            while start < widths.len() {
                let mut remaining = width - widths[0];
                let end = start
                    + widths[start..]
                        .iter()
                        .take_while(|column| {
                            let needed = separator_width + **column;
                            if needed > remaining {
                                return false;
                            }
                            remaining -= needed;
                            true
                        })
                        .count();
                let indices: Vec<_> = std::iter::once(0).chain(start..end).collect();
                if !lines.is_empty() {
                    lines.push(Vec::new());
                }
                lines.extend(self.grid(&headers, &rows, &widths, &indices, charset));
                start = end;
            }
            return TableLayout {
                mode: TableMode::Grouped,
                lines,
            };
        }
        self.compact(&headers, &rows, width, separator)
    }

    fn grid(
        self,
        headers: &[Cow<'_, str>],
        rows: &[Vec<Cow<'_, str>>],
        widths: &[usize],
        indices: &[usize],
        charset: TableCharset,
    ) -> Vec<Vec<TableSpan>> {
        let (separator, rule, join) = charset.separators();
        let mut lines = Vec::new();
        let header: Vec<_> = indices
            .iter()
            .map(|&i| {
                WrappedCell::new(
                    &headers[i],
                    widths[i],
                    self.columns[i].alignment,
                    TableRole::Header,
                )
            })
            .collect();
        push_grid_row(&mut lines, &header, separator);
        let divider = indices
            .iter()
            .map(|&i| rule.repeat(widths[i]))
            .collect::<Vec<_>>()
            .join(join);
        lines.push(vec![span(divider, TableRole::Rule)]);
        for (row, cells) in rows.iter().zip(self.rows) {
            let wrapped: Vec<_> = indices
                .iter()
                .map(|&i| {
                    WrappedCell::new(
                        &row[i],
                        widths[i],
                        self.columns[i].alignment,
                        cell_role(cells[i]),
                    )
                })
                .collect();
            push_grid_row(&mut lines, &wrapped, separator);
        }
        lines
    }

    fn compact(
        self,
        headers: &[Cow<'_, str>],
        rows: &[Vec<Cow<'_, str>>],
        width: usize,
        separator: &str,
    ) -> TableLayout {
        let mut lines = Vec::new();
        let separator_width = display_width(separator);
        let label_limit = width.saturating_sub(separator_width) / 2;
        let label_width = headers
            .iter()
            .map(|header| natural_width(header))
            .max()
            .unwrap_or(0)
            .min(label_limit);
        if rows.is_empty() {
            for header in headers {
                push_full_width(&mut lines, header, width, TableRole::Header);
            }
        }
        for (row, cells) in rows.iter().zip(self.rows) {
            if !lines.is_empty() {
                lines.push(Vec::new());
            }
            for ((header, text), (cell, column)) in
                headers.iter().zip(row).zip(cells.iter().zip(self.columns))
            {
                if label_limit >= 2 {
                    let value_width = width - separator_width - label_width;
                    let pair = [
                        WrappedCell::new(
                            header,
                            label_width,
                            TableAlignment::Left,
                            TableRole::Header,
                        ),
                        WrappedCell::new(text, value_width, column.alignment, cell_role(*cell)),
                    ];
                    push_grid_row(&mut lines, &pair, separator);
                } else {
                    push_full_width(&mut lines, header, width, TableRole::Header);
                    push_full_width(&mut lines, text, width, cell_role(*cell));
                }
            }
        }
        TableLayout {
            mode: TableMode::Compact,
            lines,
        }
    }
}

fn visible_text(input: &str) -> Cow<'_, str> {
    if !input.chars().any(|ch| ch.is_control() && ch != '\n') {
        return Cow::Borrowed(input);
    }
    let mut output = String::new();
    for ch in input.chars() {
        match ch {
            '\t' => output.push_str("    "),
            '\r' => {}
            '\n' => output.push(ch),
            ch if ch.is_control() => output.push(' '),
            ch => output.push(ch),
        }
    }
    Cow::Owned(output)
}

fn natural_width(text: &str) -> usize {
    text.split('\n')
        .map(display_width)
        .max()
        .unwrap_or(0)
        .max(1)
}

fn cell_role(cell: TableCell<'_>) -> TableRole {
    cell.tone.map_or(TableRole::Body, TableRole::Semantic)
}

fn span(text: impl Into<String>, role: TableRole) -> TableSpan {
    TableSpan {
        text: text.into(),
        role,
    }
}

struct WrappedCell {
    rows: Vec<String>,
    width: usize,
    alignment: TableAlignment,
    role: TableRole,
}

impl WrappedCell {
    fn new(text: &str, width: usize, alignment: TableAlignment, role: TableRole) -> Self {
        Self {
            rows: wrap_display_rows(text, width),
            width,
            alignment,
            role,
        }
    }

    fn line(&self, index: usize, last_column: bool) -> TableSpan {
        let text = self.rows.get(index).map_or("", String::as_str);
        let padding = self.width.saturating_sub(display_width(text));
        match self.alignment {
            TableAlignment::Left if last_column => span(text, self.role),
            TableAlignment::Left => span(format!("{text}{:padding$}", ""), self.role),
            TableAlignment::Right => span(format!("{:padding$}{text}", ""), self.role),
        }
    }
}

fn push_grid_row(lines: &mut Vec<Vec<TableSpan>>, cells: &[WrappedCell], separator: &str) {
    let height = cells.iter().map(|cell| cell.rows.len()).max().unwrap_or(0);
    for index in 0..height {
        let mut line = Vec::new();
        for (column, cell) in cells.iter().enumerate() {
            if column > 0 {
                line.push(span(separator, TableRole::Rule));
            }
            line.push(cell.line(index, column + 1 == cells.len()));
        }
        lines.push(line);
    }
}

fn push_full_width(lines: &mut Vec<Vec<TableSpan>>, text: &str, width: usize, role: TableRole) {
    lines.extend(
        wrap_display_rows(text, width)
            .into_iter()
            .map(|text| vec![span(text, role)]),
    );
}
