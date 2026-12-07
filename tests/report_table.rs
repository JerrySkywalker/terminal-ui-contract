use terminal_ui_contract::{
    table::{Table, TableCell, TableCharset, TableColumn, TableError, TableMode, TableRole},
    text::display_width,
    theme::SemanticToken,
};

#[test]
fn wide_grid_aligns_cjk_numeric_and_multiline_cells() {
    let columns = [
        TableColumn::new("来源"),
        TableColumn::new("值").right_aligned(),
        TableColumn::new("状态"),
    ];
    let rows = [
        vec![
            TableCell::new("e\u{301}"),
            TableCell::new("0"),
            TableCell::new("可用").with_tone(SemanticToken::Information),
        ],
        vec![
            TableCell::new("跨行\n证据"),
            TableCell::new("88"),
            TableCell::new("未知").with_tone(SemanticToken::Unknown),
        ],
    ];
    let layout = Table::new(&columns, &rows)
        .unwrap()
        .layout(17, TableCharset::Unicode);
    assert_eq!(layout.mode(), TableMode::Grid);
    assert_eq!(
        layout.plain(),
        concat!(
            "来源 │ 值 │ 状态\n",
            "─────┼────┼─────\n",
            "e\u{301}    │  0 │ 可用\n",
            "跨行 │ 88 │ 未知\n",
            "证据 │    │ "
        )
    );
    assert!(layout.lines()[3].iter().any(
        |span| span.text == "未知" && span.role == TableRole::Semantic(SemanticToken::Unknown)
    ));
}

#[test]
fn narrow_groups_repeat_labels_without_dropping_data_columns() {
    let columns = [
        TableColumn::new("字段"),
        TableColumn::new("数据 A"),
        TableColumn::new("数据 B"),
    ];
    let rows = [
        vec![
            TableCell::new("状态"),
            TableCell::new("已观测"),
            TableCell::new("未观测"),
        ],
        vec![
            TableCell::new("类型"),
            TableCell::new("公网"),
            TableCell::new("内网"),
        ],
    ];
    let table = Table::new(&columns, &rows)
        .unwrap()
        .with_repeated_row_labels();
    let layout = table.layout(13, TableCharset::Ascii);
    assert_eq!(layout.mode(), TableMode::Grouped);
    let plain = layout.plain();
    assert_eq!(plain.matches("字段").count(), 2);
    assert_eq!(plain.matches("状态").count(), 2);
    for text in ["数据 A", "数据 B", "已观测", "未观测", "公网", "内网"] {
        assert_eq!(plain.matches(text).count(), 1, "{text}");
    }
    assert!(!plain.contains('│'));
    assert!(plain.lines().all(|line| display_width(line) <= 13));
    assert_eq!(
        table.layout(12, TableCharset::Ascii).mode(),
        TableMode::Compact
    );
}

#[test]
fn compact_wraps_cells_without_stripping_statuses_or_leaving_control_codes() {
    let columns = [TableColumn::new("种类"), TableColumn::new("观测结果")];
    let rows = [vec![
        TableCell::new("\x1b[31m代理\tA"),
        TableCell::new("未观测e\u{301}\n需许可").with_tone(SemanticToken::Unknown),
    ]];
    let table = Table::new(&columns, &rows).unwrap();
    assert!(table.layout(0, TableCharset::Unicode).lines().is_empty());
    for width in 1..24 {
        let before = table.layout(width, TableCharset::Unicode);
        let plain = before.plain();
        assert_eq!(before, table.layout(width, TableCharset::Unicode));
        assert!(!plain.chars().any(|ch| ch.is_control() && ch != '\n'));
        assert!(plain.lines().all(|line| display_width(line) <= width));
        assert!(plain.contains("e\u{301}"));
    }
    let layout = table.layout(7, TableCharset::Unicode);
    assert_eq!(layout.mode(), TableMode::Compact);
    assert!(
        table
            .layout(15, TableCharset::Unicode)
            .plain()
            .contains("需许可")
    );
    assert_eq!(
        layout,
        table
            .with_repeated_row_labels()
            .layout(7, TableCharset::Unicode)
    );
}

#[test]
fn rejects_invalid_shape_and_retains_headers_without_records() {
    assert!(matches!(
        Table::new(&[], &[]),
        Err(TableError::MissingColumns)
    ));
    assert!(matches!(
        Table::new(&[TableColumn::new("\t")], &[]),
        Err(TableError::EmptyHeader { column: 0 })
    ));
    let columns = [TableColumn::new("Name"), TableColumn::new("Status")];
    let rows = [vec![TableCell::new("one")]];
    assert!(matches!(
        Table::new(&columns, &rows),
        Err(TableError::WrongCellCount {
            row: 0,
            expected: 2,
            actual: 1
        })
    ));
    let empty_table = Table::new(&columns, &[]).unwrap();
    assert_eq!(
        empty_table.layout(6, TableCharset::Ascii).plain(),
        "Name\nStatus"
    );
}
