//! Window chrome: ported identically from Peeklet's `chrome.rs`
//! (undo/redo + sidebar + menu + settings + draggable/scrollable/pinnable note tabs
//! with strict z-order bands + edge fades + drag gap + native window controls).

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, MouseButton, WeakEntity, Window, WindowControlArea, canvas, deferred, div,
    prelude::*, px, rgba, svg,
};

use super::root::{NoteTab, RootView};
use super::tooltip::render_anchored_tooltip;
use crate::theme::{WEIGHT_MEDIUM, lerp_rgb, rem, with_alpha};

pub const TOP_BAR_HEIGHT: f32 = 36.0;
const TOP_BAR_BUTTON_SIZE: f32 = 24.0;
const TOP_BAR_ICON_SIZE: f32 = 20.0;
pub const TOP_BAR_CONTROL_CLUSTER_WIDTH: f32 = 86.0;

const MENU_ICON: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="2.6" d="M9.41 7.3H9.4m5.2 0h-.01M9.31 12H9.3m5.3 0h-.01m-5.18 4.7H9.4m5.2 0h-.01" />
</svg>
"#;

const SIDEBAR_ICON_COMPACT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-width="1.5">
		<rect width="14" height="14" x="5" y="5" rx="4" />
		<path stroke-linecap="round" d="M9 9v6" />
	</g>
</svg>"#;

const SETTINGS_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-width="1.5">
		<path d="M3.956 10.583L3.033 9.07a1.5 1.5 0 0 1-.016-1.538l.618-1.062a1.5 1.5 0 0 1 1.327-.744l1.73.035a1.07 1.07 0 0 0 .651-.214Q8.023 5.05 8.8 4.7c.212-.094.392-.25.505-.452l.815-1.47a1.5 1.5 0 0 1 1.311-.771h1.263a1.5 1.5 0 0 1 1.31.772l.816 1.469c.113.203.293.358.505.452a8 8 0 0 1 1.457.847c.19.14.417.22.652.214l1.73-.035a1.5 1.5 0 0 1 1.326.744l.619 1.062a1.5 1.5 0 0 1-.017 1.538l-.923 1.512c-.12.197-.167.43-.146.66a8.3 8.3 0 0 1 0 1.529c-.021.23.025.463.146.66l.923 1.513a1.5 1.5 0 0 1 .016 1.537l-.618 1.062a1.5 1.5 0 0 1-1.327.745l-1.73-.036a1.07 1.07 0 0 0-.651.214a8 8 0 0 1-1.457.847c-.212.095-.392.25-.505.453l-.815 1.469a1.5 1.5 0 0 1-1.311.772H11.43a1.5 1.5 0 0 1-1.31-.772l-.816-1.47a1.07 1.07 0 0 0-.505-.452a8 8 0 0 1-1.457-.847a1.07 1.07 0 0 0-.652-.214l-1.73.036a1.5 1.5 0 0 1-1.326-.745l-.618-1.062a1.5 1.5 0 0 1 .016-1.537l.923-1.512c.121-.198.167-.431.146-.662a8.3 8.3 0 0 1 0-1.527a1.07 1.07 0 0 0-.146-.661Z" />
		<circle cx="12.063" cy="12.008" r="3.5" />
	</g>
</svg>"#;

const TAB_CLOSE_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="m18 6l-6 6m0 0l-6 6m6-6l6 6m-6-6L6 6" />
</svg>
"#;

const TAB_PIN_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="0.96em" height="1em" viewBox="0 0 24 25">
	<path d="M0 0h24v25H0z" fill="none" />
	<path fill="currentColor" d="M11 21.715v-3.858a1 1 0 1 1 2 0v3.858l-.005.101a1 1 0 0 1-1.99 0z" />
	<path fill="currentColor" d="m15.713 7.47l.437-1.53a1.746 1.746 0 0 0-1.679-2.226H10.23A2.32 2.32 0 0 0 7.955 6.49Q8 6.715 8 6.945v3.879c0 .899-.315 1.77-.89 2.46l-.874 1.048a1.758 1.758 0 0 0 1.35 2.883h8.972a1.307 1.307 0 0 0 1.087-2.032l-.98-1.471a4.9 4.9 0 0 1-.797-2.187l-.283-2.541a3.9 3.9 0 0 1 .127-1.513Z" />
	<path fill="currentColor" d="M7.182 11.357v-3.85c0-.335-.118-.71-.335-1.168a5.5 5.5 0 0 1-.31-.804c-.265-.899.08-1.68.663-2.168c.536-.449 1.255-.653 1.924-.653h3.513l.101.005a1 1 0 0 1 0 1.99l-.101.005H9.124c-.303 0-.537.099-.64.186a.2.2 0 0 0-.037.036q0 .01.007.034c.05.17.12.344.198.51c.262.55.53 1.247.53 2.027v3.85c0 1.03-.442 1.971-1.109 2.667a13 13 0 0 0-1.169 1.39c-.114.16-.133.27-.135.322a.25.25 0 0 0 .052.159c.089.126.352.32.83.32h4.986l.101.004a1 1 0 0 1 0 1.99l-.101.005H7.65c-.986 0-1.929-.402-2.467-1.17c-.58-.826-.556-1.887.094-2.795c.356-.495.8-1.035 1.352-1.61c.358-.373.552-.833.552-1.282Z" />
	<path fill="currentColor" d="M16.818 11.357v-3.85c0-.335.117-.71.335-1.168c.116-.242.226-.515.31-.804c.265-.899-.08-1.68-.663-2.168c-.536-.449-1.255-.653-1.924-.653h-3.513l.101.005a1 1 0 0 0 0 1.99l.101.005h3.513c.303 0 .537.099.64.186q.028.024.037.036q0 .01-.007.034c-.05.17-.12.344-.198.51c-.262.55-.53 1.247-.53 2.027v3.85c0 1.03.442 1.971 1.109 2.667c.49.511.873.978 1.169 1.39c.114.16.133.27.134.322a.25.25 0 0 1-.051.159c-.089.126-.352.32-.83.32h-4.986l-.101.004a1 1 0 0 0 0 1.99l.101.005h4.986c.986 0 1.929-.402 2.467-1.17c.58-.826.556-1.887-.094-2.795a15 15 0 0 0-1.352-1.61c-.358-.373-.552-.833-.552-1.282" />
</svg>"#;

const TAB_MAX_WIDTH: f32 = 220.0;
const FOLDER_RADIUS: f32 = 10.0;
const FOLDER_PADDING_X: f32 = 20.0;
const FOLDER_SEPARATOR_HEIGHT: f32 = 16.0;

