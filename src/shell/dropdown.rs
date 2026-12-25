//! App menu: hamburger panel listing menus, with hover-driven submenu
//! flyouts. Ported identically from Peeklet's `dropdown.rs`.

use gpui::{
    App, FontWeight, MouseButton, Point, SharedString, WeakEntity, Window, div, point,
    prelude::*, px, rgba, svg,
};

use super::ClickableControl;
use super::chrome::TOP_BAR_HEIGHT;
use super::menu::{Menu, MenuItem, default_menus};
use super::root::RootView;
use crate::theme::{Theme, WEIGHT_MEDIUM, rem, with_alpha};

pub const MENU_LEFT: f32 = 34.0;
pub const PANEL_WIDTH: f32 = 200.0;
pub const SUBMENU_WIDTH: f32 = 232.0;
pub const ENTRY_HEIGHT: f32 = 24.0;
pub const SEPARATOR_HEIGHT: f32 = 11.0;
pub const PANEL_PADDING_Y: f32 = 4.0;
pub const PANEL_PADDING_X: f32 = 4.0;
const SUBMENU_OVERLAP: f32 = 1.0;
const ITEM_GAP: f32 = 2.0;
const ITEM_PADDING_LEFT: f32 = 6.0;

const ICON_CHEVRON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-miterlimit="10" stroke-width="1.5" d="m8.91 19.92l6.52-6.52c.77-.77.77-2.03 0-2.8L8.91 4.08" />
</svg>"#;

#[derive(IntoElement)]
pub struct AppMenu {
    pub root: WeakEntity<RootView>,
    pub active: Option<usize>,
    pub animation: f32,
    pub focused_menu: Option<usize>,
    pub focused_submenu_item: Option<usize>,
}

impl RenderOnce for AppMenu {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = *crate::theme::active(cx);
        let menus = default_menus();
        let opacity = self.animation.min(1.0);

        div()
            .absolute()
            .top(rem(TOP_BAR_HEIGHT + 2.0))
            .left(rem(MENU_LEFT))
            .child(self.render_panel(&menus, t, opacity, cx))
            .children(
                self.active
                    .and_then(|i| menus.get(i).map(|menu| (i, menu)))
                    .map(|(i, menu)| {
                        render_submenu(
                            i,
                            menu,
                            t,
                            opacity,
                            self.focused_submenu_item,
                            self.root.clone(),
                            cx,
                        )
                    }),
            )
    }
}

impl AppMenu {
    fn render_panel(&self, menus: &[Menu], t: Theme, opacity: f32, cx: &App) -> impl IntoElement {
        div()
            .occlude()
            .w(rem(PANEL_WIDTH))
            .flex()
            .flex_col()
            .px(rem(PANEL_PADDING_X))
            .py(rem(PANEL_PADDING_Y))
            .gap(rem(ITEM_GAP))
            .bg(rgba(t.bg_canvas))
            .border_1()
            .border_color(rgba(t.border_color))
            .rounded(rem(10.))
            .shadow(vec![t.shadow_lg()])
            .opacity(opacity)
            // ALLOW_LEFT_MOUSE_DOWN(propagation-guard): keep clicks inside app menu panel from dismissing menu
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_move({
                let root = self.root.clone();
                move |event, _, cx| {
                    let _ = root.update(cx, |root, _| root.record_cursor(event.position));
                }
            })
            .children(
                menus
                    .iter()
                    .enumerate()
                    .map(|(i, menu)| self.render_entry(i, menu, t, cx)),
            )
    }

