//! Synthetic SegmentedMeter gallery rendered through Ratatui TestBackend.
//! No real terminal session, product data, network or private evidence.
use ratatui::{Terminal, backend::TestBackend};
use std::error::Error;
use terminal_ui_contract::{
    chrome::ColorPolicy,
    theme::{ColorLevel, ThemeResolver},
};

fn main() -> Result<(), Box<dyn Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let value = |flag: &str| {
        args.iter()
            .position(|arg| arg == flag)
            .and_then(|index| args.get(index + 1))
            .map(String::as_str)
    };
    let (width, height) = value("--size")
        .unwrap_or("100x30")
        .split_once('x')
        .ok_or("expected WIDTHxHEIGHT")?;
    let theme = ThemeResolver::resolve(
        ColorPolicy::Auto,
        true,
        args.iter().any(|arg| arg == "--no-color") || std::env::var_os("NO_COLOR").is_some(),
        if args.iter().any(|arg| arg == "--truecolor") {
            ColorLevel::TrueColor
        } else if args.iter().any(|arg| arg == "--ansi256") {
            ColorLevel::Ansi256
        } else {
            ColorLevel::Ansi16
        },
    );
    let mut terminal = Terminal::new(TestBackend::new(width.parse()?, height.parse()?))?;
    terminal.draw(|frame| {
        terminal_ui_ratatui::meter_gallery::draw_meter_gallery(
            theme,
            frame.area(),
            frame.buffer_mut(),
        );
    })?;
    let buffer = terminal.backend().buffer();
    for y in 0..buffer.area.height {
        let mut row = String::new();
        let mut skip = 0;
        for x in 0..buffer.area.width {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let symbol = buffer[(x, y)].symbol();
            row.push_str(symbol);
            skip = terminal_ui_contract::text::display_width(symbol).saturating_sub(1);
        }
        println!("{}", row.trim_end());
    }
    Ok(())
}
