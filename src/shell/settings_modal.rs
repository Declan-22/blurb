//! Compact Settings modal with full-height left sidebar and Models-style
//! elevated cards + dashed dividers for Theme and UI Scale controls.

use std::collections::HashMap;

use gpui::{
    AnyElement, FontWeight, MouseButton, WeakEntity, deferred, div, prelude::*, px, rgba, svg,
};

use super::render_dashed_divider;
use super::root::RootView;
use crate::theme::{FONT_MONO, FONT_UI, Theme, ThemeMode, lerp_rgb, rem, with_alpha};

pub const UI_SCALE_STEPS: &[f32] = &[0.85, 0.90, 0.95, 1.00, 1.05, 1.10, 1.15, 1.25];

const APPEARANCE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.5">
		<path stroke-linejoin="round" d="m2 11l.1.05a9 9 0 0 0 4.025.95h11.75a9 9 0 0 0 4.025-.95L22 11" />
		<path stroke-linejoin="round" d="m4.5 11.75l1.456-5.724c.28-1.102.42-1.653.68-1.993a1.97 1.97 0 0 1 1.96-.743c.411.085.862.412 1.765 1.065c.472.342.708.514.956.607c.441.166.925.166 1.366 0c.248-.093.484-.265.957-.607c.902-.653 1.353-.98 1.764-1.065a1.97 1.97 0 0 1 1.96.743c.26.34.4.891.68 1.993L19.5 11.75m-2.5 9a3 3 0 1 0 0-6a3 3 0 0 0 0 6m-10 0a3 3 0 1 0 0-6a3 3 0 0 0 0 6" />
		<path d="M10 17.75h4m-12 0h2m16 0h2M5.5 9h12.996" />
	</g>
</svg>"#;

const THEME_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.5" d="M17.58 9.71a6 6 0 0 0-7.16 3.58m7.16-3.58A6 6 0 1 1 12 19.972M17.58 9.71a6 6 0 1 0-11.16 0m4 3.58A6 6 0 0 0 10 15.5c0 1.777.773 3.374 2 4.472m-1.58-6.682a6.01 6.01 0 0 1-4-3.58m0 0A6 6 0 1 0 12 19.972" />
</svg>"#;

const UI_SCALE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7.367 12.171L9.501 14V4.25a1.75 1.75 0 1 1 3.5 0V9.5l2.988.478c1.929.289 2.893.434 3.572.84c1.122.673 1.935 1.682 1.935 3.156c0 1.026-.254 1.715-.87 3.565c-.392 1.174-.587 1.76-.906 2.225a4 4 0 0 1-2.192 1.58c-.542.156-1.16.156-2.398.156h-1.05c-1.644 0-2.467 0-3.2-.302a4 4 0 0 1-.384-.183C9.8 20.637 9.281 20 8.244 18.722l-3.358-4.134a1.74 1.74 0 0 1 2.481-2.417M16 4.5h4m-4 0c0 .56 1.494 1.607 2 2m-2-2c0-.56 1.494-1.607 2-2m-11.5 2h-4m4 0c0 .56-1.494 1.607-2 2m2-2c0-.56-1.494-1.607-2-2" />
</svg>"#;

const LIGHT_MODE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 20 20">
	<path d="M0 0h20v20H0z" fill="none" />
	<path fill="currentColor" d="M10 2a.75.75 0 0 1 .75.75v1.5a.75.75 0 0 1-1.5 0v-1.5A.75.75 0 0 1 10 2m0 13a.75.75 0 0 1 .75.75v1.5a.75.75 0 0 1-1.5 0v-1.5A.75.75 0 0 1 10 15m0-8a3 3 0 1 0 0 6a3 3 0 0 0 0-6m5.657-1.596a.75.75 0 1 0-1.06-1.06l-1.061 1.06a.75.75 0 0 0 1.06 1.06zm-9.193 9.192a.75.75 0 1 0-1.06-1.06l-1.06 1.06a.75.75 0 0 0 1.06 1.06zM18 10a.75.75 0 0 1-.75.75h-1.5a.75.75 0 0 1 0-1.5h1.5A.75.75 0 0 1 18 10M5 10a.75.75 0 0 1-.75.75h-1.5a.75.75 0 0 1 0-1.5h1.5A.75.75 0 0 1 5 10m9.596 5.657a.75.75 0 0 0 1.06-1.06l-1.06-1.061a.75.75 0 1 0-1.06 1.06zM5.404 6.464a.75.75 0 0 0 1.06-1.06l-1.06-1.06a.75.75 0 1 0-1.061 1.06z" />