    fn render_entry(&self, index: usize, menu: &Menu, t: Theme, cx: &App) -> impl IntoElement {
        let is_active = self.active == Some(index);
        let is_focused = self.focused_menu == Some(index) && self.focused_submenu_item.is_none();
        let root = self.root.clone();

        let hov = root
            .upgrade()
            .map(|s| s.read(cx).fade(&format!("menu-entry-{index}")))
            .unwrap_or(0.0);
        let k = hov.max(if is_active || is_focused { 1.0 } else { 0.0 });
        let bg = with_alpha(t.bg_hover, k);

        div()
            .id(SharedString::from(format!("app-menu-entry-{index}")))
            .flex()
            .items_center()
            .justify_between()
            .h(rem(ENTRY_HEIGHT))
            .pl(rem(ITEM_PADDING_LEFT))
            .pr(rem(4.))
            .rounded(rem(8.))
            .border_1()
            .border_color(rgba(if is_focused { t.accent } else { 0x00000000 }))
            .text_sm()
            .font_weight(WEIGHT_MEDIUM)
            .text_color(rgba(t.text_primary))
            .cursor_pointer()
            .bg(rgba(bg))
            .on_hover(move |hovered, window, cx| {
                let cursor = window.mouse_position();
                let fade_target = if *hovered { 1.0 } else { 0.0 };
                let mut suppressed = false;
                let _ = root.update(cx, |root, cx| {
                    root.animate_fade(&format!("menu-entry-{index}"), fade_target, cx);
                    root.record_cursor(cursor);
                    root.hovered_entry = if *hovered {
                        Some(index)
                    } else if root.hovered_entry == Some(index) {
                        None
                    } else {
                        root.hovered_entry
                    };
                    if !*hovered || !root.menu_open || root.active_menu == Some(index) {
                        return;
                    }
                    if let Some(active) = root.active_menu {
                        if cursor_in_safe_triangle(Some(active), cursor)
                            && moving_toward_submenu(&root.cursor_velocity())
                        {
                            suppressed = true;
                            return;
                        }
                    }
                    root.set_active_menu(Some(index), cx);
                });

                if suppressed {
                    let dwell_root = root.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(280))
                            .await;
                        let _ = dwell_root.update(cx, |root, cx| {
                            if root.menu_open
                                && root.hovered_entry == Some(index)
                                && root.active_menu != Some(index)
                            {
                                root.set_active_menu(Some(index), cx);
                            }
                        });
                    })
                    .detach();
                }
            })
            .on_clickable({
                let root = self.root.clone();
                move |_, _, cx| {
                    let _ = root.update(cx, |root, cx| {
                        root.set_active_menu(Some(index), cx);
                        cx.notify();
                    });
                }
            })
            .child(menu.label.clone())
            .child(
                svg()
                    .data(ICON_CHEVRON)
                    .w(rem(12.))
                    .h(rem(12.))
                    .text_color(rgba(t.text_secondary)),
            )
    }
}

fn render_submenu(
    index: usize,
    menu: &Menu,
    t: Theme,
    opacity: f32,
    focused_submenu_item: Option<usize>,
    root: WeakEntity<RootView>,
    cx: &App,
) -> impl IntoElement {
    let placement = submenu_placement(index, menu);
    let mut entry_ordinal = 0usize;

    div()
        .occlude()
        .absolute()
        .left(rem(PANEL_WIDTH - SUBMENU_OVERLAP))
        .top(rem(placement.rel_top))
        .w(rem(SUBMENU_WIDTH))
        .flex()
        .flex_col()
        .px(rem(PANEL_PADDING_X))
        .py(rem(PANEL_PADDING_Y))
        .gap(rem(ITEM_GAP))
        .bg(rgba(t.bg_canvas))
        .border_1()
        .border_color(rgba(t.border_color))
        .rounded(rem(10.))
        .shadow(vec![t.shadow_sm()])
        .opacity(opacity)
        // ALLOW_LEFT_MOUSE_DOWN(propagation-guard): keep clicks inside submenu panel from dismissing menu
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_move({
            let root = root.clone();
            move |event, _, cx| {
                let _ = root.update(cx, |root, _| root.record_cursor(event.position));
            }
        })
        .children(menu.items.iter().enumerate().map(|(i, item)| {
            let is_focused = match item {
                MenuItem::Entry(_) => {
                    let focused = focused_submenu_item == Some(entry_ordinal);
                    entry_ordinal += 1;
                    focused
                }
                MenuItem::Separator => false,
            };
            render_item(item, i, is_focused, t, root.clone(), cx)
        }))
}

