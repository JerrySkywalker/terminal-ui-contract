//! Compile and behavior compatibility for the pre-existing public API surface.
//! Additive meter work must not remove or rename these frozen symbols.
use terminal_ui_contract::{
    chrome::{ColorPolicy, color_enabled},
    document::Verdict,
    footer::{FooterState, format_footer},
    input::{InputKind, admits_input},
    keymap::{KeymapProfile, NavigationPolicy, parse_chord},
    layout::HUMAN_SHELL,
    locale::{Locale, LocaleInputs, resolve_locale},
    meter::{MeterCharset, MeterTone},
    navigation::TopLevelNavigation,
    text::{display_width, fit_display_width, wrap_display_rows},
    theme::{ColorLevel, SemanticToken, ThemeResolver},
    viewport::{LayoutClass, ResponsivePolicy},
};

#[test]
fn frozen_core_symbols_and_behavior_remain_available() {
    assert!(color_enabled(ColorPolicy::Auto, true, false));
    assert_eq!(Verdict::Pass.marker(), "PASS");
    assert_eq!(
        format_footer(FooterState::HelpOverlay, |_| "dismiss"),
        "Esc/?/q dismiss"
    );
    assert!(admits_input(InputKind::Press));
    assert!(parse_chord("Ctrl+C").is_ok());
    assert!(HUMAN_SHELL.supports(80, 24));
    assert_eq!(Locale::parse("zh-CN"), Some(Locale::ZhCn));
    assert_eq!(
        resolve_locale(LocaleInputs {
            cli: Some("en-US"),
            ..LocaleInputs::default()
        })
        .locale,
        Locale::EnUs
    );
    assert_eq!(display_width("诊"), 2);
    assert_eq!(fit_display_width("abcdef", 4), "a...");
    assert_eq!(wrap_display_rows("abc", 2), vec!["ab", "c"]);
    assert_eq!(
        ThemeResolver::resolve(ColorPolicy::Never, true, false, ColorLevel::TrueColor).color_level,
        ColorLevel::None
    );
    assert_eq!(SemanticToken::Information, SemanticToken::Information);
    assert_eq!(
        ResponsivePolicy::default().classify(80, 24),
        LayoutClass::Full
    );
    let nav: TopLevelNavigation<u8> = TopLevelNavigation::new(1);
    assert_eq!(nav.current(), 1);
    assert_eq!(KeymapProfile::Standard, KeymapProfile::Standard);
    assert_eq!(NavigationPolicy::Pane, NavigationPolicy::Pane);
    assert_eq!(MeterTone::Neutral, MeterTone::Neutral);
    assert_eq!(MeterCharset::Unicode, MeterCharset::Unicode);
}
