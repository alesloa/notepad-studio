// PowerEditor/src/Notepad_plus_Window.cpp:103 — standard desktop window frame.
// GPUI requests server decorations first (gpui/src/window.rs:1116). On GNOME
// Wayland the compositor leaves this job to the app (linux/wayland/window.rs:1361).
// Read the negotiated state on each render, including after a fullscreen toggle.
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, Decorations, MouseButton, ResizeEdge,
    Tiling, Window, WindowControls, div, prelude::*, px, rgb, svg,
};

use crate::theme::Theme;

/// Ordinary dialogs clean up on entity release. The editor and retained hash
/// dialogs provide their own Close callback so they can run their preflight.
pub(crate) fn dialog(
    window: &mut Window, cx: &mut App, theme: Theme, title: &'static str,
    resizable: bool, body: impl IntoElement,
) -> AnyElement {
    let title = crate::i18n::tr(title);
    crate::i18n::sync_title(window, cx, title);
    decorate(window, theme, title, resizable, body, |_, window, _| window.remove_window())
}

pub(crate) fn decorate(
    window: &Window, theme: Theme, title: &str, resizable: bool, body: impl IntoElement,
    close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    // Leave native frames alone, including on macOS where reading the zoom
    // state would otherwise query the screen on every editor repaint.
    let Decorations::Client { tiling } = window.window_decorations() else {
        return body.into_any_element();
    };
    if window.is_fullscreen() { return body.into_any_element(); }
    let frame = Frame::new(tiling, window.is_maximized(), resizable, window.window_controls());
    frame.render(theme, title, body, close)
}

#[derive(Clone, Copy)]
struct Frame {
    controls: WindowControls,
    maximized: bool,
    tiled: Tiling,
}

impl Frame {
    fn new(tiling: Tiling, maximized: bool, resizable: bool, mut controls: WindowControls) -> Self {
        controls.maximize &= resizable;
        let tiled = if maximized || !resizable { Tiling::tiled() } else { tiling };
        Self { controls, maximized, tiled }
    }

