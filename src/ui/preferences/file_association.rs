// The macOS bundle already declares handlers (scripts/bundle-mac.sh:77–196).
// This panel lists the candidate extensions, but cannot change associations.

use gpui::{IntoElement, ParentElement, SharedString, Styled, div, rems, rgb};

use crate::i18n::tr;
use crate::theme::Theme;

use super::widgets::render_group_box;

const CANDIDATE_EXTENSIONS: &[&str] = &[
    ".txt", ".md", ".rs", ".toml", ".json", ".yaml", ".yml", ".html", ".css",
    ".js", ".ts", ".tsx", ".py", ".go", ".c", ".cpp", ".h", ".hpp", ".sh",
    ".log", ".csv", ".xml",
];

pub(super) fn render(theme: &Theme, body: gpui::Div) -> gpui::AnyElement {
    let blocker_group = render_group_box(
        theme,
        "Status",
        vec![div()
            .text_color(rgb(theme.chrome_text))
            .text_size(rems(11. / 16.))
            .child(tr("This panel cannot change file associations yet."))
            .into_any_element()],
    );

    let extensions_grid = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(rems(8. / 16.))
        .children(CANDIDATE_EXTENSIONS.iter().map(|ext| {
            div()
                .text_color(rgb(theme.chrome_text))
                .text_size(rems(11. / 16.))
                .child(SharedString::from(*ext))
                .into_any_element()
        }))
        .into_any_element();

    let preview_group = render_group_box(
        theme,
        "Planned extensions",
        vec![extensions_grid],
    );

    body.child(blocker_group).child(preview_group).into_any_element()
}
