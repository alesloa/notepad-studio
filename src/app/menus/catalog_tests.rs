// The installer and this contract use the same builders. Payload-bearing
// recent paths, named macros, named Run commands and plugin commands need
// per-entry binding identities; their empty Default values are not shortcuts.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn collect(menu: &Menu, parents: &str, actions: &mut BTreeMap<String, String>) {
    let path = format!("{parents}{}", mnemonic::strip(&menu.name));
    for item in &menu.items {
        match item {
            MenuItem::Action { name, action, .. } if !dynamic_payload(action.as_ref()) => {
                actions.insert(action.name().into(), format!("{path} > {}", mnemonic::strip(name)));
            }
            MenuItem::Submenu(submenu) => collect(submenu, &format!("{path} > "), actions),
            _ => {}
        }
    }
}

#[test]
fn every_installed_static_menu_action_has_a_shortcut_mapper_row() {
    let _settings = crate::settings::override_for_test(crate::settings::Settings::default());
    let _recent = crate::recent::override_snapshot_for_test(Vec::new());
    let _macros = crate::macros::override_playback_for_test(Vec::new(), BTreeMap::new());
    let catalog: BTreeSet<_> = crate::shortcuts::catalog()
        .iter()
        .map(|entry| (entry.action)().name())
        .collect();
    let mut actions = BTreeMap::new();
    for macos in [false, true] {
        let state = MenuState::default();
        let file = file::build_with_recent(&crate::settings::Settings::default(), &[]);
        let menus = build_menus(&state, file, macos);
        assert_eq!(menus.first().unwrap().name.as_ref(), if macos { crate::consts::APP_NAME } else { "&File" });
        for menu in menus {
            collect(&menu, "", &mut actions);
        }
    }
    for required in ["RunCommand", "RunValidateShortcuts", "MacroPlayback", "PluginsOpenFolder", "FileClearRecent"] {
        assert!(actions.keys().any(|name| name.ends_with(&format!("::{required}"))), "missing fixed menu action {required}");
    }
    let missing: Vec<_> = actions.iter()
        .filter(|(name, _)| !catalog.contains(name.as_str()))
        .map(|(name, path)| format!("{name}: {path}"))
        .collect();
    assert!(missing.is_empty(), "{} static menu actions have no Shortcut Mapper row:\n{}", missing.len(), missing.join("\n"));
}

#[test]
fn only_payload_entries_are_exempt_from_the_menu_catalog_contract() {
    let menu = Menu {
        name: "Dynamic fixtures".into(),
        items: vec![
            MenuItem::action("Recent", FileOpenRecent { path: "neutral.txt".into() }),
            MenuItem::action("Saved macro", MacroRunSaved { name: "neutral".into() }),
            MenuItem::action("Saved Run", RunSavedCommand { id: "neutral".into() }),
            MenuItem::action("Plugin command", PluginRunCommand { plugin: "neutral".into(), command_id: 1 }),
            MenuItem::action("Run", RunCommand),
            MenuItem::action("Validate shortcuts.xml", RunValidateShortcuts),
            MenuItem::action("Plugins folder", PluginsOpenFolder),
            MenuItem::action("Save macro", MacroSaveCurrent),
            MenuItem::action("Clear recent", FileClearRecent),
        ],
    };
    let mut actions = BTreeMap::new();
    collect(&menu, "", &mut actions);
    assert_eq!(actions.len(), 5);
    assert!(actions.keys().any(|name| name.ends_with("::RunCommand")));
    assert!(actions.keys().all(|name| !name.ends_with("::RunSavedCommand")));
}

#[test]
fn translated_titles_drive_alt_keys_and_native_menus_keep_the_same_commands() {
    let _settings = crate::settings::override_for_test(crate::settings::Settings::default());
    let _recent = crate::recent::override_snapshot_for_test(Vec::new());
    let _macros = crate::macros::override_playback_for_test(Vec::new(), BTreeMap::new());
    let state = MenuState { word_wrap: true, ..MenuState::default() };
    for (language, file_label, save, wrap, preferences) in [
        (Language::English, "File", "Save", "Word Wrap", "Preferences"),
        (Language::Spanish, "Archivo", "Guardar", "Ajuste de línea", "Preferencias"),
        (Language::PortugueseBrazil, "Arquivo", "Salvar", "Quebra automática de linha", "Preferências"),
    ] {
        i18n::with_language(language, || {
            let bindings = crate::app::keymap::menu_bar_chords();
            let menus = build_menus(&state, file::build(&state), false);
            let mut keys = BTreeSet::new();
            // The last menu is the platform-specific Help title or '?'.
            for menu in menus.iter().take(menus.len() - 1) {
                let key = mnemonic::parse(&menu.name).key.expect("access key");
                assert!(keys.insert(key), "duplicate Alt+{key}");
                assert!(bindings.iter().any(|(chord, action)|
                    chord == &format!("alt-{key}")
                        && action.as_any().downcast_ref::<MenuBarOpen>().is_some_and(|a| a.key == key)));
            }
            let native = build_menus(&state, file::build(&state), true);
            assert_eq!(native[1].name.as_ref(), file_label);
            for (menu, plain) in menus.iter().zip(native.iter().skip(1)) {
                assert_eq!(mnemonic::strip(&menu.name), plain.name.as_ref());
            }
            let items = || native.iter().flat_map(|m| &m.items);
            assert!(items().any(|item| matches!(item, MenuItem::Action { name, action, .. }
                if action.as_any().is::<FileSave>() && name.as_ref() == save)));
            assert!(items().any(|item| matches!(item, MenuItem::Action { name, action, checked: true, .. }
                if action.as_any().is::<ViewWordWrap>() && name.as_ref() == wrap)));
            assert!(items().any(|item| matches!(item, MenuItem::Action { name, action, .. }
                if action.as_any().is::<OpenPreferences>() && name.starts_with(preferences))));
        });
    }
}

#[test]
fn translated_menus_do_not_translate_payloads_named_like_builtin_commands() {
    let mut menu = Menu {
        name: "&File".into(),
        items: vec![
            MenuItem::action("Save", FileSave),
            MenuItem::action("Save", FileOpenRecent { path: "Save".into() }),
            MenuItem::action("Save", MacroRunSaved { name: "Save".into() }),
            MenuItem::action("Save", RunSavedCommand { id: "neutral".into() }),
            MenuItem::submenu(Menu {
                name: "Save".into(),
                items: vec![MenuItem::action("Save", PluginRunCommand {
                    plugin: "Save".into(), command_id: 1,
                })],
            }),
            MenuItem::submenu(Menu { name: "Save".into(), items: vec![] }),
        ],
    };
    i18n::with_language(Language::PortugueseBrazil, || localize_menu(&mut menu));
    assert!(matches!(&menu.items[0], MenuItem::Action { name, .. } if name.as_ref() == "Salvar"));
    for item in &menu.items[1..] {
        match item {
            MenuItem::Action { name, .. } => assert_eq!(name.as_ref(), "Save"),
            MenuItem::Submenu(sub) => {
                assert_eq!(sub.name.as_ref(), "Save");
                assert!(sub.items.iter().all(|row|
                    matches!(row, MenuItem::Action { name, .. } if name.as_ref() == "Save")));
            }
            _ => panic!("unexpected menu row"),
        }
    }
}
