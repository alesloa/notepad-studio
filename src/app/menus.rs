// Menu installer + global action wiring. Each submodule owns one submenu;
// this index assembles them in visual order and installs the global
// (window-less) actions.

mod app_menu;
pub(crate) mod bookmarks;
mod edit;
mod encoding;
mod file;
mod help;
mod language;
mod macros;
mod plugins;
mod run;
mod search;
mod settings;
mod tools;
mod state;
mod view;

#[cfg(test)]
mod catalog_tests;
#[cfg(test)]
pub(crate) mod hash_tools_tests;
#[cfg(test)]
pub(crate) mod publication_fixture;

pub(crate) use state::{publish as publish_menu_state, MenuState};

use gpui::{App, Menu, MenuItem};

use crate::actions::*;
use crate::app::window::open_editor_window;
use crate::i18n::{self, Language};
use crate::ui::menu_bar::mnemonic;
use crate::workspace::Workspace;

/// Top-level order follows Notepad++ (PowerEditor/src/Notepad_plus.rc,
/// IDR_M30_MENU): File, Edit, Search, View, Encoding, Language, Settings,
/// Tools, Macro, Run, Plugins, Window, ?. Labels carry Win32 `&` access keys
/// for the in-window bar; macOS gets them stripped and keeps its app menu.
pub(crate) fn install_menus(cx: &mut App) {
    let state = state::current();
    let menus = build_menus(&state, file::build(&state), cfg!(target_os = "macos"));
    #[cfg(test)]
    publication_fixture::capture(&menus);
    cx.set_menus(menus);
}

fn build_menus(state: &MenuState, file_menu: Menu, macos: bool) -> Vec<Menu> {
    let mut menus = Vec::new();
    if macos {
        menus.push(app_menu::build());
    }
    menus.extend([
        file_menu,
        edit::build(state),
        search::build(state),
        view::build(state),
        encoding::build(state),
        language::build(state),
        settings::build(state),
        tools::build(),
        macros::build(state),
        run::build(state),
        plugins::build(state),
        help::build(state),
    ]);
    if i18n::current() != Language::English {
        for menu in &mut menus {
            localize_menu(menu);
        }
    }
    if macos {
        menus = menus.into_iter().map(strip_mnemonics).collect();
    }
    menus
}

/// Dynamic labels are data, even when a file or a saved command is called "Save".
fn dynamic_payload(action: &dyn gpui::Action) -> bool {
    let value = action.as_any();
    value.is::<FileOpenRecent>()
        || value.is::<MacroRunSaved>()
        || value.is::<RunSavedCommand>()
        || value.is::<PluginRunCommand>()
}

/// Translate the built-in labels before resolving Win32 access keys. The
/// same tree feeds the native menu, the in-window bar and its keyboard logic.
fn localize_menu(menu: &mut Menu) {
    fn translate(name: &mut gpui::SharedString) {
        let translated = i18n::tr(name);
        if translated != name.as_ref() {
            *name = translated.to_string().into();
        }
    }

    // A plugin owns its submenu title and all its command labels. It may
    // register zero commands. The built-in empty state uses PluginsOpenFolder.
    if menu.items.is_empty()
        || matches!(menu.items.first(), Some(MenuItem::Action { action, .. })
            if action.as_any().is::<PluginRunCommand>())
    {
        return;
    }
    let syntax_menu = menu.name.as_ref() == "&Language";
    translate(&mut menu.name);
    for item in &mut menu.items {
        match item {
            MenuItem::Action { name, action, .. }
                if !dynamic_payload(action.as_ref())
                    && (!syntax_menu || action.as_any().is::<LanguageNormalText>()) =>
            {
                translate(name);
            }
            MenuItem::Submenu(sub) => localize_menu(sub),
            _ => {}
        }
    }
}

