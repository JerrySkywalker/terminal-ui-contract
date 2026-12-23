//! In-process inline prompts. No runtime, Ratatui, product writes or process exits.
#![forbid(unsafe_code)]

pub mod inline_rail;
pub mod meter;
mod outcome;
pub mod table;
mod theme;
pub use inline_rail::{RailChrome, style_inline_role};
pub use meter::{
    AnsiMeterPalette, MeterPalette, MeterProjection, MeterSpan, project_meter, render_meter_plain,
    render_meter_styled,
};
pub use outcome::{PromptError, PromptOutcome};
pub use terminal_ui_contract::{
    chrome::{AppearancePrefs, ColorPolicy, Density, MotionPolicy, RailMode},
    locale::{Locale, LocaleInputs, LocaleResolution, LocaleSource, resolve_locale},
    meter::{
        MAX_METER_BANDS, MAX_METER_WIDTH, MeterBand, MeterCell, MeterCellFill, MeterCharset,
        MeterError, MeterLayout, MeterScale, MeterScaleKind, MeterSpec, MeterTone, MeterValue,
        layout_meter,
    },
    theme::{ColorLevel, InlineRole},
};
pub use theme::{PromptTheme, visible_text};

use std::{
    io::{self, IsTerminal},
    marker::PhantomData,
    sync::{Mutex, MutexGuard},
};

static PRESENTATION: Mutex<()> = Mutex::new(());

/// Stable product-owned identity; disabled choices cannot be returned.
#[derive(Clone, Debug)]
pub struct Choice<T> {
    pub id: T,
    pub label: String,
    pub description: String,
    pub disabled: bool,
}
impl<T> Choice<T> {
    pub fn new(id: T, label: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            description: description.into(),
            disabled: false,
        }
    }
}

/// Owns cliclack's global theme until dropped. Never acquire on JSON/help paths.
/// A second session fails rather than deadlocking. After the session, the default
/// cliclack theme and previous console color policy are restored. Existing callers
/// with custom cliclack themes should configure their theme again after this owner.
pub struct PromptSession {
    _owner: MutexGuard<'static, ()>,
    previous_color: bool,
    previous_stdout_color: bool,
    theme: PromptTheme,
    #[cfg(windows)]
    owns_raw_mode: bool,
}

impl PromptSession {
    pub fn new(theme: PromptTheme) -> Result<Self, PromptError> {
        Self::with_rail(theme, RailMode::On)
    }

    /// Start an interactive prompt session respecting the product's `RailMode`.
    /// When `!rail_mode.show_outer()`, outer cliclack rail bars (`│`/`└`) are suppressed cleanly.
    pub fn with_rail(mut theme: PromptTheme, rail_mode: RailMode) -> Result<Self, PromptError> {
        if !interactive_capable(
            io::stdin().is_terminal(),
            io::stderr().is_terminal(),
            std::env::var("TERM").ok().as_deref(),
        ) {
            return Err(PromptError::NotTerminal);
        }
        let owner = PRESENTATION
            .try_lock()
            .map_err(|_| PromptError::TerminalBusy)?;
        // console's per-key guard restores processed input while cliclack
        // redraws. Keep Ctrl+C as input for the entire owned Windows session,
        // so cancellation reaches the normal cursor/terminal cleanup path.
        #[cfg(windows)]
        let owns_raw_mode = {
            let already_raw =
                crossterm::terminal::is_raw_mode_enabled().map_err(PromptError::Io)?;
            if !already_raw {
                crossterm::terminal::enable_raw_mode().map_err(PromptError::Io)?;
            }
            !already_raw
        };
        if std::env::var_os("NO_COLOR").is_some() {
            theme.color_level = ColorLevel::None;
        }
        let previous_color = console::colors_enabled_stderr();
        let previous_stdout_color = console::colors_enabled();
        console::set_colors_enabled(theme.color_level != ColorLevel::None);
        console::set_colors_enabled_stderr(theme.color_level != ColorLevel::None);
        cliclack::set_theme(theme::InlineTheme::new(theme, rail_mode));
        Ok(Self {
            _owner: owner,
            previous_color,
            previous_stdout_color,
            theme,
            #[cfg(windows)]
            owns_raw_mode,
        })
    }

