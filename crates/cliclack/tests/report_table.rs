use terminal_ui_cliclack::table::{ansi_table_foreground, render_table_styled};
use terminal_ui_contract::{
    table::{Table, TableCell, TableCharset, TableColumn, TableRole},
    theme::{ColorLevel, SemanticToken},
};

#[test]
fn inline_output_keeps_plain_geometry_and_colors_only_the_target_cell() {
    let columns = [TableColumn::new("来源"), TableColumn::new("状态")];
    let rows = [vec![
        TableCell::new("数据"),
        TableCell::new("未知").with_tone(SemanticToken::Unknown),
    ]];
    let table = Table::new(&columns, &rows).unwrap();
    for width in [10, 30] {
        let layout = table.layout(width, TableCharset::Unicode);
        assert_eq!(
            render_table_styled(&layout, |role| ansi_table_foreground(
                ColorLevel::None,
                role
            )),
            layout.plain()
        );
        let colored = render_table_styled(&layout, |role| match role {
            TableRole::Semantic(SemanticToken::Unknown) => "\x1b[90m",
            _ => "",
        });
        assert_eq!(
            colored.replace("\x1b[90m", "").replace("\x1b[0m", ""),
            layout.plain()
        );
        assert!(colored.contains("\x1b[90m未知\x1b[0m"));
        assert_eq!(colored.matches("\x1b[90m").count(), 1);
    }
}