/// Drop `&` access-key markers for a menu system that has none (macOS).
fn strip_mnemonics(menu: Menu) -> Menu {
    Menu {
        name: mnemonic::strip(&menu.name).into(),
        items: menu
            .items
            .into_iter()
            .map(|item| match item {
                MenuItem::Action {
                    name,
                    action,
                    os_action,
                    checked,
                } => MenuItem::Action {
                    name: mnemonic::strip(&name).into(),
                    action,
                    os_action,
                    checked,
                },
                MenuItem::Submenu(sub) => MenuItem::Submenu(strip_mnemonics(sub)),
                other => other,
            })
            .collect(),
    }
}

/// Re-emit the full menu tree. Call after any state change that affects
/// menu contents — currently the File ▸ Open Recent submenu is the only
/// dynamic surface (rebuilt on every `recent::record_opened` /
/// `recent::clear_global`), but the API stays generic for future ones.
pub(crate) fn rebuild_menus(cx: &mut App) {
    install_menus(cx);
}

pub(crate) fn install_global_actions(cx: &mut App) {
    // A global handler fired from a key chord or the in-window menu bar runs
    // while gpui holds the dispatching window, so updating that window fails
    // (`WindowHandle::update` errors): About opened a spare window and
    // dialogs lost their centre-on-workspace bounds. Handlers that touch a
    // window run deferred, after dispatch hands the window back.
    cx.on_action(|_: &Quit, cx: &mut App| cx.defer(super::quit::quit_with_recovery));
    cx.on_action(|_: &FileNewWindow, cx: &mut App| cx.defer(open_editor_window));
    // Help ▸ About — route into the focused (or any open) workspace so the
    // modal mounts on a real window. If no workspace exists (rare: macOS
    // dock-icon menu after every window has been closed), spawn a fresh
    // editor window first, then show the dialog inside it.
    cx.on_action(|_: &HelpAbout, cx: &mut App| {
        cx.defer(|cx| {
            if !show_about_in_active_window(cx) {
                open_editor_window(cx);
                show_about_in_active_window(cx);
            }
        })
    });
    cx.on_action(|_: &OpenShortcutMapper, cx: &mut App| {
        cx.defer(crate::ui::shortcut_mapper::open_or_focus);
    });
    cx.on_action(|_: &OpenPreferences, cx: &mut App| {
        cx.defer(crate::ui::preferences::open_or_focus);
    });
    cx.on_action(|_: &OpenStyleConfigurator, cx: &mut App| {
        cx.defer(crate::ui::style_configurator::open_or_focus);
    });
    cx.on_action(|_: &EditOpenTextTools, cx: &mut App| {
        cx.defer(crate::ui::text_tools::open_or_focus);
    });
    cx.on_action(|_: &EditOpenClipboardHistory, cx: &mut App| {
        cx.defer(crate::ui::clipboard_history_panel::open_or_focus);
    });
    cx.on_action(|_: &EditOpenCharacterPanel, cx: &mut App| {
        cx.defer(crate::ui::character_panel::open_or_focus);
    });

    cx.on_action(|_: &ToolsMd5Generate, cx: &mut App| { cx.defer(|cx| crate::ui::hash_tools::open(crate::hash_tools::Algorithm::Md5, crate::ui::hash_tools::Kind::Text, cx)); });
    cx.on_action(|_: &ToolsMd5GenerateFromFiles, cx: &mut App| { cx.defer(|cx| crate::ui::hash_tools::open(crate::hash_tools::Algorithm::Md5, crate::ui::hash_tools::Kind::Files, cx)); });
    cx.on_action(|_: &ToolsSha1Generate, cx: &mut App| { cx.defer(|cx| crate::ui::hash_tools::open(crate::hash_tools::Algorithm::Sha1, crate::ui::hash_tools::Kind::Text, cx)); });
    cx.on_action(|_: &ToolsSha1GenerateFromFiles, cx: &mut App| { cx.defer(|cx| crate::ui::hash_tools::open(crate::hash_tools::Algorithm::Sha1, crate::ui::hash_tools::Kind::Files, cx)); });
    cx.on_action(|_: &ToolsSha256Generate, cx: &mut App| { cx.defer(|cx| crate::ui::hash_tools::open(crate::hash_tools::Algorithm::Sha256, crate::ui::hash_tools::Kind::Text, cx)); });
    cx.on_action(|_: &ToolsSha256GenerateFromFiles, cx: &mut App| { cx.defer(|cx| crate::ui::hash_tools::open(crate::hash_tools::Algorithm::Sha256, crate::ui::hash_tools::Kind::Files, cx)); });
    cx.on_action(|_: &ToolsSha512Generate, cx: &mut App| { cx.defer(|cx| crate::ui::hash_tools::open(crate::hash_tools::Algorithm::Sha512, crate::ui::hash_tools::Kind::Text, cx)); });
    cx.on_action(|_: &ToolsSha512GenerateFromFiles, cx: &mut App| { cx.defer(|cx| crate::ui::hash_tools::open(crate::hash_tools::Algorithm::Sha512, crate::ui::hash_tools::Kind::Files, cx)); });

    cx.on_action(|_: &ToolsMd5GenerateSelection, cx: &mut App| crate::ui::hash_tools::selection::route(crate::hash_tools::Algorithm::Md5, cx));
    cx.on_action(|_: &ToolsSha1GenerateSelection, cx: &mut App| crate::ui::hash_tools::selection::route(crate::hash_tools::Algorithm::Sha1, cx));
    cx.on_action(|_: &ToolsSha256GenerateSelection, cx: &mut App| crate::ui::hash_tools::selection::route(crate::hash_tools::Algorithm::Sha256, cx));
    cx.on_action(|_: &ToolsSha512GenerateSelection, cx: &mut App| crate::ui::hash_tools::selection::route(crate::hash_tools::Algorithm::Sha512, cx));

    // Open Recent: dispatch into the focused window's Workspace via
    // `open_editor_window_with_path` so a click on a recents item opens the
    // file in the existing window if one is around, or spawns a fresh one if
    // every window is closed (matches Notepad++ on Windows; on macOS the
    // recents stay reachable from the dock-icon File menu after the last
    // window closes).
    //
    // Stale-entry handling: if the file no longer exists on disk, surface an
    // async Yes/No prompt to drop the entry from the MRU. We don't auto-prune
    // on startup because a path might be temporarily unreachable (network
    // share offline, external drive disconnected) — the user gets to decide
    // when they actually click it.
    cx.on_action(|action: &FileOpenRecent, cx: &mut App| {
        let path = action.path.clone();
        if path.exists() {
            cx.defer(move |cx| crate::app::window::open_path_in_active_or_new_window(path, cx));
            return;
        }
        let path_for_async = path.clone();
        cx.spawn(async move |cx| {
            let result = rfd::AsyncMessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(crate::consts::APP_NAME)
                .set_description(i18n::format(
                    "Could not find {}.\nRemove from recent list?",
                    &[&path_for_async.display()],
                ))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                .await;
            if matches!(result, rfd::MessageDialogResult::Yes) {
                cx.update(|cx| {
                    crate::recent::remove_path(&path_for_async);
                    rebuild_menus(cx);
                });
            }
        })
        .detach();
    });

    cx.on_action(|_: &FileClearRecent, cx: &mut App| {
        crate::recent::clear_global();
        rebuild_menus(cx);
    });

    cx.on_action(|_: &PluginsOpenFolder, _cx: &mut App| {
        crate::plugins::open_plugins_folder();
    });
}

/// Find the focused (or any) workspace window and open the About dialog
/// inside it. Returns `false` when no workspace window exists yet so the
/// caller can spawn one and retry.
fn show_about_in_active_window(cx: &mut App) -> bool {
    let workspace_window = cx
        .active_window()
        .and_then(|h| h.downcast::<Workspace>())
        .or_else(|| {
            cx.windows()
                .into_iter()
                .find_map(|h| h.downcast::<Workspace>())
        });
    let Some(handle) = workspace_window else {
        return false;
    };
    handle
        .update(cx, |workspace, _window, cx| {
            workspace.show_about_dialog(cx);
        })
        .is_ok()
}