    fn label(&self, text: &str) -> String {
        visible_text(
            text,
            usize::from(console::Term::stderr().size().1).saturating_sub(6),
        )
    }
    fn rows(&self) -> usize {
        usize::from(console::Term::stderr().size().0)
            .saturating_sub(5)
            .max(1)
    }

    pub fn select<T: Clone + Eq>(
        &mut self,
        prompt: &str,
        choices: &[Choice<T>],
        default: &T,
    ) -> PromptOutcome<T> {
        if !valid_choices(choices, std::slice::from_ref(default)) {
            return PromptOutcome::Error(PromptError::InvalidChoices);
        }
        let mut select = cliclack::select(self.label(prompt))
            .initial_value(default.clone())
            .max_rows(self.rows());
        for c in choices.iter().filter(|c| !c.disabled) {
            select = select.item(
                c.id.clone(),
                self.label(&c.label),
                self.label(&c.description),
            );
        }
        select.interact().into()
    }

    pub fn multiselect<T: Clone + Eq>(
        &mut self,
        prompt: &str,
        choices: &[Choice<T>],
        defaults: &[T],
        required: bool,
    ) -> PromptOutcome<Vec<T>> {
        if !valid_choices(choices, defaults) {
            return PromptOutcome::Error(PromptError::InvalidChoices);
        }
        let mut select = cliclack::multiselect(self.label(prompt))
            .initial_values(defaults.to_vec())
            .required(required)
            .max_rows(self.rows());
        for c in choices.iter().filter(|c| !c.disabled) {
            select = select.item(
                c.id.clone(),
                self.label(&c.label),
                self.label(&c.description),
            );
        }
        select.interact().into()
    }

    pub fn input(&mut self, prompt: &str, default: &str, required: bool) -> PromptOutcome<String> {
        self.input_checked(prompt, Some(default), required, "", |_| Ok(()))
    }
    /// Show a real fallback value or an empty-field hint. Validate on submission
    /// so the same prompt can retain and correct an invalid entry.
    pub fn input_checked(
        &mut self,
        prompt: &str,
        default: Option<&str>,
        required: bool,
        hint: &str,
        validate: impl Fn(&str) -> Result<(), String> + 'static,
    ) -> PromptOutcome<String> {
        let mut input = cliclack::input(self.label(prompt)).required(required);
        if let Some(default) = default.filter(|value| !value.is_empty()) {
            let label = match self.theme.locale {
                Locale::EnUs => "default",
                Locale::ZhCn => "默认",
            };
            input = input
                .default_input(default)
                .placeholder(&self.label(&format!("{default} ({label})")));
        } else if !hint.is_empty() {
            input = input.placeholder(&self.label(hint));
        }
        input
            .validate(move |value: &String| validate(value))
            .interact()
            .into()
    }
    pub fn secret(&mut self, prompt: &str) -> PromptOutcome<String> {
        cliclack::password(self.label(prompt))
            .mask('*')
            .interact()
            .into()
    }
    pub fn intro(&mut self, title: &str) -> io::Result<()> {
        cliclack::intro(self.label(title))
    }
    pub fn info(&mut self, message: &str) -> io::Result<()> {
        let width = usize::from(console::Term::stderr().size().1)
            .saturating_sub(6)
            .max(1);
        let safe = message
            .lines()
            .flat_map(|line| {
                terminal_ui_contract::text::wrap_display_rows(
                    &visible_text(line, usize::MAX),
                    width,
                )
            })
            .collect::<Vec<_>>();
        cliclack::log::info(safe.join("\n"))
    }
    pub fn outro(&mut self, message: &str, success: bool) -> io::Result<()> {
        if success {
            cliclack::outro(self.label(message))
        } else {
            cliclack::outro_cancel(self.label(message))
        }
    }
    pub fn confirm(&mut self, prompt: &str, default: bool) -> PromptOutcome<bool> {
        cliclack::confirm(self.label(prompt))
            .initial_value(default)
            .interact()
            .into()
    }
    pub fn progress(&mut self, message: &str, length: u64) -> PromptProgress<'_> {
        self.start_progress(cliclack::progress_bar(length), message)
    }
    pub fn download(&mut self, message: &str, length: u64) -> PromptProgress<'_> {
        self.start_progress(
            cliclack::progress_bar(length).with_download_template(),
            message,
        )
    }
    pub fn spinner(&mut self, message: &str) -> PromptProgress<'_> {
        self.start_progress(cliclack::spinner(), message)
    }
    fn start_progress(&mut self, bar: cliclack::ProgressBar, message: &str) -> PromptProgress<'_> {
        bar.start(self.label(message));
        PromptProgress {
            bar,
            cancelled: self.theme.cancelled(),
            finished: false,
            _owner: PhantomData,
        }
    }
}
impl Drop for PromptSession {
    fn drop(&mut self) {
        let _ = console::Term::stderr().show_cursor();
        cliclack::reset_theme();
        console::set_colors_enabled_stderr(self.previous_color);
        console::set_colors_enabled(self.previous_stdout_color);
        #[cfg(windows)]
        if self.owns_raw_mode {
            let _ = crossterm::terminal::disable_raw_mode();
        }
    }
}

