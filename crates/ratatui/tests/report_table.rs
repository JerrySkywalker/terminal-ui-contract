use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};
use terminal_ui_contract::{
    table::{Table, TableCell, TableCharset, TableColumn},
    theme::{ColorLevel, NeutralTheme, SemanticToken},
};
use terminal_ui_ratatui::table::ReportTable;

#[test]
fn widget_uses_core_geometry_and_preserves_per_cell_colors() {
    let columns = [
        TableColumn::new("来源"),
        TableColumn::new("Status"),
        TableColumn::new("Value").right_aligned(),
    ];
    let rows = [vec![
        TableCell::new("e\u{301}"),
        TableCell::new("未知").with_tone(SemanticToken::Unknown),
        TableCell::new("88"),
    ]];
    let table = Table::new(&columns, &rows)
        .unwrap()
        .with_repeated_row_labels();
    for width in [32, 14, 9] {
        let area = Rect::new(0, 0, width, 12);
        let mut buffer = Buffer::empty(area);
        ReportTable::new(
            table,
            NeutralTheme {
                color_level: ColorLevel::Ansi256,
            },
        )
        .with_charset(TableCharset::Ascii)
        .render(area, &mut buffer);
        let expected = table
            .layout(usize::from(width), TableCharset::Ascii)
            .plain();
        let actual = (0..area.height)
            .map(|y| {
                (0..width)
                    .filter_map(|x| {
                        let cell = &buffer[(x, y)];
                        (x == 0
                            || terminal_ui_contract::text::display_width(
                                buffer[(x - 1, y)].symbol(),
                            ) < 2)
                            .then(|| cell.symbol())
                    })
                    .collect::<String>()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            actual
                .iter()
                .take(expected.lines().count())
                .map(|s| s.trim_end())
                .collect::<Vec<_>>(),
            expected.lines().map(str::trim_end).collect::<Vec<_>>()
        );
        assert!(
            buffer
                .content()
                .iter()
                .any(|cell| cell.symbol() == "未" && cell.fg == Color::Indexed(245))
        );
        assert!(
            buffer
                .content()
                .iter()
                .any(|cell| cell.symbol() == "8" && cell.fg == Color::Reset)
        );
    }
}

#[test]
fn drawing_a_partially_visible_rectangle_keeps_its_original_layout() {
    let columns = [TableColumn::new("Key"), TableColumn::new("Value")];
    let rows = [vec![TableCell::new("abc"), TableCell::new("longer")]];
    let table = Table::new(&columns, &rows).unwrap();
    let widget_area = Rect::new(4, 3, 22, 6);
    let mut buffer = Buffer::empty(Rect::new(9, 5, 10, 1));
    let theme = NeutralTheme {
        color_level: ColorLevel::None,
    };
    ReportTable::new(table, theme).render(widget_area, &mut buffer);
    assert_eq!(
        buffer
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>(),
        " longer   "
    );
    ReportTable::new(table, theme).render(Rect::new(0, 0, 2, 2), &mut buffer);
}

#[test]
fn left_crop_keeps_alignment_when_crossing_a_double_width_grapheme() {
    let columns = [TableColumn::new("Name")];
    let rows = [vec![TableCell::new("診BC")]];
    let table = Table::new(&columns, &rows).unwrap();
    let theme = NeutralTheme {
        color_level: ColorLevel::None,
    };
    let mut buffer = Buffer::empty(Rect::new(5, 5, 3, 1));
    ReportTable::new(table, theme).render(Rect::new(4, 3, 7, 6), &mut buffer);
    assert_eq!(
        buffer
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>(),
        " BC"
    );
}