fn quarter_circle_to(
    path: &mut gpui::PathBuilder,
    from: gpui::Point<gpui::Pixels>,
    corner: gpui::Point<gpui::Pixels>,
    to: gpui::Point<gpui::Pixels>,
) {
    const K: f32 = 0.552_284_8;
    path.cubic_bezier_to(to, from + (corner - from) * K, to + (corner - to) * K);
}

/// `left_curve_k` in `[0.0, 1.0]` smoothly morphs the bottom-left convex corner:
/// `1.0` = full convex curve, `0.0` = straight vertical edge flush with the sidebar border.
fn folder_tab_shape(bg: u32, left_curve_k: f32, curve_px: f32) -> impl gpui::IntoElement {
    let k = left_curve_k.clamp(0.0, 1.0);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let curve = gpui::px(curve_px);
            let left_curve = curve * k;
            let (top, bottom) = (bounds.top(), bounds.bottom());
            let (left, right) = (bounds.left(), bounds.right());
            let (tab_left, tab_right) = (left + curve, right - curve);
            let left_foot = tab_left - left_curve;
            let radius = ((bounds.size.width - curve * 2.0) / 3.0).clamp(gpui::px(0.), curve);

            let mut path = gpui::PathBuilder::fill()
                .with_style(gpui::PathStyle::Fill(gpui::FillOptions::tolerance(0.02)));
            if k > 0.005 {
                path.move_to(gpui::point(left_foot, bottom));
                quarter_circle_to(
                    &mut path,
                    gpui::point(left_foot, bottom),
                    gpui::point(tab_left, bottom),
                    gpui::point(tab_left, bottom - left_curve),
                );
            } else {
                path.move_to(gpui::point(tab_left, bottom));
            }
            path.line_to(gpui::point(tab_left, top + radius));
            quarter_circle_to(
                &mut path,
                gpui::point(tab_left, top + radius),
                gpui::point(tab_left, top),
                gpui::point(tab_left + radius, top),
            );
            path.line_to(gpui::point(tab_right - radius, top));
            quarter_circle_to(
                &mut path,
                gpui::point(tab_right - radius, top),
                gpui::point(tab_right, top),
                gpui::point(tab_right, top + radius),
            );
            path.line_to(gpui::point(tab_right, bottom - curve));
            quarter_circle_to(
                &mut path,
                gpui::point(tab_right, bottom - curve),
                gpui::point(tab_right, bottom),
                gpui::point(right, bottom),
            );
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, gpui::rgba(bg));
            }
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .left(px(-curve_px))
    .right(px(-curve_px))
}

fn folder_tab_outline(
    color: u32,
    draw_left: bool,
    open_bottom: bool,
    left_curve_k: f32,
    curve_px: f32,
) -> impl gpui::IntoElement {
    let k = left_curve_k.clamp(0.0, 1.0);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let curve = gpui::px(curve_px);
            let left_curve = curve * k;
            let (top, bottom) = (bounds.top(), bounds.bottom());
            let (left, right) = (bounds.left(), bounds.right());
            let (tab_left, tab_right) = (left + curve, right - curve);
            let radius = ((bounds.size.width - curve * 2.0) / 3.0).clamp(gpui::px(0.), curve);

            let mut path = gpui::PathBuilder::stroke(gpui::px(1.0));
            // Snap 1px centered stroke coordinates to pixel centers (+0.5 / -0.5) so
            // horizontal and vertical tab edges render as a crisp 1px hairline matching `border_1()`.
            let half = gpui::px(0.5);
            let top_s = top + half;
            let bottom_s = bottom - half;
            let left_s = tab_left + half;
            let right_s = tab_right - half;
            let left_foot_s = left_s - left_curve;
            let right_foot_s = right_s + curve;

            if draw_left && k > 0.005 {
                path.move_to(gpui::point(left_foot_s, bottom_s));
                quarter_circle_to(
                    &mut path,
                    gpui::point(left_foot_s, bottom_s),
                    gpui::point(left_s, bottom_s),
                    gpui::point(left_s, bottom_s - left_curve),
                );
            } else {
                path.move_to(gpui::point(left_s, bottom));
            }
            path.line_to(gpui::point(left_s, top_s + radius));
            quarter_circle_to(
                &mut path,
                gpui::point(left_s, top_s + radius),
                gpui::point(left_s, top_s),
                gpui::point(left_s + radius, top_s),
            );
            path.line_to(gpui::point(right_s - radius, top_s));
            quarter_circle_to(
                &mut path,
                gpui::point(right_s - radius, top_s),
                gpui::point(right_s, top_s),
                gpui::point(right_s, top_s + radius),
            );
            path.line_to(gpui::point(right_s, bottom_s - curve));
            quarter_circle_to(
                &mut path,
                gpui::point(right_s, bottom_s - curve),
                gpui::point(right_s, bottom_s),
                gpui::point(right_foot_s, bottom_s),
            );
            if !open_bottom {
                if draw_left && k > 0.005 {
                    path.line_to(gpui::point(left_foot_s, bottom_s));
                } else {
                    path.line_to(gpui::point(left_s, bottom_s));
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, gpui::rgba(color));
            }
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .left(px(-curve_px))
    .right(px(-curve_px))
}

// ---------- Top bar ----------

#[derive(IntoElement)]
pub struct TopBar {
    pub root: WeakEntity<RootView>,
    pub menu_open: bool,
    pub icon_animation: f32,
    pub tabs: Vec<NoteTab>,
    pub active: Option<usize>,
    pub hovered: Option<i64>,
    pub recording_id: Option<i64>,
    pub sidebar_progress: f32,
    pub sidebar_width: f32,
    pub hide_tab_bar: bool,
}

impl gpui::RenderOnce for TopBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl gpui::IntoElement {
        let t = *crate::theme::active(cx);
        let scale = window.rem_size().as_f32() / 16.0;

        let _ = scale;
        let sp = self.sidebar_progress.clamp(0.0, 1.0);
        let hide_tabs = self.hide_tab_bar;
        let top_bg = if hide_tabs { t.bg_canvas } else { t.bg_sunken };
        let left_cluster_bg = if hide_tabs {
            lerp_rgb(t.bg_canvas, t.bg_sunken, sp)
        } else {
            t.bg_sunken
        };