pub struct PromptProgress<'a> {
    bar: cliclack::ProgressBar,
    cancelled: &'static str,
    finished: bool,
    _owner: PhantomData<&'a mut PromptSession>,
}
impl PromptProgress<'_> {
    pub fn advance(&self, amount: u64) {
        self.bar.inc(amount);
    }
    pub fn message(&self, message: &str) {
        self.bar.set_message(progress_label(message));
    }
    pub fn finish(mut self, message: &str) {
        self.bar.stop(progress_label(message));
        self.finished = true;
    }
    pub fn fail(mut self, message: &str) {
        self.bar.error(progress_label(message));
        self.finished = true;
    }
}

fn progress_label(message: &str) -> String {
    visible_text(
        message,
        usize::from(console::Term::stderr().size().1).saturating_sub(6),
    )
}
impl Drop for PromptProgress<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.bar.cancel(self.cancelled);
        }
    }
}

pub fn interactive_capable(stdin: bool, stderr: bool, term: Option<&str>) -> bool {
    stdin && stderr && term != Some("dumb")
}

fn valid_choices<T: Eq>(choices: &[Choice<T>], defaults: &[T]) -> bool {
    choices.iter().any(|c| !c.disabled)
        && choices
            .iter()
            .enumerate()
            .all(|(i, c)| !choices[..i].iter().any(|p| p.id == c.id))
        && defaults
            .iter()
            .all(|d| choices.iter().any(|c| !c.disabled && &c.id == d))
        && defaults
            .iter()
            .enumerate()
            .all(|(i, d)| !defaults[..i].contains(d))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_and_disabled_defaults_never_submit() {
        let mut choices = vec![Choice::new("a", "甲", ""), Choice::new("b", "乙", "")];
        choices[1].disabled = true;
        assert!(valid_choices(&choices, &["a"]));
        assert!(!valid_choices(&choices, &["b"]));
        assert!(!valid_choices(&choices, &["missing"]));
        assert!(!valid_choices(&choices, &["a", "a"]));
        choices[1].id = "a";
        assert!(!valid_choices(&choices, &[]));
        assert!(!valid_choices::<u8>(&[], &[]));
    }
    #[test]
    fn cancellation_is_distinct_from_io_error() {
        assert!(matches!(
            PromptOutcome::<()>::from(Err(io::ErrorKind::Interrupted.into())),
            PromptOutcome::Cancelled
        ));
        assert!(matches!(
            PromptOutcome::<()>::from(Err(io::ErrorKind::BrokenPipe.into())),
            PromptOutcome::Error(_)
        ));
    }
    #[test]
    fn tty_and_display_safety() {
        if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
            assert!(matches!(
                PromptSession::new(PromptTheme::default()),
                Err(PromptError::NotTerminal)
            ));
        }
        assert!(!interactive_capable(false, true, None));
        assert!(!interactive_capable(true, false, None));
        assert!(!interactive_capable(true, true, Some("dumb")));
        assert!(interactive_capable(true, true, None));
        for width in [1, 2, 50, 70, 100] {
            let text = visible_text(&"中文e\u{301}🎉".repeat(40), width);
            assert!(terminal_ui_contract::text::display_width(&text) <= width);
        }
        assert!(!visible_text("x\x1b[31m\ny", 80).contains('\x1b'));
    }
}
