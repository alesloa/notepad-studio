// PowerEditor/src/WinControls/Preference/preference.rc:41-42 — General / Localization.
// Original translations of the English labels in this repo. Only pass UI strings
// to tr. File names, user commands, paths, and document text are data.
use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::{Display, Write};
use std::sync::LazyLock;

use gpui::{App, Window};
use serde::{Deserialize, Serialize};

// The owner requested Spanish and issue #2 requests Brazilian Portuguese.
// The language names stay in their own language so users can always switch back.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Language {
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "pt-BR", alias = "pt-br")]
    PortugueseBrazil,
    #[default]
    #[serde(rename = "en", other)]
    English,
}

impl Language {
    pub(crate) const ALL: [Self; 3] = [Self::English, Self::Spanish, Self::PortugueseBrazil];

    pub(crate) fn native_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Spanish => "Español",
            Self::PortugueseBrazil => "Português (Brasil)",
        }
    }
}

// All GPUI windows render on the UI thread. Don't lock or clone Settings for
// each label. Background jobs send data to the UI for presentation.
thread_local! {
    static ACTIVE: Cell<Language> = const { Cell::new(Language::English) };
}

pub(crate) fn current() -> Language {
    ACTIVE.get()
}

pub(crate) fn init(language: Language) {
    ACTIVE.set(language);
}

pub(crate) fn apply(language: Language, cx: &mut App) {
    if ACTIVE.replace(language) != language {
        #[cfg(not(target_os = "macos"))]
        crate::shortcuts::reload_keymap(cx, &crate::shortcuts::load_overrides());
        crate::app::menus::rebuild_menus(cx);
        cx.refresh_windows();
    }
}

// Set the platform title on the first frame, then update existing
// dialogs when the user switches languages. Some backends cannot read titles.
pub(crate) fn sync_title(window: &mut Window, cx: &mut App, title: &str) {
    let last = window.use_state(cx, |_, _| Cell::new(None));
    if last.read(cx).replace(Some(current())) != Some(current()) {
        window.set_window_title(title);
    }
}

const CATALOGS: &[&str] = &[
    include_str!("../assets/i18n/commands.tsv"),
    include_str!("../assets/i18n/preferences.tsv"),
    include_str!("../assets/i18n/dialogs.tsv"),
    include_str!("../assets/i18n/status.tsv"),
    include_str!("../assets/i18n/secondary.tsv"),
    include_str!("../assets/i18n/text_tools.tsv"),
    include_str!("../assets/i18n/csv.tsv"),
];

fn row(line: &str) -> Option<(String, (String, String))> {
    let mut fields = line.split('\t');
    let mut next = || fields.next().filter(|s| !s.is_empty()).map(|value| {
        // A double backslash quotes the literal escapes in Find's Extended mode.
        value.split(r"\\").map(|s| s.replace(r"\n", "\n")).collect::<Vec<_>>().join("\\")
    });
    let values = (next()?, (next()?, next()?));
    fields.next().is_none().then_some(values)
}

static TRANSLATIONS: LazyLock<HashMap<String, (String, String)>> = LazyLock::new(|| {
    CATALOGS.iter().flat_map(|data| data.lines()).filter_map(row).collect()
});

pub(crate) fn tr_for(language: Language, source: &str) -> &str {
    if language == Language::English {
        return source;
    }
    match TRANSLATIONS.get(source) {
        Some((es, _)) if language == Language::Spanish => es,
        Some((_, pt)) => pt,
        None => source,
    }
}

pub(crate) fn tr(source: &str) -> &str {
    tr_for(current(), source)
}

/// Insert values only after translation. A path or query containing "{}"
/// must never become part of the format string.
pub(crate) fn format(source: &str, args: &[&dyn Display]) -> String {
    let mut rest = tr(source);
    let mut result = String::with_capacity(rest.len());
    for arg in args {
        let Some((before, after)) = rest.split_once("{}") else { break };
        result.push_str(before);
        let _ = write!(result, "{arg}");
        rest = after;
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
pub(crate) fn with_language<T>(language: Language, run: impl FnOnce() -> T) -> T {
    let previous = ACTIVE.replace(language);
    let output = run();
    ACTIVE.set(previous);
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn language_is_optional_and_unknown_values_keep_other_preferences() {
        for config in ["tab_width = 7", "tab_width = 7\nui_language = 'unknown'"] {
            let settings: Settings = toml::from_str(config).unwrap();
            assert_eq!(settings.ui_language, Language::English);
            assert_eq!(settings.tab_width, 7);
        }
        for (language, code) in Language::ALL.into_iter().zip(["en", "es", "pt-BR"]) {
            let settings = Settings { ui_language: language, ..Default::default() };
            let saved = toml::to_string(&settings).unwrap();
            assert!(saved.contains(&format!("ui_language = \"{code}\"")));
            assert_eq!(toml::from_str::<Settings>(&saved).unwrap().ui_language, language);
        }
    }

    #[test]
    fn catalogs_have_unique_complete_rows_and_keep_format_arguments() {
        let mut seen = std::collections::HashSet::new();
        for data in CATALOGS {
            for line in data.lines().filter(|s| !s.is_empty()) {
                let (en, (es, pt)) = row(line).unwrap_or_else(|| panic!("Malformed row {line:?}"));
                assert!(seen.insert(en.clone()), "Duplicate translation for {en:?}");
                for translation in [es, pt] {
                    assert!(!translation.trim().is_empty(), "{en}");
                    assert_eq!(en.matches("{}").count(), translation.matches("{}").count(), "{en}");
                }
            }
        }
    }

    #[test]
    fn fallback_and_substitution_never_reinterpret_values() {
        with_language(Language::Spanish, || {
            assert_eq!(tr("unlisted"), "unlisted");
            assert_eq!(format("{} of {}", &[&"{}λ", &5]), "{}λ de 5");
        });
        assert_eq!(tr("Find what:"), "Find what:");
        assert_eq!(tr_for(Language::PortugueseBrazil, "Find what:"), "Localizar:");
    }
}
