use cliclack::Theme;
use console::Style;
use terminal_ui_contract::{
    chrome::RailMode, locale::Locale, text::truncate_to_width, theme::ColorLevel,
};

/// Session-scoped presentation only. Products continue to own translations of domain text.
#[derive(Clone, Copy, Debug)]
pub struct PromptTheme {
    pub locale: Locale,
    pub color_level: ColorLevel,
}

impl Default for PromptTheme {
    fn default() -> Self {
        Self {
            locale: Locale::EnUs,
            color_level: ColorLevel::Ansi16,
        }
    }
}

impl PromptTheme {
    pub(crate) fn cancelled(self) -> &'static str {
        match self.locale {
            Locale::EnUs => "Cancelled",
            Locale::ZhCn => "已取消",
        }
    }
}

pub(crate) struct InlineTheme {
    theme: PromptTheme,
    rail_mode: RailMode,
}

impl InlineTheme {
    pub(crate) fn new(theme: PromptTheme, rail_mode: RailMode) -> Self {
        Self { theme, rail_mode }
    }

    fn outer_bar(&self, state: &cliclack::ThemeState) -> String {
        if self.rail_mode.show_outer() {
            self.bar_color(state).apply_to("│").to_string()
        } else {
            " ".to_owned()
        }
    }
}

impl cliclack::Theme for InlineTheme {
    fn state_symbol_color(&self, state: &cliclack::ThemeState) -> Style {
        if self.theme.color_level == ColorLevel::None {
            return Style::new();
        }
        match state {
            cliclack::ThemeState::Cancel | cliclack::ThemeState::Error(_) => Style::new().red(),
            _ => Style::new().cyan(),
        }
    }
    fn format_intro(&self, title: &str) -> String {
        if self.rail_mode.show_outer() {
            let corner = self.bar_color(&cliclack::ThemeState::Submit).apply_to("┌");
            let bar = self.bar_color(&cliclack::ThemeState::Submit).apply_to("│");
            format!("{corner}  {title}\n{bar}\n")
        } else {
            format!("   {title}\n\n")
        }
    }
    fn format_outro(&self, message: &str) -> String {
        if self.rail_mode.show_outer() {
            let corner = self.bar_color(&cliclack::ThemeState::Submit).apply_to("└");
            format!("{corner}  {message}\n\n")
        } else {
            format!("   {message}\n\n")
        }
    }
    fn format_outro_cancel(&self, message: &str) -> String {
        if self.rail_mode.show_outer() {
            let corner = self.bar_color(&cliclack::ThemeState::Cancel).apply_to("└");
            format!("{corner}  {message}\n\n")
        } else {
            format!("   {message}\n\n")
        }
    }
    fn format_footer(&self, state: &cliclack::ThemeState) -> String {
        if matches!(state, cliclack::ThemeState::Cancel) {
            if self.rail_mode.show_outer() {
                format!("└  {}\n", self.theme.cancelled())
            } else {
                format!("   {}\n", self.theme.cancelled())
            }
        } else {
            String::new()
        }
    }
    fn format_confirm(&self, state: &cliclack::ThemeState, confirm: bool) -> String {
        let (yes, no) = match self.theme.locale {
            Locale::EnUs => ("Yes", "No"),
            Locale::ZhCn => ("是", "否"),
        };
        let yes = self.radio_item(state, confirm, yes, "");
        let no = self.radio_item(state, !confirm, no, "");
        let divider = if matches!(state, cliclack::ThemeState::Active) {
            self.placeholder_style(state).apply_to(" / ").to_string()
        } else {
            String::new()
        };
        let bar = self.outer_bar(state);
        format!("{bar}  {yes}{divider}{no}\n")
    }

    fn default_download_template(&self) -> String {
        let bar = self.outer_bar(&cliclack::ThemeState::Active);
        format!("{{msg}}\n{bar}  [{{wide_bar:.cyan/blue}}] {{bytes}}/{{total_bytes}}")
    }
}

/// Remove terminal controls and truncate at grapheme/display-cell boundaries.
pub fn visible_text(value: &str, columns: usize) -> String {
    let safe: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    truncate_to_width(&safe, columns.max(1))
}