fn render_item(
    item: &MenuItem,
    index: usize,
    is_focused: bool,
    t: Theme,
    root: WeakEntity<RootView>,
    cx: &App,
) -> impl IntoElement {
    match item {
        MenuItem::Separator => super::render_dashed_divider(t.border_color, 10.0, 5.0),
        MenuItem::Entry(entry) => {
            let action = entry.action.boxed_clone();
            let k = root
                .upgrade()
                .map(|s| s.read(cx).fade(&format!("submenu-{index}")))
                .unwrap_or(0.0)
                .max(if is_focused { 1.0 } else { 0.0 });
            let bg = with_alpha(t.bg_hover, k);

            div()
                .id(SharedString::from(format!("submenu-item-{index}")))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .h(rem(ENTRY_HEIGHT))
                .pl(rem(ITEM_PADDING_LEFT))
                .pr(rem(4.))
                .rounded(rem(8.))
                .border_1()
                .border_color(rgba(if is_focused { t.accent } else { 0x00000000 }))
                .text_sm()
                .font_weight(WEIGHT_MEDIUM)
                .text_color(rgba(t.text_primary))
                .cursor_pointer()
                .bg(rgba(bg))
                .on_hover({
                    let root = root.clone();
                    move |hovered, _, cx| {
                        let _ = root.update(cx, |root, cx| {
                            root.animate_fade(
                                &format!("submenu-{index}"),
                                if *hovered { 1.0 } else { 0.0 },
                                cx,
                            );
                        });
                    }
                })
                .on_clickable(move |_, window, cx| {
                    window.dispatch_action(action.boxed_clone(), cx);
                    let _ = root.update(cx, |root, cx| root.close_menu(cx));
                })
                .child(entry.label.clone())
                .children(
                    entry
                        .shortcut
                        .clone()
                        .map(|shortcut| shortcut_hint(shortcut, t)),
                )
                .into_any_element()
        }
    }
}

fn shortcut_hint(shortcut: SharedString, t: Theme) -> gpui::AnyElement {
    let pretty: String = shortcut
        .to_string()
        .split('+')
        .collect::<Vec<_>>()
        .join(" + ");
    div()
        .text_xs()
        .font_family(crate::theme::FONT_UI)
        .font_weight(FontWeight::NORMAL)
        .text_color(rgba(t.text_muted))
        .child(pretty)
        .into_any_element()
}

struct SubmenuPlacement {
    rel_top: f32,
    height: f32,
}

fn submenu_placement(index: usize, menu: &Menu) -> SubmenuPlacement {
    let rel_top = PANEL_PADDING_Y + index as f32 * (ENTRY_HEIGHT + ITEM_GAP);
    let item_heights: Vec<f32> = menu
        .items
        .iter()
        .map(|item| match item {
            MenuItem::Separator => SEPARATOR_HEIGHT,
            MenuItem::Entry(_) => ENTRY_HEIGHT,
        })
        .collect();
    let gaps = item_heights.len().saturating_sub(1) as f32 * ITEM_GAP;
    SubmenuPlacement {
        rel_top,
        height: PANEL_PADDING_Y * 2. + item_heights.iter().sum::<f32>() + gaps,
    }
}

fn cursor_in_safe_triangle(active: Option<usize>, cursor: Point<gpui::Pixels>) -> bool {
    let Some(active) = active else {
        return false;
    };
    let menus = default_menus();
    let Some(menu) = menus.get(active) else {
        return false;
    };
    let placement = submenu_placement(active, menu);

    let row_cy = TOP_BAR_HEIGHT + placement.rel_top + ENTRY_HEIGHT / 2.;
    let m = point(px(MENU_LEFT + PANEL_WIDTH / 2.), px(row_cy));
    let rb = point(
        px(MENU_LEFT + PANEL_WIDTH),
        px(TOP_BAR_HEIGHT + placement.rel_top + ENTRY_HEIGHT),
    );
    let sb = point(
        px(MENU_LEFT + PANEL_WIDTH - SUBMENU_OVERLAP),
        px(TOP_BAR_HEIGHT + placement.rel_top + placement.height),
    );

    point_in_triangle(cursor, m, rb, sb)
}

fn moving_toward_submenu(velocity: &(f32, f32)) -> bool {
    let (vx, vy) = *velocity;
    vx > 0.15 && (vx.abs() + vy.abs()) > 0.2
}

fn point_in_triangle(
    p: Point<gpui::Pixels>,
    a: Point<gpui::Pixels>,
    b: Point<gpui::Pixels>,
    c: Point<gpui::Pixels>,
) -> bool {
    let cross = |o: Point<gpui::Pixels>, u: Point<gpui::Pixels>| {
        f32::from(o.x) * f32::from(u.y) - f32::from(o.y) * f32::from(u.x)
    };
    let v0 = c - a;
    let v1 = b - a;
    let v2 = p - a;

    let denom = cross(v0, v1);
    if denom.abs() < f32::EPSILON {
        return false;
    }
    let l1 = cross(v2, v1) / denom;
    let l2 = cross(v0, v2) / denom;
    let l3 = 1. - l1 - l2;

    const TOL: f32 = 0.04;
    l1 >= -TOL && l2 >= -TOL && l3 >= -TOL
}