        div()
            .id("top-bar")
            .w_full()
            .h(rem(TOP_BAR_HEIGHT))
            .flex()
            .flex_row()
            .items_center()
            .relative()
            .bg(rgba(top_bg))
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, {
                let root = self.root.clone();
                move |_, _, cx| {
                    let _ = root.update(cx, |root, cx| root.close_menu(cx));
                }
            })
            .when(!hide_tabs, |el| {
                el.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(1.))
                        .bg(rgba(t.border_color)),
                )
            })
            // Left control cluster in deferred layer (priority 800 > 603).
            // Subtract 1px when the sidebar is open so it stops just before the sidebar's
            // 1px `border_r_1` line — leaving the leftmost tab's left border uncropped and
            // aligned straight down into the sidebar/canvas divider.
            .child(
                deferred({
                    let (tb_tt_display, tb_tt_progress) = self
                        .root
                        .upgrade()
                        .map(|r| {
                            let s = r.read(cx);
                            (
                                s.toolbar_tooltip_display.clone(),
                                s.toolbar_tooltip_progress,
                            )
                        })
                        .unwrap_or((None, 0.0));
                    div()
                        .relative()
                        .h_full()
                        .min_w(px(self.sidebar_width.max(0.)))
                        .pl(rem(6.))
                        .pt(px(2.))
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .bg(rgba(left_cluster_bg))
                        .border_b_1()
                        .border_color(rgba(if hide_tabs {
                            left_cluster_bg
                        } else {
                            lerp_rgb(t.border_color, t.bg_sunken, sp)
                        }))
                        .occlude()
                        .child(render_sidebar_button(
                            t,
                            left_cluster_bg,
                            self.root.clone(),
                            shell_fade(&self.root, cx, "tb-sidebar"),
                            tb_tt_display.as_deref() == Some("tb-sidebar"),
                            tb_tt_progress,
                        ))
                        .child(render_menu_button(
                            self.menu_open,
                            self.icon_animation,
                            t,
                            left_cluster_bg,
                            self.root.clone(),
                            shell_fade(&self.root, cx, "tb-menu"),
                            tb_tt_display.as_deref() == Some("tb-menu"),
                            tb_tt_progress,
                        ))
                        .child(render_settings_button(
                            t,
                            left_cluster_bg,
                            self.root.clone(),
                            shell_fade(&self.root, cx, "tb-settings"),
                            tb_tt_display.as_deref() == Some("tb-settings"),
                            tb_tt_progress,
                        ))
                        // Pill divider stays right next to the buttons and fades out as the sidebar opens
                        .when(!hide_tabs && 1.0 - sp > 0.01, |el| {
                            el.child(
                                div()
                                    .w(rem(13.5 * (1.0 - sp)))
                                    .h_full()
                                    .flex_shrink_0()
                                    .opacity((1.0 - sp).clamp(0.0, 1.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .w(rem(2.))
                                            .h(rem(FOLDER_SEPARATOR_HEIGHT))
                                            .rounded(rem(2.))
                                            .bg(rgba(t.border_color)),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .flex_1()
                                .h_full()
                                .window_control_area(WindowControlArea::Drag),
                        )
                })
                .with_priority(800),
            )
            // Vertical line connecting the sidebar/canvas border straight to the top edge of the
            // window (priority 805 > 800 so it paints cleanly over the left cluster's bottom border).
            .when(sp > 0.01, |el| {
                el.child(
                    deferred(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px((self.sidebar_width - 1.0).max(0.)))
                            .w(px(1.))
                            .bg(rgba(with_alpha(t.border_color, sp))),
                    )
                    .with_priority(805),
                )
            })
            .when(!hide_tabs, |el| {
                el.child(TabBar {
                    root: self.root.clone(),
                    tabs: self.tabs,
                    active: self.active,
                    hovered: self.hovered,
                    recording_id: self.recording_id,
                    sidebar_progress: sp,
                })
            })
            .when(hide_tabs, |el| {
                el.child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .window_control_area(WindowControlArea::Drag),
                )
            })
            .child(render_window_controls(t, hide_tabs, window.is_maximized(), cx))
    }
}

fn render_menu_button(
    _menu_open: bool,
    animation: f32,
    t: crate::theme::Theme,
    base_bg: u32,
    root: WeakEntity<RootView>,
    hover_fade: f32,
    show_tooltip: bool,
    tooltip_progress: f32,
) -> AnyElement {
    let act = animation.clamp(0., 1.);
    let k = act.max(hover_fade);
    let bg = crate::theme::lerp_rgb(base_bg, t.bg_active_hover, k);

    div()
        .id("app-menu-button")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w(rem(TOP_BAR_BUTTON_SIZE))
        .h(rem(TOP_BAR_BUTTON_SIZE))
        .ml(rem(2.))
        .my(rem((TOP_BAR_HEIGHT - TOP_BAR_BUTTON_SIZE) / 2.))
        .rounded(rem(9.))
        .cursor_pointer()
        .bg(rgba(bg))
        .on_hover({
            let root = root.clone();
            move |hovered, _, cx| {
                let _ = root.update(cx, |root, cx| {
                    root.animate_fade("tb-menu", if *hovered { 1.0 } else { 0.0 }, cx);
                    if *hovered {
                        root.set_toolbar_tooltip_hover(Some("tb-menu"), cx);
                    } else {
                        root.clear_toolbar_tooltip_hover("tb-menu", cx);
                    }
                });
            }
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root.update(cx, |root, cx| {
                root.dismiss_toolbar_tooltip("tb-menu", cx);
                root.toggle_menu(cx);
                cx.stop_propagation();
            });
        })
        .child(
            svg()
                .data(MENU_ICON)
                .w(rem(TOP_BAR_ICON_SIZE))
                .h(rem(TOP_BAR_ICON_SIZE))
                .text_color(rgba(crate::theme::lerp_rgb(
                    t.text_muted,
                    t.text_primary,
                    k,
                ))),
        )
        .when(show_tooltip && tooltip_progress > 0.005, |el| {
            el.child(render_anchored_tooltip("Menu", None, tooltip_progress, &t))
        })
        .into_any_element()
}