    fn render(
        self, theme: Theme, title: &str, body: impl IntoElement,
        close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        // Like a native title bar, controls use desktop logical pixels so
        // editor zoom never shrinks the resize handles or hides Close.
        let button = |id: &'static str| {
            div().id(id).debug_selector(|| id.to_owned())
                .size(px(26.)).flex_none().flex().items_center().justify_center()
                .rounded_full().bg(rgb(theme.button_bg))
                .hover(|s| s.bg(rgb(theme.button_hover_bg)))
                .active(|s| s.bg(rgb(theme.button_pressed_bg)))
        };
        let caption = div().id("window-drag").debug_selector(|| "window-drag".into())
            .flex_1().min_w_0().h_full().flex().items_center().justify_center().px(px(8.))
            .child(div().truncate().child(title.to_owned()))
            .on_mouse_down(MouseButton::Left, move |event, window, _| {
                if event.click_count == 2 && self.controls.maximize {
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
            })
            .when(self.controls.window_menu, |el| el.on_mouse_down(
                MouseButton::Right, |event, window, _| window.show_window_menu(event.position),
            ));
        let bar = div().flex().items_center().h(px(34.)).flex_none().gap(px(6.)).pr(px(6.))
            .font_family(crate::fonts::ui()).text_size(px(13.)).text_color(rgb(theme.chrome_text))
            .bg(rgb(theme.chrome)).border_b_1().border_color(rgb(theme.border))
            .child(caption)
            .when(self.controls.minimize, |bar| {
                bar.child(button("window-minimize")
                    .child(div().w(px(10.)).h(px(1.)).bg(rgb(theme.chrome_text)))
                    .on_click(|_, window, _| window.minimize_window()))
            })
            .when(self.controls.maximize, |bar| {
                let square = || div().size(px(10.)).border_1().border_color(rgb(theme.chrome_text));
                let icon = if self.maximized {
                    // Two overlapping outlines for Restore.
                    div().relative().size(px(12.))
                        .child(square().absolute().top_0().right_0().border_l_0().border_b_0())
                        .child(square().absolute().bottom_0().left_0())
                } else {
                    square()
                };
                bar.child(button("window-maximize").child(icon)
                    .on_click(|_, window, _| window.zoom_window()))
            })
            .child(button("window-close")
                // GPUI's SVG paint reads its own text color, not its parent's.
                .child(svg().path("icons/close.svg").size(px(20.)).text_color(rgb(theme.chrome_text)))
                .on_click(close));

        // The strips occupy their own space outside the content. In particular,
        // never steal a drag on the editor scrollbar or cover the status bar.
        let t = self.tiled;
        let grip = px(5.);
        let handle = |edge, cursor| {
            div().absolute().occlude().cursor(cursor).bg(rgb(theme.chrome))
                .debug_selector(|| format!("window-resize-{edge:?}"))
                .on_mouse_down(MouseButton::Left, move |_, window, _| window.start_window_resize(edge))
        };
        use CursorStyle::{ResizeLeftRight, ResizeUpDown, ResizeUpLeftDownRight, ResizeUpRightDownLeft};
        use ResizeEdge::*;
        div().relative().size_full().flex().flex_col()
            .child(bar)
            // A block wrapper gives percentage-height descendants like
            // GutterElement a zero-height containing block in Taffy.
            .child(div().flex().flex_col().flex_1().min_h_0().min_w_0().child(body))
            .when(!t.top, |el| el.pt(grip).child(handle(Top, ResizeUpDown).top_0().left_0().w_full().h(grip)))
            .when(!t.bottom, |el| el.pb(grip).child(handle(Bottom, ResizeUpDown).bottom_0().left_0().w_full().h(grip)))
            .when(!t.left, |el| el.pl(grip).child(handle(Left, ResizeLeftRight).left_0().top_0().h_full().w(grip)))
            .when(!t.right, |el| el.pr(grip).child(handle(Right, ResizeLeftRight).right_0().top_0().h_full().w(grip)))
            .when(!t.top && !t.left, |el| el.child(handle(TopLeft, ResizeUpLeftDownRight).top_0().left_0().size(grip)))
            .when(!t.top && !t.right, |el| el.child(handle(TopRight, ResizeUpRightDownLeft).top_0().right_0().size(grip)))
            .when(!t.bottom && !t.left, |el| el.child(handle(BottomLeft, ResizeUpRightDownLeft).bottom_0().left_0().size(grip)))
            .when(!t.bottom && !t.right, |el| el.child(handle(BottomRight, ResizeUpLeftDownRight).bottom_0().right_0().size(grip)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeMode;
    use gpui::{Modifiers, TestAppContext, anchored, deferred, point, size};

    #[test]
    fn maximized_and_fixed_windows_hide_grips_but_only_maximized_can_restore() {
        let controls = WindowControls::default();
        let maximized = Frame::new(Tiling::default(), true, true, controls);
        assert!(maximized.controls.maximize, "Restore must remain available");
        assert_eq!(maximized.tiled, Tiling::tiled());
        let fixed = Frame::new(Tiling::default(), false, false, controls);
        assert!(!fixed.controls.maximize);
        assert_eq!(fixed.tiled, Tiling::tiled());
    }

    #[test]
    fn client_content_resolves_the_line_number_gutters_percentage_height() {
        struct Editor;
        impl Render for Editor {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                // Match editor_pane's nested flex rows and its full-height gutter child.
                let gutter = div().w(px(56.)).overflow_hidden().py(px(10.))
                    .child(div().size_full().debug_selector(|| "numbers".into()));
                let row = div().flex().flex_1().overflow_hidden().child(gutter);
                let pane = div().flex().flex_col().flex_1().overflow_hidden().child(row);
                let body = div().flex().flex_col().size_full().child(pane);
                Frame::new(Tiling::default(), false, true, WindowControls::default())
                    .render(Theme::for_mode(ThemeMode::Light), "Sample", body, |_, _, _| {})
            }
        }
        let mut cx = TestAppContext::single();
        let (_, visual) = cx.add_window_view(|_, _| Editor);
        visual.simulate_resize(size(px(640.), px(400.)));
        visual.run_until_parked();
        let numbers = visual.debug_bounds("numbers").unwrap();
        assert!(numbers.size.height > px(300.), "{numbers:?}");
    }

    #[test]
    fn server_decorated_dialog_keeps_the_entire_client_area() {
        struct Dialog;
        impl Render for Dialog {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let body = div().size_full().debug_selector(|| "content".into());
                dialog(window, cx, Theme::for_mode(ThemeMode::Light), "Find", true, body)
            }
        }
        let mut cx = TestAppContext::single();
        let (_, visual) = cx.add_window_view(|_, _| Dialog);
        let size = size(px(720.), px(450.));
        visual.simulate_resize(size);
        visual.run_until_parked();
        assert!(visual.debug_bounds("window-close").is_none());
        assert_eq!(visual.debug_bounds("content").unwrap().size, size);
    }

    struct TestFrame {
        frame: Frame,
        close_requests: usize,
    }

    impl Render for TestFrame {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            // Like the editor's context menus, the popup uses window coordinates.
            let menu = anchored().position(point(px(30.), px(64.)))
                .child(div().size(px(10.)).debug_selector(|| "menu".into()));
            let body = div().size_full().debug_selector(|| "content".into())
                .child(deferred(menu));
            self.frame.render(Theme::for_mode(ThemeMode::Light), &"á".repeat(512), body,
                cx.listener(|this, _, _, _| this.close_requests += 1))
        }
    }

