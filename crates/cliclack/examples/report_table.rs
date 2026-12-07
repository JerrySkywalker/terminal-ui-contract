use std::io::{self, IsTerminal};

use terminal_ui_cliclack::table::{ansi_table_foreground, render_table_styled};
use terminal_ui_contract::{
    table::{Table, TableCell, TableCharset, TableColumn},
    theme::{ColorLevel, SemanticToken},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut width = 120;
    let mut charset = TableCharset::Unicode;
    let mut color = if io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        ColorLevel::TrueColor
    } else {
        ColorLevel::None
    };
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--ascii" => charset = TableCharset::Ascii,
            "--color" => color = ColorLevel::TrueColor,
            "--no-color" => color = ColorLevel::None,
            value => width = value.parse()?,
        }
    }

    let columns = [
        TableColumn::new("观测字段"),
        TableColumn::new("Streaming Gateway"),
        TableColumn::new("Video Service East"),
        TableColumn::new("Account Service EU"),
        TableColumn::new("Public Media API"),
        TableColumn::new("Regional Platform"),
    ];
    let cell = TableCell::new;
    let rows = [
        vec![
            cell("访问状态"),
            cell("可用").with_tone(SemanticToken::Information),
            cell("仅部分内容").with_tone(SemanticToken::Attention),
            cell("需授权").with_tone(SemanticToken::Attention),
            cell("访问失败").with_tone(SemanticToken::Failure),
            cell("未观测").with_tone(SemanticToken::Unknown),
        ],
        vec![
            cell("观测地区"),
            cell("US"),
            cell("JP"),
            cell("DE"),
            cell("—"),
            cell("—"),
        ],
        vec![
            cell("账号权益"),
            cell("未验证"),
            cell("未验证"),
            cell("需登录"),
            cell("未验证"),
            cell("未观测"),
        ],
    ];

    let layout = Table::new(&columns, &rows)?
        .with_repeated_row_labels()
        .layout(width, charset);
    println!("TUC 通用表格 · 合成数据 · {width} 列\n");
    println!(
        "{}",
        render_table_styled(&layout, |role| ansi_table_foreground(color, role))
    );
    Ok(())
}