fn render_sidebar_button(
    t: crate::theme::Theme,
    base_bg: u32,
    root: WeakEntity<RootView>,
    fade: f32,
    show_tooltip: bool,
    tooltip_progress: f32,
) -> AnyElement {
    div()
        .id("sidebar-toggle")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w(rem(TOP_BAR_BUTTON_SIZE))
        .h(rem(TOP_BAR_BUTTON_SIZE))
        .my(rem((TOP_BAR_HEIGHT - TOP_BAR_BUTTON_SIZE) / 2.))
        .rounded(rem(9.))
        .cursor_pointer()
        .bg(rgba(crate::theme::lerp_rgb(
            base_bg,
            t.bg_active_hover,
            fade,
        )))
        .on_hover({
            let root = root.clone();
            move |hovered, _, cx| {
                let _ = root.update(cx, |root, cx| {
                    root.animate_fade("tb-sidebar", if *hovered { 1.0 } else { 0.0 }, cx);
                    if *hovered {
                        root.set_toolbar_tooltip_hover(Some("tb-sidebar"), cx);
                    } else {
                        root.clear_toolbar_tooltip_hover("tb-sidebar", cx);
                    }
                });
            }
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root.update(cx, |root, cx| {
                root.dismiss_toolbar_tooltip("tb-sidebar", cx);
                root.toggle_sidebar(cx);
                cx.stop_propagation();
            });
        })
        .child(
            svg()
                .data(SIDEBAR_ICON_COMPACT)
                .w(rem(TOP_BAR_ICON_SIZE))
                .h(rem(TOP_BAR_ICON_SIZE))
                .text_color(rgba(crate::theme::lerp_rgb(
                    t.text_muted,
                    t.text_primary,
                    fade,
                ))),
        )
        .when(show_tooltip && tooltip_progress > 0.005, |el| {
            el.child(render_anchored_tooltip(
                "Toggle Sidebar",
                Some("Ctrl+\\"),
                tooltip_progress,
                &t,
            ))
        })
        .into_any_element()
}

fn render_settings_button(
    t: crate::theme::Theme,
    base_bg: u32,
    root: WeakEntity<RootView>,
    fade: f32,
    show_tooltip: bool,
    tooltip_progress: f32,
) -> AnyElement {
    div()
        .id("app-settings-button")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w(rem(TOP_BAR_BUTTON_SIZE))
        .h(rem(TOP_BAR_BUTTON_SIZE))
        .ml(rem(2.))
        .my(rem((TOP_BAR_HEIGHT - TOP_BAR_BUTTON_SIZE) / 2.))
        .rounded(rem(9.))
        .cursor_pointer()
        .bg(rgba(crate::theme::lerp_rgb(
            base_bg,
            t.bg_active_hover,
            fade,
        )))
        .on_hover({
            let root = root.clone();
            move |hovered, _, cx| {
                let _ = root.update(cx, |root, cx| {
                    root.animate_fade("tb-settings", if *hovered { 1.0 } else { 0.0 }, cx);
                    if *hovered {
                        root.set_toolbar_tooltip_hover(Some("tb-settings"), cx);
                    } else {
                        root.clear_toolbar_tooltip_hover("tb-settings", cx);
                    }
                });
            }
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root.update(cx, |root, cx| {
                root.dismiss_toolbar_tooltip("tb-settings", cx);
                root.toggle_settings(cx);
                cx.stop_propagation();
            });
        })
        .child(
            svg()
                .data(SETTINGS_ICON)
                .w(rem(15.5))
                .h(rem(15.5))
                .text_color(rgba(crate::theme::lerp_rgb(
                    t.text_muted,
                    t.text_primary,
                    fade,
                ))),
        )
        .when(show_tooltip && tooltip_progress > 0.005, |el| {
            el.child(render_anchored_tooltip(
                "Settings",
                None,
                tooltip_progress,
                &t,
            ))
        })
        .into_any_element()
}

fn render_window_controls(
    t: crate::theme::Theme,
    hide_tab_bar: bool,
    is_maximized: bool,
    _cx: &App,
) -> AnyElement {
    let ctrl_bg = if hide_tab_bar { t.bg_canvas } else { t.bg_sunken };
    let control = |id: &'static str,
                   area: gpui::WindowControlArea,
                   content: AnyElement,
                   on_press: Box<dyn Fn(&mut Window, &mut App)>|
     -> AnyElement {
        let el = div()
            .id(id)
            .w(rem(46.))
            .h_full()
            .occlude()
            .window_control_area(area)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(rgba(t.bg_hover)));
        #[cfg(not(target_os = "windows"))]
        let el = el
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(move |_, window, cx| {
                on_press(window, cx);
            });
        #[cfg(target_os = "windows")]
        let _ = on_press;
        el.child(content).into_any_element()
    };

    let max_icon = if is_maximized {
        div()
            .relative()
            .size(px(10.))
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .right(px(0.))
                    .size(px(8.))
                    .border_1()
                    .border_color(rgba(t.text_secondary)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(0.))
                    .left(px(0.))
                    .size(px(8.))
                    .bg(rgba(ctrl_bg))
                    .border_1()
                    .border_color(rgba(t.text_secondary)),
            )
            .into_any_element()
    } else {
        div()
            .size(px(9.))
            .border_1()
            .border_color(rgba(t.text_secondary))
            .into_any_element()
    };

    div()
        .relative()
        .flex_shrink_0()
        .w(rem(46.0 * 3.0))
        .h_full()
        .child(
            deferred(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .bg(rgba(ctrl_bg))
                    .border_b_1()
                    .border_color(rgba(if hide_tab_bar { ctrl_bg } else { t.border_color }))
                    .child(control(
                        "window-minimize",
                        gpui::WindowControlArea::Min,
                        div()
                            .w(rem(10.))
                            .h(px(1.))
                            .bg(rgba(t.text_secondary))
                            .into_any_element(),
                        Box::new(|window, _| window.minimize_window()),
                    ))
                    .child(control(
                        "window-maximize",
                        gpui::WindowControlArea::Max,
                        max_icon,
                        Box::new(|window, _| window.zoom_window()),
                    ))
                    .child(control(
                        "window-close",
                        gpui::WindowControlArea::Close,
                        div()
                            .text_sm()
                            .text_color(rgba(t.text_primary))
                            .child("✕")
                            .into_any_element(),
                        Box::new(|window, _| window.remove_window()),
                    )),
            )
            .with_priority(800),
        )
        .into_any_element()
}

fn shell_fade(root: &WeakEntity<RootView>, cx: &App, key: &str) -> f32 {
    root.upgrade().map(|s| s.read(cx).fade(key)).unwrap_or(0.0)
}

// ---------- Tabs in the top bar (strictly meeting notes, Peeklet behavior) ----------

#[derive(IntoElement)]
pub struct TabBar {
    pub root: WeakEntity<RootView>,
    pub tabs: Vec<NoteTab>,
    pub active: Option<usize>,
    pub hovered: Option<i64>,
    pub recording_id: Option<i64>,
    pub sidebar_progress: f32,
}