</svg>"#;

const DARK_MODE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 20 20">
	<path d="M0 0h20v20H0z" fill="none" />
	<path fill="currentColor" fill-rule="evenodd" d="M7.455 2.004a.75.75 0 0 1 .26.77a7 7 0 0 0 9.958 7.967a.75.75 0 0 1 1.067.853A8.5 8.5 0 1 1 6.647 1.921a.75.75 0 0 1 .808.083" clip-rule="evenodd" />
</svg>"#;

const TAB_BAR_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<rect width="18" height="16" x="3" y="4" rx="3" />
		<path d="M3 9h18M9 4v5m6-5v5" />
	</g>
</svg>"#;

pub fn render_settings_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    mode: ThemeMode,
    ui_scale: f32,
    hide_tab_bar: bool,
    progress: f32,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let p = progress.clamp(0.0, 1.0);
    let is_dark = mode == ThemeMode::Dark;
    let scale_pct = (ui_scale * 100.0).round() as i32;
    let can_dec = ui_scale > UI_SCALE_STEPS[0] + 0.005;
    let can_inc = ui_scale < UI_SCALE_STEPS[UI_SCALE_STEPS.len() - 1] - 0.005;
    let is_default_scale = (ui_scale - 1.0).abs() < 0.005;

    let dec_hov = fades.get("settings-scale-dec").copied().unwrap_or(0.0);
    let inc_hov = fades.get("settings-scale-inc").copied().unwrap_or(0.0);
    let reset_hov = fades.get("settings-scale-reset").copied().unwrap_or(0.0);

    // Expanding-label sliding-pill toggle math (constant total width 98px & pill width 70px -> zero shake)
    let smooth = |x: f32| {
        let c = x.clamp(0.0, 1.0);
        c * c * (3.0 - 2.0 * c)
    };
    let theme_pos_raw = fades
        .get("settings-theme-pos")
        .copied()
        .unwrap_or(if is_dark { 1.0 } else { 0.0 });
    let e_dark = smooth(theme_pos_raw);
    let e_light = 1.0 - e_dark;
    const EXTRA_W: f32 = 42.0;
    let dark_extra = EXTRA_W * e_dark;
    let light_extra = EXTRA_W - dark_extra;
    let w_light = 28.0 + light_extra;
    let w_dark = 28.0 + dark_extra;
    let ind_left = 28.0 * e_dark;
    let ind_w = 28.0 + EXTRA_W;
    let op_light = ((e_light - 0.25) / 0.75).clamp(0.0, 1.0);
    let op_dark = ((e_dark - 0.25) / 0.75).clamp(0.0, 1.0);
    let light_icon_k = e_light.max(fades.get("settings-theme-hov-light").copied().unwrap_or(0.0));
    let dark_icon_k = e_dark.max(fades.get("settings-theme-hov-dark").copied().unwrap_or(0.0));

    let hide_tabs_pos = smooth(
        fades
            .get("settings-hide-tabs-pos")
            .copied()
            .unwrap_or(if hide_tab_bar { 1.0 } else { 0.0 }),
    );
    let root_hide_tabs = root.clone();

    let root_bg = root.clone();
    let root_light = root.clone();
    let root_light_h = root.clone();
    let root_dark = root.clone();
    let root_dark_h = root.clone();
    let root_dec = root.clone();
    let root_dec_h = root.clone();
    let root_inc = root.clone();
    let root_inc_h = root.clone();
    let root_reset = root.clone();
    let root_reset_h = root.clone();

    deferred(
        div()
            .id("settings-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(rgba(with_alpha(
                0x000000ff,
                (if t.is_dark() { 0.22 } else { 0.12 }) * p,
            )))
            .flex()
            .items_center()
            .justify_center()
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let _ = root_bg.update(cx, |r, cx| r.close_settings(cx));
                cx.stop_propagation();
            })
            .child(
                div()
                    .id("settings-modal-card")
                    .w(rem(700.))
                    .h(rem(440.))
                    .rounded(rem(20.))
                    .bg(rgba(t.bg_canvas))
                    .border_1()
                    .border_color(rgba(t.border_color))
                    .opacity(p)
                    .p(rem(4.))
                    .flex()
                    .flex_row()
                    .gap(rem(4.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    // Full-height left sidebar styled identically to the main app sidebar
                    .child(
                        div()
                            .w(rem(176.))
                            .h_full()
                            .flex_shrink_0()
                            .rounded(rem(16.))
                            .bg(rgba(t.bg_sunken))
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .p(rem(4.))
                            .flex()
                            .flex_col()
                            .gap(rem(2.))
                            .child(
                                div()
                                    .id("settings-nav-appearance")
                                    .h(rem(26.))
                                    .px(rem(6.))
                                    .rounded(rem(12.))
                                    .bg(rgba(t.bg_active))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(7.))
                                    .cursor_pointer()
                                    .child(
                                        svg()
                                            .data(APPEARANCE_SVG)
                                            .w(rem(15.))
                                            .h(rem(15.))
                                            .flex_shrink_0()
                                            .text_color(rgba(t.text_secondary)),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_UI)
                                            .font_weight(FontWeight::NORMAL)
                                            .text_size(rem(13.))
                                            .text_color(rgba(t.text_secondary))
                                            .child("Appearance"),
                                    ),
                            ),
                    )
                    // Right content area
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .p(rem(14.))
                            .flex()
                            .flex_col()
                            .gap(rem(8.))
                            .child(
                                div()
                                    .pl(rem(10.))
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::NORMAL)
                                    .text_size(rem(13.))
                                    .text_color(rgba(t.text_muted))
                                    .child("Appearance"),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .rounded(rem(16.))
                                    .bg(rgba(t.bg_elevated))
                                    .border_1()
                                    .border_color(rgba(t.border_color))
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    // Row 1: Theme
                                    .child(
                                        div()
                                            .id("settings-row-theme")
                                            .px(rem(14.))
                                            .py(rem(12.))
                                            .rounded_t(rem(15.))
                                            .bg(rgba(t.bg_elevated))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(12.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(10.))
                                                    .child(
                                                        div()
                                                            .w(rem(30.))
                                                            .h(rem(30.))
                                                            .rounded(rem(8.))
                                                            .bg(rgba(t.bg_canvas))
                                                            .border_1()
                                                            .border_color(rgba(t.border_subtle))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                svg()
                                                                    .data(THEME_SVG)
                                                                    .w(rem(16.))
                                                                    .h(rem(16.))
                                                                    .text_color(rgba(
                                                                        t.text_secondary,
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .h(rem(30.))
                                                            .flex()
                                                            .flex_col()
                                                            .justify_center()
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(13.))
                                                                    .line_height(rem(15.))
                                                                    .text_color(rgba(
                                                                        t.text_primary,
                                                                    ))
                                                                    .child("Theme"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(11.5))
                                                                    .line_height(rem(14.))
                                                                    .text_color(rgba(t.text_muted))
                                                                    .child("Light or dark theme."),
                                                            ),
                                                    ),
                                            )
                                            // Light / Dark sliding-pill expanding-label toggle (identical to Notes | Enhanced | Transcript)
                                            .child(
                                                div()
                                                    .relative()
                                                    .h(rem(28.))
                                                    .rounded(rem(9.))
                                                    .bg(rgba(t.bg_canvas))
                                                    .border_1()
                                                    .border_color(rgba(t.border_subtle))
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    // Sliding active pill highlight
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .top_0()
                                                            .bottom_0()
                                                            .left(rem(ind_left))
                                                            .w(rem(ind_w))
                                                            .rounded(rem(8.))
                                                            .bg(rgba(t.bg_elevated))
                                                            .shadow(vec![t.shadow_sm()]),
                                                    )
                                                    // Light tab
                                                    .child(
                                                        div()
                                                            .id("settings-theme-light")
                                                            .relative()
                                                            .w(rem(w_light))
                                                            .h_full()
                                                            .cursor_pointer()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_start()
                                                            .on_hover(move |hovered, _, cx| {
                                                                let _ = root_light_h.update(
                                                                    cx,
                                                                    |r, cx| {
                                                                        r.animate_fade(
                                                                            "settings-theme-hov-light",
                                                                            if *hovered {
                                                                                1.0
                                                                            } else {
                                                                                0.0
                                                                            },
                                                                            cx,
                                                                        );
                                                                    },
                                                                );
                                                            })
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_light.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.set_theme_mode(
                                                                                ThemeMode::Light,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(rem(28.))
                                                                    .h_full()
                                                                    .flex_shrink_0()
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .child(
                                                                        svg()
                                                                            .data(LIGHT_MODE_SVG)
                                                                            .w(rem(13.))
                                                                            .h(rem(13.))
                                                                            .flex_shrink_0()
                                                                            .text_color(rgba(
                                                                                lerp_rgb(
                                                                                    t.text_faint,
                                                                                    t.text_secondary,
                                                                                    light_icon_k,
                                                                                ),
                                                                            )),
                                                                    ),
                                                            )
                                                            .when(op_light > 0.01, |el| {
                                                                el.child(
                                                                    div()
                                                                        .w(rem(light_extra))
                                                                        .pr(rem(8.))
                                                                        .overflow_hidden()
                                                                        .whitespace_nowrap()
                                                                        .opacity(op_light)
                                                                        .font_family(FONT_UI)
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_size(rem(13.))
                                                                        .text_color(rgba(
                                                                            t.text_secondary,
                                                                        ))
                                                                        .child("Light"),
                                                                )
                                                            }),
                                                    )
                                                    // Dark tab
                                                    .child(
                                                        div()
                                                            .id("settings-theme-dark")
                                                            .relative()
                                                            .w(rem(w_dark))
                                                            .h_full()
                                                            .cursor_pointer()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_start()
                                                            .on_hover(move |hovered, _, cx| {
                                                                let _ = root_dark_h.update(
                                                                    cx,
                                                                    |r, cx| {
                                                                        r.animate_fade(
                                                                            "settings-theme-hov-dark",
                                                                            if *hovered {
                                                                                1.0
                                                                            } else {
                                                                                0.0
                                                                            },
                                                                            cx,
                                                                        );
                                                                    },
                                                                );
                                                            })
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_dark.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.set_theme_mode(
                                                                                ThemeMode::Dark,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(rem(28.))
                                                                    .h_full()
                                                                    .flex_shrink_0()
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .child(
                                                                        svg()
                                                                            .data(DARK_MODE_SVG)
                                                                            .w(rem(13.))
                                                                            .h(rem(13.))
                                                                            .flex_shrink_0()
                                                                            .text_color(rgba(
                                                                                lerp_rgb(
                                                                                    t.text_faint,
                                                                                    t.text_secondary,
                                                                                    dark_icon_k,
                                                                                ),
                                                                            )),
                                                                    ),
                                                            )
                                                            .when(op_dark > 0.01, |el| {
                                                                el.child(
                                                                    div()
                                                                        .w(rem(dark_extra))
                                                                        .pr(rem(8.))
                                                                        .overflow_hidden()
                                                                        .whitespace_nowrap()
                                                                        .opacity(op_dark)
                                                                        .font_family(FONT_UI)
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_size(rem(13.))
                                                                        .text_color(rgba(
                                                                            t.text_secondary,
                                                                        ))
                                                                        .child("Dark"),
                                                                )
                                                            }),
                                                    ),
                                            ),
                                    )
                                    // Dashed divider identical to Models page
                                    .child(render_dashed_divider(t.border_color, 14.0, 0.0))
                                    // Row 2: UI Scale
                                    .child(
                                        div()
                                            .id("settings-row-scale")
                                            .px(rem(14.))
                                            .py(rem(12.))
                                            .bg(rgba(t.bg_elevated))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(12.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(10.))
                                                    .child(
                                                        div()
                                                            .w(rem(30.))
                                                            .h(rem(30.))
                                                            .rounded(rem(8.))
                                                            .bg(rgba(t.bg_canvas))
                                                            .border_1()
                                                            .border_color(rgba(t.border_subtle))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                svg()
                                                                    .data(UI_SCALE_SVG)
                                                                    .w(rem(16.))
                                                                    .h(rem(16.))
                                                                    .text_color(rgba(
                                                                        t.text_secondary,
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .h(rem(30.))
                                                            .flex()
                                                            .flex_col()
                                                            .justify_center()
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(13.))
                                                                    .line_height(rem(15.))
                                                                    .text_color(rgba(
                                                                        t.text_primary,
                                                                    ))
                                                                    .child("UI Scale"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(11.5))
                                                                    .line_height(rem(14.))
                                                                    .text_color(rgba(t.text_muted))
                                                                    .child("Interface zoom level."),
                                                            ),
                                                    ),
                                            )
                                            // Scale stepper + optional Reset
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(6.))
                                                    .flex_shrink_0()
                                                    .when(!is_default_scale, |el| {
                                                        el.child(
                                                            div()
                                                                .id("settings-scale-reset")
                                                                .h(rem(26.))
                                                                .px(rem(7.))
                                                                .rounded(rem(7.))
                                                                .bg(rgba(with_alpha(
                                                                    t.bg_hover, reset_hov,
                                                                )))
                                                                .flex()
                                                                .items_center()
                                                                .cursor_pointer()
                                                                .font_family(FONT_UI)
                                                                .text_size(rem(11.5))
                                                                .text_color(rgba(lerp_rgb(
                                                                    t.text_muted,
                                                                    t.text_primary,
                                                                    reset_hov,
                                                                )))
                                                                .on_hover(move |hovered, _, cx| {
                                                                    let _ = root_reset_h.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.animate_fade(
                                                                                "settings-scale-reset",
                                                                                if *hovered {
                                                                                    1.0
                                                                                } else {
                                                                                    0.0
                                                                                },
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                })
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    move |_, _, cx| {
                                                                        let _ = root_reset.update(
                                                                            cx,
                                                                            |r, cx| {
                                                                                r.set_ui_scale(
                                                                                    1.0, cx,
                                                                                );
                                                                            },
                                                                        );
                                                                        cx.stop_propagation();
                                                                    },
                                                                )
                                                                .child("Reset"),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .h(rem(26.))
                                                            .rounded(rem(7.))
                                                            .bg(rgba(t.bg_canvas))
                                                            .border_1()
                                                            .border_color(rgba(t.border_subtle))
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .child(
                                                                div()
                                                                    .id("settings-scale-dec")
                                                                    .w(rem(24.))
                                                                    .h_full()
                                                                    .rounded_l(rem(6.))
                                                                    .bg(rgba(with_alpha(
                                                                        t.bg_active,
                                                                        if can_dec {
                                                                            dec_hov
                                                                        } else {
                                                                            0.0
                                                                        },
                                                                    )))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .when(can_dec, |el| {
                                                                        el.cursor_pointer()
                                                                    })
                                                                    .font_family(FONT_MONO)
                                                                    .text_size(rem(13.))
                                                                    .text_color(rgba(if can_dec {
                                                                        lerp_rgb(
                                                                            t.text_muted,
                                                                            t.text_primary,
                                                                            dec_hov,
                                                                        )
                                                                    } else {
                                                                        t.text_faint
                                                                    }))
                                                                    .on_hover(
                                                                        move |hovered, _, cx| {
                                                                            let _ =
                                                                                root_dec_h.update(
                                                                                    cx,
                                                                                    |r, cx| {
                                                                                        r.animate_fade(
                                                                                            "settings-scale-dec",
                                                                                            if *hovered {
                                                                                                1.0
                                                                                            } else {
                                                                                                0.0
                                                                                            },
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                );
                                                                        },
                                                                    )
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        move |_, _, cx| {
                                                                            if can_dec {
                                                                                let _ =
                                                                                    root_dec.update(
                                                                                        cx,
                                                                                        |r, cx| {
                                                                                            r.step_ui_scale(-1, cx);
                                                                                        },
                                                                                    );
                                                                            }
                                                                            cx.stop_propagation();
                                                                        },
                                                                    )
                                                                    .child("−"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px(rem(8.))
                                                                    .font_family(FONT_MONO)
                                                                    .text_size(rem(11.5))
                                                                    .text_color(rgba(
                                                                        t.text_primary,
                                                                    ))
                                                                    .child(format!("{scale_pct}%")),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("settings-scale-inc")
                                                                    .w(rem(24.))
                                                                    .h_full()
                                                                    .rounded_r(rem(6.))
                                                                    .bg(rgba(with_alpha(
                                                                        t.bg_active,
                                                                        if can_inc {
                                                                            inc_hov
                                                                        } else {
                                                                            0.0
                                                                        },
                                                                    )))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .when(can_inc, |el| {
                                                                        el.cursor_pointer()
                                                                    })
                                                                    .font_family(FONT_MONO)
                                                                    .text_size(rem(13.))
                                                                    .text_color(rgba(if can_inc {
                                                                        lerp_rgb(
                                                                            t.text_muted,
                                                                            t.text_primary,
                                                                            inc_hov,
                                                                        )
                                                                    } else {
                                                                        t.text_faint
                                                                    }))
                                                                    .on_hover(
                                                                        move |hovered, _, cx| {
                                                                            let _ =
                                                                                root_inc_h.update(
                                                                                    cx,
                                                                                    |r, cx| {
                                                                                        r.animate_fade(
                                                                                            "settings-scale-inc",
                                                                                            if *hovered {
                                                                                                1.0
                                                                                            } else {
                                                                                                0.0
                                                                                            },
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                );
                                                                        },
                                                                    )
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        move |_, _, cx| {
                                                                            if can_inc {
                                                                                let _ =
                                                                                    root_inc.update(
                                                                                        cx,
                                                                                        |r, cx| {
                                                                                            r.step_ui_scale(1, cx);
                                                                                        },
                                                                                    );
                                                                            }
                                                                            cx.stop_propagation();
                                                                        },
                                                                    )
                                                                    .child("+"),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    // Dashed divider
                                    .child(render_dashed_divider(t.border_color, 14.0, 0.0))
                                    // Row 3: Hide tab bar
                                    .child(
                                        div()
                                            .id("settings-row-hide-tabs")
                                            .px(rem(14.))
                                            .py(rem(12.))
                                            .rounded_b(rem(15.))
                                            .bg(rgba(t.bg_elevated))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(12.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(10.))
                                                    .child(
                                                        div()
                                                            .w(rem(30.))
                                                            .h(rem(30.))
                                                            .rounded(rem(8.))
                                                            .bg(rgba(t.bg_canvas))
                                                            .border_1()
                                                            .border_color(rgba(t.border_subtle))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                svg()
                                                                    .data(TAB_BAR_SVG)
                                                                    .w(rem(16.))
                                                                    .h(rem(16.))
                                                                    .text_color(rgba(
                                                                        t.text_secondary,
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .h(rem(30.))
                                                            .flex()
                                                            .flex_col()
                                                            .justify_center()
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(13.))
                                                                    .line_height(rem(15.))
                                                                    .text_color(rgba(
                                                                        t.text_primary,
                                                                    ))
                                                                    .child("Hide tab bar"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(11.5))
                                                                    .line_height(rem(14.))
                                                                    .text_color(rgba(t.text_muted))
                                                                    .child("Hide tabs and blend the title bar."),
                                                            ),
                                                    ),
                                            )
                                            // Switch toggle
                                            .child(
                                                div()
                                                    .id("settings-hide-tabs-toggle")
                                                    .relative()
                                                    .w(rem(36.))
                                                    .h(rem(20.))
                                                    .rounded(rem(10.))
                                                    .bg(rgba(lerp_rgb(
                                                        t.bg_canvas,
                                                        t.accent,
                                                        hide_tabs_pos,
                                                    )))
                                                    .border_1()
                                                    .border_color(rgba(lerp_rgb(
                                                        t.border_color,
                                                        t.accent,
                                                        hide_tabs_pos,
                                                    )))
                                                    .flex_shrink_0()
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            let _ = root_hide_tabs.update(
                                                                cx,
                                                                |r, cx| {
                                                                    r.set_hide_tab_bar(
                                                                        !hide_tab_bar,
                                                                        cx,
                                                                    );
                                                                },
                                                            );
                                                            cx.stop_propagation();
                                                        },
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .top(rem(1.5))
                                                            .left(rem(1.5 + 16.0 * hide_tabs_pos))
                                                            .w(rem(15.))
                                                            .h(rem(15.))
                                                            .rounded(rem(7.5))
                                                            .bg(rgba(lerp_rgb(
                                                                t.text_muted,
                                                                0xffffffff,
                                                                hide_tabs_pos,
                                                            ))),
                                                    ),
                                            ),
                                    ),
                            ),
                    ),
            ),
    )
    .with_priority(1060)
    .into_any_element()
}
