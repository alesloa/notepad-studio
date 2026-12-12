use super::*;
use gpui::{AppContext, TestAppContext};

#[test]
fn preferences_constructor_keeps_nonfinite_saved_width_out_of_layout() {
    for value in ["inf", "nan", "-inf"] {
        let saved: settings::Settings = toml::from_str(&format!(
            "preferences_sidebar_width = {value}\n"
        )).unwrap();
        let _settings = settings::override_for_test(saved);
        let mut cx = TestAppContext::single();
        let dialog = cx.new(|cx| PreferencesDialog::new(ThemeMode::Dark, None, cx));
        let width = cx.update(|cx| f32::from(dialog.read(cx).sidebar_width));
        assert!(width.is_finite(), "saved {value} produced layout width {width}");
        assert_eq!(width, settings::DEFAULT_PREFERENCES_SIDEBAR_WIDTH);
        cx.quit();
    }
}

#[test]
fn preferences_constructor_preserves_finite_saved_width_and_minimum() {
    for saved_width in [-1., 0., 99., 100., 190., 420.] {
        let saved = settings::Settings {
            preferences_sidebar_width: saved_width,
            ..Default::default()
        };
        let _settings = settings::override_for_test(saved);
        let mut cx = TestAppContext::single();
        let dialog = cx.new(|cx| PreferencesDialog::new(ThemeMode::Dark, None, cx));
        let width = cx.update(|cx| f32::from(dialog.read(cx).sidebar_width));
        assert_eq!(width, saved_width.max(SIDEBAR_MIN_WIDTH_PX));
        cx.quit();
    }
}

#[test]
fn general_changes_the_interface_language_without_changing_document_defaults() {
    use crate::i18n::Language;
    use crate::syntax::LanguageId;

    let _settings = settings::override_for_test(Settings {
        default_language: Some(LanguageId::Go),
        ..Settings::default()
    });
    let mut cx = TestAppContext::single();
    let (dialog, visual) = cx.add_window_view(|_, cx| {
        PreferencesDialog::new(ThemeMode::Dark, None, cx)
    });
    visual.simulate_resize(size(px(1000.), px(420.)));
    visual.run_until_parked();
    for (selector, expected, title) in [
        ("prefs-ui-es", Language::Spanish, "Preferencias"),
        ("prefs-ui-pt-br", Language::PortugueseBrazil, "Preferências"),
        ("prefs-ui-en", Language::English, "Preferences"),
    ] {
        let bounds = visual.debug_bounds(selector).expect("interface language option");
        visual.simulate_click(bounds.center(), gpui::Modifiers::none());
        visual.run_until_parked();
        assert_eq!(i18n::current(), expected);
        assert_eq!(visual.window_title().as_deref(), Some(title));
        assert_eq!(settings::snapshot().ui_language, expected);
        let draft = visual.update(|_, cx| dialog.read(cx).commit_all());
        assert_eq!(draft.ui_language, expected);
        assert_eq!(draft.default_language, Some(LanguageId::Go));
        assert_eq!(draft.preferences_active_panel, "general");
    }
}

#[test]
fn localized_category_names_keep_their_persisted_identifiers() {
    for language in i18n::Language::ALL {
        i18n::with_language(language, || {
            let mut labels = std::collections::HashSet::new();
            for category in Category::all() {
                assert!(labels.insert(category.label()));
                assert_eq!(Category::from_id(category.id()), *category);
            }
        });
    }
}