impl gpui::RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl gpui::IntoElement {
        let t = *crate::theme::active(cx);
        const DRAG_GAP_W: f32 = 64.0;
        let root_for_scroll = self.root.clone();
        let root_for_move = self.root.clone();
        let root_for_up = self.root.clone();
        let root_for_wheel = self.root.clone();

        let (
            tab_scroll_offset,
            tab_reorder,
            tab_slide_offsets,
            left_occ,
            total_tabs_w,
            tab_widths,
            tab_viewport_width,
            hovered_pin_tab,
            hovered_close_tab,
            tooltip_display,
            tooltip_progress,
        ) = self
            .root
            .upgrade()
            .map(|r| {
                let s = r.read(cx);
                (
                    s.tab_scroll_offset,
                    s.tab_reorder,
                    s.tab_slide_offsets.clone(),
                    s.left_occupancy(),
                    s.total_tabs_width(),
                    s.tab_widths.clone(),
                    s.tab_viewport_width.clone(),
                    s.hovered_pin_tab,
                    s.hovered_close_tab,
                    s.toolbar_tooltip_display.clone(),
                    s.toolbar_tooltip_progress,
                )
            })
            .unwrap_or_else(|| {
                (
                    0.0,
                    None,
                    std::collections::HashMap::new(),
                    0.0,
                    0.0,
                    Rc::new(std::cell::RefCell::new(std::collections::HashMap::new())),
                    Rc::new(Cell::new(0.0)),
                    None,
                    None,
                    None,
                    0.0,
                )
            });

        let measured_vp_w = tab_viewport_width.get();
        let tab_vp_w = if measured_vp_w > 1.0 {
            measured_vp_w
        } else {
            (window.viewport_size().width.as_f32()
                - left_occ.max(TOP_BAR_CONTROL_CLUSTER_WIDTH)
                - 138.0
                - DRAG_GAP_W
                - 80.0)
                .max(120.0)
        };
        let max_scroll = (total_tabs_w - tab_vp_w).max(0.0);
        let scroll_offset = tab_scroll_offset.clamp(0.0, max_scroll);
        const RIGHT_FADE_W: f32 = 48.0;
        const RIGHT_FADE_DRAG_W: f32 = RIGHT_FADE_W * 0.6;
        const LEFT_FADE_W: f32 = 48.0;

        let (dragged_overflows_left, dragged_overflows_right) = match tab_reorder {
            Some(d) if d.active => {
                let map = tab_widths.borrow();
                let mut left_x = 8.0_f32;
                let mut found = None;
                for tab in &self.tabs {
                    let w = map.get(&tab.meeting_id).copied().unwrap_or(128.0);
                    if tab.meeting_id == d.tab_id {
                        found = Some((left_x + d.offset_x - scroll_offset, w));
                        break;
                    }
                    left_x += w;
                }
                if let Some((vis_left, w)) = found {
                    (vis_left < LEFT_FADE_W, vis_left + w > tab_vp_w - RIGHT_FADE_W)
                } else {
                    (false, false)
                }
            }
            _ => (false, false),
        };
        let pinned_count = self.tabs.iter().filter(|t| t.pinned).count();
        let show_left_fade =
            pinned_count == 0 && (scroll_offset > 1.0 || dragged_overflows_left);
        let show_right_fade = scroll_offset + 1.0 < max_scroll || dragged_overflows_right;
        let pinned_total_w: f32 = {
            let map = tab_widths.borrow();
            let mut sum = 0.0_f32;
            for tab in &self.tabs {
                if tab.pinned {
                    sum += map.get(&tab.meeting_id).copied().unwrap_or(128.0);
                }
            }
            if sum > 0.0 {
                sum + FOLDER_RADIUS + 4.0
            } else {
                0.0
            }
        };
        let ui_scale = window.rem_size().as_f32() / 16.0;
        let curve_px = (FOLDER_RADIUS * ui_scale).round();
        let vp_width_ref = tab_viewport_width.clone();