    #[test]
    fn client_controls_fit_a_long_title_and_close_goes_through_the_owners_handler() {
        let mut cx = TestAppContext::single();
        let frame = Frame::new(Tiling::default(), false, true, WindowControls::default());
        let (view, visual) = cx.add_window_view(|_, _| TestFrame { frame, close_requests: 0 });
        visual.simulate_resize(size(px(360.), px(200.)));
        visual.run_until_parked();
        let drag = visual.debug_bounds("window-drag").unwrap();
        let min = visual.debug_bounds("window-minimize").unwrap();
        let max = visual.debug_bounds("window-maximize").unwrap();
        let close = visual.debug_bounds("window-close").unwrap();
        let body = visual.debug_bounds("content").unwrap();
        assert_eq!(visual.debug_bounds("menu").unwrap().origin, point(px(30.), px(64.)));
        assert!(drag.size.width > px(0.) && drag.right() <= min.left());
        assert!(min.right() <= max.left() && max.right() <= close.left());
        assert!(close.right() <= body.right() && close.bottom() <= body.top());
        for grip in [
            "window-resize-Top", "window-resize-TopRight", "window-resize-Right",
            "window-resize-BottomRight", "window-resize-Bottom", "window-resize-BottomLeft",
            "window-resize-Left", "window-resize-TopLeft",
        ] {
            let bounds = visual.debug_bounds(grip).unwrap();
            assert!(bounds.size.width > px(0.) && bounds.size.height > px(0.));
            assert!(!body.intersects(&bounds), "{grip} overlaps the content");
        }
        visual.simulate_click(close.center(), Modifiers::none());
        visual.run_until_parked();
        // The owner can veto close, e.g. if recovery failed.
        assert_eq!(visual.update(|_, cx| view.read(cx).close_requests), 1);
    }

    #[test]
    fn tiled_edges_and_unavailable_buttons_are_omitted() {
        let mut cx = TestAppContext::single();
        let controls = WindowControls { minimize: false, maximize: false, ..Default::default() };
        let tiled = Tiling { left: true, ..Default::default() };
        let frame = Frame::new(tiled, false, true, controls);
        let (_, visual) = cx.add_window_view(|_, _| TestFrame { frame, close_requests: 0 });
        visual.run_until_parked();
        for absent in ["window-minimize", "window-maximize", "window-resize-Left",
            "window-resize-TopLeft", "window-resize-BottomLeft"] {
            assert!(visual.debug_bounds(absent).is_none(), "{absent} must be hidden");
        }
        assert!(visual.debug_bounds("window-resize-Right").is_some());
        assert!(visual.debug_bounds("window-close").is_some());
    }
}
