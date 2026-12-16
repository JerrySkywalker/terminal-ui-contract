use console::Style;
use terminal_ui_contract::{locale::Locale, text::truncate_to_width, theme::ColorLevel};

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

pub(crate) struct InlineTheme(pub PromptTheme);
impl cliclack::Theme for InlineTheme {
    fn state_symbol_color(&self, state: &cliclack::ThemeState) -> Style {
        if self.0.color_level == ColorLevel::None {
            return Style::new();
        }
        match state {
            cliclack::ThemeState::Cancel | cliclack::ThemeState::Error(_) => Style::new().red(),
            _ => Style::new().cyan(),
        }
    }
    fn format_footer(&self, state: &cliclack::ThemeState) -> String {
        if matches!(state, cliclack::ThemeState::Cancel) {
            format!("└  {}\n", self.0.cancelled())
        } else {
            String::new()
        }
    }
    fn format_confirm(&self, state: &cliclack::ThemeState, confirm: bool) -> String {
        let (yes, no) = match self.0.locale {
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
        let bar = self.bar_color(state).apply_to("│");
        format!("{bar}  {yes}{divider}{no}\n")
    }

    fn default_download_template(&self) -> String {
        let bar = self.bar_color(&cliclack::ThemeState::Active).apply_to("│");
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