        div()
            .id("tab-bar")
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_row()
            .items_stretch()
            .overflow_hidden()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .id("tab-viewport")
                    .relative()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .pr(rem(8.))
                    .overflow_hidden()
                    .on_scroll_wheel(move |ev: &gpui::ScrollWheelEvent, _, cx| {
                        let delta = match ev.delta {
                            gpui::ScrollDelta::Pixels(p) => {
                                let dx = p.x.as_f32();
                                let dy = p.y.as_f32();
                                if dx.abs() > dy.abs() { -dx } else { -dy }
                            }
                            gpui::ScrollDelta::Lines(p) => {
                                if p.x.abs() > p.y.abs() {
                                    -p.x * 48.0
                                } else {
                                    -p.y * 48.0
                                }
                            }
                        };
                        let _ = root_for_wheel.update(cx, |root, cx| {
                            root.scroll_tabs(delta, tab_vp_w, cx);
                        });
                        cx.stop_propagation();
                    })
                    .on_mouse_down(
                        MouseButton::Middle,
                        move |event: &gpui::MouseDownEvent, _, cx| {
                            let _ = root_for_scroll.update(cx, |root, _| {
                                root.begin_tab_scroll(event.position.x.as_f32())
                            });
                            cx.stop_propagation();
                        },
                    )
                    .on_mouse_move(move |event: &gpui::MouseMoveEvent, _, cx| {
                        let _ = root_for_move.update(cx, |root, cx| {
                            root.update_tab_scroll(event.position.x.as_f32(), tab_vp_w, cx);
                            if event.pressed_button == Some(MouseButton::Left) {
                                root.update_tab_reorder(event.position.x.as_f32(), cx);
                            } else if root.tab_reorder.is_some() {
                                root.end_tab_reorder(cx);
                            }
                        });
                    })
                    .on_mouse_up(MouseButton::Middle, move |_, _, cx| {
                        let _ = root_for_up.update(cx, |root, cx| root.end_tab_scroll(cx));
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, _, _| {
                                let w = bounds.size.width.as_f32();
                                if w > 1.0 {
                                    vp_width_ref.set(w);
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .id("tab-strip")
                            .absolute()
                            .left(px(-scroll_offset))
                            .top(px(0.))
                            .h_full()
                            .flex()
                            .flex_row()
                            .items_end()
                            .pl(rem(FOLDER_RADIUS + 4.0))
                            .pr(rem(FOLDER_RADIUS + 4.0))
                            .children(self.tabs.iter().enumerate().map(|(i, tab)| {
                                let root = self.root.clone();
                                let root_right_click = self.root.clone();
                                let tab_id = tab.meeting_id;
                                let is_pinned = tab.pinned;
                                let is_active = self.active == Some(i);
                                let is_hovered =
                                    tab_reorder.is_none() && self.hovered == Some(tab_id);
                                let _is_recording = self.recording_id == Some(tab_id);
                                let is_dragging = tab_reorder
                                    .is_some_and(|d| d.active && d.tab_id == tab_id);
                                let is_pressed =
                                    tab_reorder.is_some_and(|d| d.tab_id == tab_id);
                                let visual_dx = if is_dragging {
                                    tab_reorder.map(|d| d.offset_x).unwrap_or(0.0)
                                } else {
                                    tab_slide_offsets.get(&tab_id).copied().unwrap_or(0.0)
                                };
                                // Lock pinned tabs in place so they never scroll off-screen.
                                let pinned_lock_dx = if is_pinned { scroll_offset } else { 0.0 };

                                // Strict z-index bands (pinned tabs always sit above all unpinned tabs):
                                //   unpinned inactive: 10..299
                                //   unpinned active:   350..353
                                //   pinned backdrop:   415
                                //   pinned inactive:   420..499
                                //   pinned active:     520..523
                                //   dragged:           600..603
                                //   edge fades:        700 / 710
                                //   solid drag gap:    750
                                //   window ctrls:      800
                                let is_first_unpinned_active = is_active
                                    && !is_pinned
                                    && pinned_count > 0
                                    && i == pinned_count
                                    && scroll_offset < 1.0;
                                let base_z = if is_dragging {
                                    600
                                } else if is_pinned && is_active {
                                    520
                                } else if is_first_unpinned_active {
                                    500
                                } else if is_pinned {
                                    420 + (self.tabs.len() - i).min(18) * 4
                                } else if is_active {
                                    350
                                } else {
                                    10 + (self.tabs.len() - i).min(70) * 4
                                };
                                let tab_bg = if is_active {
                                    t.bg_canvas
                                } else if is_pressed {
                                    t.bg_active
                                } else if is_hovered {
                                    t.bg_hover
                                } else {
                                    t.bg_sunken
                                };
                                let widths_ref = tab_widths.clone();

                                div()
                                    .id(format!("tab-{tab_id}"))
                                    .h(rem(TOP_BAR_HEIGHT - 6.))
                                    .mt(rem(6.))
                                    .mb(px(0.))
                                    .when(i > 0, |el| el.ml(px(-1.)))
                                    .min_w(rem(84.))
                                    .max_w(rem(TAB_MAX_WIDTH))
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_row()
                                    .items_stretch()
                                    .cursor_pointer()
                                    .rounded_tl(rem(FOLDER_RADIUS))
                                    .rounded_tr(rem(FOLDER_RADIUS))
                                    .relative()
                                    .left(px(visual_dx + pinned_lock_dx))
                                    .bg(rgba(0x00000000))
                                    .child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, _, _| {
                                                let w = bounds.size.width.as_f32();
                                                if w > 1.0 {
                                                    widths_ref.borrow_mut().insert(tab_id, w);
                                                }
                                            },
                                        )
                                        .absolute()
                                        .inset_0(),
                                    )
                                    .on_hover({
                                        let root = root.clone();
                                        move |hovered, _, cx| {
                                            let _ = root.update(cx, |root, cx| {
                                                if *hovered {
                                                    root.set_hovered_tab(Some(tab_id), cx);
                                                } else {
                                                    root.clear_hovered_tab(tab_id, cx);
                                                }
                                            });
                                        }
                                    })
                                    .child(
                                        deferred(folder_tab_shape(tab_bg, 1.0, curve_px))
                                            .with_priority(base_z),
                                    )
                                    .child(
                                        deferred(folder_tab_outline(
                                            t.border_color,
                                            true,
                                            is_active,
                                            1.0,
                                            curve_px,
                                        ))
                                        .with_priority(base_z + 1),
                                    )
                                    .child(
                                        deferred(
                                            div()
                                                .relative()
                                                .id(format!("tab-surface-{tab_id}"))
                                                .occlude()
                                                .min_w(px(0.))
                                                .flex_1()
                                                .h_full()
                                                .flex_shrink_0()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .cursor_pointer()
                                                .pl(rem(if is_pinned {
                                                    8.0
                                                } else {
                                                    FOLDER_PADDING_X
                                                }))
                                                .pr(rem(28.))
                                                .when(is_pinned, |el| el.gap(rem(5.)))
                                                .on_scroll_wheel({
                                                    let root = root.clone();
                                                    move |ev: &gpui::ScrollWheelEvent, _, cx| {
                                                        let delta = match ev.delta {
                                                            gpui::ScrollDelta::Pixels(p) => {
                                                                let dx = p.x.as_f32();
                                                                let dy = p.y.as_f32();
                                                                if dx.abs() > dy.abs() {
                                                                    -dx
                                                                } else {
                                                                    -dy
                                                                }
                                                            }
                                                            gpui::ScrollDelta::Lines(p) => {
                                                                if p.x.abs() > p.y.abs() {
                                                                    -p.x * 48.0
                                                                } else {
                                                                    -p.y * 48.0
                                                                }
                                                            }
                                                        };
                                                        let _ = root.update(cx, |root, cx| {
                                                            root.scroll_tabs(delta, tab_vp_w, cx);
                                                        });
                                                        cx.stop_propagation();
                                                    }
                                                })
                                                .on_mouse_move({
                                                    let root = root.clone();
                                                    move |ev: &gpui::MouseMoveEvent, _, cx| {
                                                        let _ = root.update(cx, |root, cx| {
                                                            if root.tab_reorder.is_some() {
                                                                if ev.pressed_button
                                                                    == Some(MouseButton::Left)
                                                                {
                                                                    root.update_tab_reorder(
                                                                        ev.position.x.as_f32(),
                                                                        cx,
                                                                    );
                                                                } else {
                                                                    root.end_tab_reorder(cx);
                                                                }
                                                            }
                                                        });
                                                    }
                                                })
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    {
                                                        let root = root.clone();
                                                        move |ev: &gpui::MouseDownEvent, _, cx| {
                                                            let _ = root.update(cx, |root, cx| {
                                                                root.close_tab_context_menu(cx);
                                                                root.begin_tab_reorder(
                                                                    tab_id,
                                                                    ev.position.x.as_f32(),
                                                                    cx,
                                                                );
                                                            });
                                                            cx.stop_propagation();
                                                        }
                                                    },
                                                )
                                                .on_mouse_up(
                                                    MouseButton::Left,
                                                    {
                                                        let root = root.clone();
                                                        move |_, _, cx| {
                                                            let _ = root.update(cx, |root, cx| {
                                                                root.end_tab_reorder(cx);
                                                            });
                                                            cx.stop_propagation();
                                                        }
                                                    },
                                                )
                                                .on_mouse_down(
                                                    MouseButton::Right,
                                                    move |ev: &gpui::MouseDownEvent, _, cx| {
                                                        let _ =
                                                            root_right_click.update(cx, |root, cx| {
                                                                root.open_tab_context_menu(
                                                                    tab_id,
                                                                    ev.position.x.as_f32(),
                                                                    ev.position.y.as_f32(),
                                                                    cx,
                                                                );
                                                            });
                                                        cx.stop_propagation();
                                                    },
                                                )
                                                .on_hover({
                                                    let root = self.root.clone();
                                                    move |hovered, _, cx| {
                                                        let _ = root.update(cx, |root, cx| {
                                                            if *hovered {
                                                                root.set_hovered_tab(
                                                                    Some(tab_id),
                                                                    cx,
                                                                );
                                                            } else {
                                                                root.clear_hovered_tab(tab_id, cx);
                                                            }
                                                        });
                                                    }
                                                })
                                                .when(is_pinned, |el| {
                                                    let root_pin_hover = self.root.clone();
                                                    let root_pin_click = self.root.clone();
                                                    let pin_fade_key = format!("tab-pin-{tab_id}");
                                                    let pin_fade = self
                                                        .root
                                                        .upgrade()
                                                        .map(|r| r.read(cx).fade(&pin_fade_key))
                                                        .unwrap_or(0.0);
                                                    let pin_hover_bg = if is_active {
                                                        t.bg_hover
                                                    } else {
                                                        t.bg_active
                                                    };
                                                    let pin_hovered = hovered_pin_tab == Some(tab_id);
                                                    let pin_btn = div()
                                                        .id(format!("tab-pin-{tab_id}"))
                                                        .w(rem(16.))
                                                        .min_w(rem(16.))
                                                        .h(rem(16.))
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .rounded(rem(4.))
                                                        .cursor_pointer()
                                                        .bg(rgba(with_alpha(
                                                            pin_hover_bg,
                                                            pin_fade,
                                                        )))
                                                        .on_hover(move |hovered, _, cx| {
                                                            let _ = root_pin_hover.update(
                                                                cx,
                                                                |root, cx| {
                                                                    root.animate_fade(
                                                                        &pin_fade_key,
                                                                        if *hovered {
                                                                            1.0
                                                                        } else {
                                                                            0.0
                                                                        },
                                                                        cx,
                                                                    );
                                                                    if *hovered {
                                                                        root.hovered_pin_tab = Some(tab_id);
                                                                        root.set_toolbar_tooltip_hover(
                                                                            Some("tab-unpin"),
                                                                            cx,
                                                                        );
                                                                    } else {
                                                                        if root.hovered_pin_tab == Some(tab_id) {
                                                                            root.hovered_pin_tab = None;
                                                                        }
                                                                        root.clear_toolbar_tooltip_hover(
                                                                            "tab-unpin",
                                                                            cx,
                                                                        );
                                                                    }
                                                                    cx.notify();
                                                                },
                                                            );
                                                        })
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            move |_, _, cx| {
                                                                let _ = root_pin_click.update(
                                                                    cx,
                                                                    |root, cx| {
                                                                        root.dismiss_toolbar_tooltip(
                                                                            "tab-unpin",
                                                                            cx,
                                                                        );
                                                                        root.toggle_pin_tab(
                                                                            tab_id, cx,
                                                                        );
                                                                    },
                                                                );
                                                                cx.stop_propagation();
                                                            },
                                                        )
                                                        .child(
                                                            svg()
                                                                .data(TAB_PIN_ICON)
                                                                .w(rem(12.))
                                                                .h(rem(12.))
                                                                .text_color(rgba(lerp_rgb(
                                                                    t.text_faint,
                                                                    t.text_secondary,
                                                                    pin_fade,
                                                                ))),
                                                        );
                                                    el.child(
                                                        div()
                                                            .relative()
                                                            .flex_shrink_0()
                                                            .child(pin_btn)
                                                            .when(
                                                                pin_hovered
                                                                    && tooltip_display.as_deref() == Some("tab-unpin")
                                                                    && tooltip_progress > 0.005,
                                                                |w| {
                                                                    w.child(render_anchored_tooltip(
                                                                        "Unpin Tab",
                                                                        None,
                                                                        tooltip_progress,
                                                                        &t,
                                                                    ))
                                                                },
                                                            ),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .min_w(px(0.))
                                                        .flex_1()
                                                        .h_full()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            div()
                                                                .w_full()
                                                                .min_w(px(0.))
                                                                .text_center()
                                                                .text_sm()
                                                                .font_weight(WEIGHT_MEDIUM)
                                                                .text_color(rgba(if is_active {
                                                                    t.text_primary
                                                                } else {
                                                                    t.text_secondary
                                                                }))
                                                                .whitespace_nowrap()
                                                                .overflow_hidden()
                                                                .text_ellipsis()
                                                                .child(tab.title.clone()),
                                                        ),
                                                )
                                                .child({
                                                    let root = self.root.clone();
                                                    let close_fade_key = format!("tab-close-{tab_id}");
                                                    let close_fade = root
                                                        .upgrade()
                                                        .map(|r| r.read(cx).fade(&close_fade_key))
                                                        .unwrap_or(0.0);
                                                    let close_hover_bg = if is_active {
                                                        t.bg_hover
                                                    } else {
                                                        t.bg_active
                                                    };
                                                    let close_hovered_this =
                                                        hovered_close_tab == Some(tab_id);
                                                    div()
                                                        .absolute()
                                                        .right(rem(4.))
                                                        .top_0()
                                                        .bottom(px(0.))
                                                        .w(rem(16.))
                                                        .opacity(if is_hovered { 1.0 } else { 0.0 })
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            div()
                                                                .relative()
                                                                .id(format!("tab-close-{tab_id}"))
                                                                .w(rem(16.))
                                                                .min_w(rem(16.))
                                                                .h(rem(16.))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .rounded(rem(4.))
                                                                .cursor_pointer()
                                                                .bg(rgba(with_alpha(
                                                                    close_hover_bg,
                                                                    close_fade,
                                                                )))
                                                                .on_hover({
                                                                    let root = root.clone();
                                                                    let close_fade_key =
                                                                        close_fade_key.clone();
                                                                    move |hovered, _, cx| {
                                                                        let _ = root.update(
                                                                            cx,
                                                                            |root, cx| {
                                                                                root.animate_fade(
                                                                                    &close_fade_key,
                                                                                    if *hovered {
                                                                                        1.0
                                                                                    } else {
                                                                                        0.0
                                                                                    },
                                                                                    cx,
                                                                                );
                                                                                if *hovered {
                                                                                    root.hovered_close_tab = Some(tab_id);
                                                                                    root.set_toolbar_tooltip_hover(
                                                                                        Some("tab-close"),
                                                                                        cx,
                                                                                    );
                                                                                } else {
                                                                                    if root.hovered_close_tab == Some(tab_id) {
                                                                                        root.hovered_close_tab = None;
                                                                                    }
                                                                                    root.clear_toolbar_tooltip_hover(
                                                                                        "tab-close",
                                                                                        cx,
                                                                                    );
                                                                                }
                                                                                cx.notify();
                                                                            },
                                                                        );
                                                                    }
                                                                })
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    move |_, _, cx| {
                                                                        let _ = root.update(
                                                                            cx,
                                                                            |root, cx| {
                                                                                root.dismiss_toolbar_tooltip(
                                                                                    "tab-close",
                                                                                    cx,
                                                                                );
                                                                                root.close_tab_by_id(
                                                                                    tab_id, cx,
                                                                                );
                                                                            },
                                                                        );
                                                                        cx.stop_propagation();
                                                                    },
                                                                )
                                                                .child(
                                                                    svg()
                                                                        .data(TAB_CLOSE_ICON)
                                                                        .w(rem(12.))
                                                                        .h(rem(12.))
                                                                        .text_color(rgba(lerp_rgb(
                                                                            t.text_secondary,
                                                                            t.text_primary,
                                                                            close_fade,
                                                                        ))),
                                                                )
                                                                .when(
                                                                    close_hovered_this
                                                                        && tooltip_display.as_deref() == Some("tab-close")
                                                                        && tooltip_progress > 0.005,
                                                                    |w| {
                                                                        w.child(render_anchored_tooltip(
                                                                            "Close Tab",
                                                                            Some("Ctrl+W"),
                                                                            tooltip_progress,
                                                                            &t,
                                                                        ))
                                                                    },
                                                                ),
                                                        )
                                                }),
                                        )
                                        .with_priority(base_z + 2),
                                    )
                            })),
                    )
                    // Opaque backdrop behind locked pinned tabs — inset by FOLDER_RADIUS on
                    // the right so it never crops an unpinned tab peeking behind the pinned
                    // tab's rounded top-right corner.
                    .when(pinned_total_w > FOLDER_RADIUS + 1.0 && scroll_offset > 0.5, |vp| {
                        let mask_w = (pinned_total_w - FOLDER_RADIUS).max(0.0);
                        vp.child(
                            deferred(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left_0()
                                    .w(px(mask_w))
                                    .bg(rgba(t.bg_sunken))
                                    .border_b_1()
                                    .border_color(rgba(t.border_color)),
                            )
                            .with_priority(415),
                        )
                    })
                    // Left-edge gradient fade (instant, full width) + window drag overlay.
                    .when(show_left_fade, |vp| {
                        let drag_w = LEFT_FADE_W * 0.6;
                        vp.child(
                            deferred(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left_0()
                                    .w(rem(LEFT_FADE_W))
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom(px(1.))
                                            .left_0()
                                            .right_0()
                                            .bg(gpui::linear_gradient(
                                                90.0,
                                                gpui::linear_color_stop(rgba(t.bg_sunken), 0.0),
                                                gpui::linear_color_stop(
                                                    rgba(t.bg_sunken & 0xffffff00),
                                                    1.0,
                                                ),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .bottom_0()
                                            .h(px(1.))
                                            .bg(gpui::linear_gradient(
                                                90.0,
                                                gpui::linear_color_stop(rgba(t.border_color), 0.0),
                                                gpui::linear_color_stop(
                                                    rgba(t.border_color & 0xffffff00),
                                                    1.0,
                                                ),
                                            )),
                                    ),
                            )
                            .with_priority(700),
                        )
                        .child(
                            deferred(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left_0()
                                    .w(rem(drag_w))
                                    .occlude()
                                    .child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .window_control_area(WindowControlArea::Drag),
                                    ),
                            )
                            .with_priority(710),
                        )
                    })
                    // Right-edge gradient fade + drag blocker
                    .when(show_right_fade, |vp| {
                        vp.child(
                            deferred(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right_0()
                                    .w(rem(RIGHT_FADE_W))
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom(px(1.))
                                            .left_0()
                                            .right_0()
                                            .bg(gpui::linear_gradient(
                                                90.0,
                                                gpui::linear_color_stop(
                                                    rgba(t.bg_sunken & 0xffffff00),
                                                    0.0,
                                                ),
                                                gpui::linear_color_stop(rgba(t.bg_sunken), 1.0),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .bottom_0()
                                            .h(px(1.))
                                            .bg(gpui::linear_gradient(
                                                90.0,
                                                gpui::linear_color_stop(
                                                    rgba(t.border_color & 0xffffff00),
                                                    0.0,
                                                ),
                                                gpui::linear_color_stop(
                                                    rgba(t.border_color),
                                                    1.0,
                                                ),
                                            )),
                                    ),
                            )
                            .with_priority(700),
                        )
                        .child(
                            deferred(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right_0()
                                    .w(rem(RIGHT_FADE_DRAG_W))
                                    .occlude()
                                    .child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .window_control_area(WindowControlArea::Drag),
                                    ),
                            )
                            .with_priority(710),
                        )
                    }),
            )
            // Reserved opaque window-drag gap before window controls (priority 750)
            .child(
                div()
                    .relative()
                    .w(rem(DRAG_GAP_W))
                    .h_full()
                    .flex_shrink_0()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        deferred(
                            div()
                                .absolute()
                                .inset_0()
                                .occlude()
                                .bg(rgba(t.bg_sunken))
                                .border_b_1()
                                .border_color(rgba(t.border_color))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .window_control_area(WindowControlArea::Drag),
                                ),
                        )
                        .with_priority(750),
                    ),
            )
    }
}
