//! Compact Settings modal with full-height left sidebar and Models-style
//! elevated cards + dashed dividers for Theme and UI Scale controls.

use std::collections::HashMap;

use gpui::{
    AnyElement, FontWeight, MouseButton, ScrollHandle, WeakEntity, Window, deferred, div,
    prelude::*, px, rgba, svg,
};

use super::overlay_manager::SettingsModalControl;
use super::render_dashed_divider;
use super::root::RootView;
use super::smooth_scroll::{SmoothScrollId, smooth_scroll_wrapper};
use super::text_field::{TextFieldState, render_text_field_content};
use crate::icons::ICON_TRASH;
use crate::persist::DictionaryEntry;
use crate::reduced_motion::ReduceMotionMode;
use crate::theme::{FONT_MONO, FONT_UI, Theme, ThemeMode, lerp_rgb, rem, with_alpha};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Dictionary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictField {
    Term,
    Hint,
    Aliases,
}

pub const UI_SCALE_STEPS: &[f32] = &[
    0.85, 0.90, 0.95, 1.00, 1.05, 1.10, 1.15, 1.25, 1.35, 1.50, 1.75, 2.00,
];
pub const UI_SCALE_MIN: f32 = UI_SCALE_STEPS[0];
pub const UI_SCALE_MAX: f32 = UI_SCALE_STEPS[UI_SCALE_STEPS.len() - 1];

/// Clamp a persisted or requested UI scale factor to the supported `UI_SCALE_STEPS` range.
#[inline]
pub fn clamp_ui_scale(scale: f32) -> f32 {
    scale.clamp(UI_SCALE_MIN, UI_SCALE_MAX)
}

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

const TRAY_ICON_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<rect width="18" height="16" x="3" y="4" rx="3" />
		<path d="M3 15h18M15 17.5h2" />
	</g>
</svg>"#;

const REDUCE_MOTION_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<circle cx="15.5" cy="12" r="5" />
		<path d="M8.5 7.5a5 5 0 0 0 0 9M4 9.5a3 3 0 0 0 0 5" />
	</g>
</svg>"#;

const DICTIONARY_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M6 9H4.571C3.57 9 3.068 9 2.702 8.77a1.5 1.5 0 0 1-.472-.472C2 7.932 2 7.431 2 6.428V5a2 2 0 1 1 4 0zm0 0v10a2 2 0 0 0 2 2m0 0h11.143c.798 0 1.197 0 1.518-.112a2 2 0 0 0 1.227-1.227c.112-.321.112-.72.112-1.518c0-.599 0-.898-.084-1.138a1.5 1.5 0 0 0-.92-.92C20.754 16 20.455 16 19.856 16H13c-1.414 0-2.121 0-2.56.44C10 16.878 10 17.585 10 19a2 2 0 0 1-2 2" />
		<path d="M4 3h10c2.357 0 3.535 0 4.268.732S19 5.643 19 8v8m-9-9h5m-5 4h3" />
	</g>
</svg>"#;

const ARROW_UP_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2.2" d="M12 5.5V19m6-8s-4.419-6-6-6s-6 6-6 6" />
</svg>"#;

#[allow(clippy::too_many_arguments)]
pub fn render_settings_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    active_tab: SettingsTab,
    mode: ThemeMode,
    ui_scale: f32,
    hide_tab_bar: bool,
    close_to_tray: bool,
    reduce_motion_mode: ReduceMotionMode,
    dictionary: &[DictionaryEntry],
    dict_scroll: &ScrollHandle,
    dict_term: &TextFieldState,
    dict_hint: &TextFieldState,
    dict_aliases: &TextFieldState,
    dict_focus: DictField,
    caret_visible: bool,
    focused_control: Option<SettingsModalControl>,
    progress: f32,
    fades: &HashMap<String, f32>,
    window: &Window,
) -> AnyElement {
    let p = progress.clamp(0.0, 1.0);
    let scale = (window.rem_size().as_f32() / 16.0).max(0.5);
    let vp = window.viewport_size();
    let avail_w_rem = ((vp.width.as_f32() - 32.0).max(200.0)) / scale;
    let stacked_nav = avail_w_rem < 520.0;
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

    let close_tray_pos = smooth(
        fades
            .get("settings-close-tray-pos")
            .copied()
            .unwrap_or(if close_to_tray { 1.0 } else { 0.0 }),
    );
    let root_close_tray = root.clone();
    let root_motion_sys = root.clone();
    let root_motion_sys_h = root.clone();
    let root_motion_on = root.clone();
    let root_motion_on_h = root.clone();
    let root_motion_off = root.clone();
    let root_motion_off_h = root.clone();
    let motion_sys_hov = fades.get("settings-motion-hov-system").copied().unwrap_or(0.0);
    let motion_on_hov = fades.get("settings-motion-hov-on").copied().unwrap_or(0.0);
    let motion_off_hov = fades.get("settings-motion-hov-off").copied().unwrap_or(0.0);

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

    let dict_panel: Option<AnyElement> = if active_tab == SettingsTab::Dictionary {
        Some(render_dictionary_tab(
            t,
            root.clone(),
            dictionary,
            dict_scroll,
            dict_term,
            dict_hint,
            dict_aliases,
            dict_focus,
            caret_visible,
            focused_control,
            fades,
        ))
    } else {
        None
    };

    deferred(
        div()
            .id("settings-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .p(px(16.))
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
                    .w_full()
                    .max_w(rem(700.))
                    .h_full()
                    .max_h(rem(440.))
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .overflow_hidden()
                    .rounded(rem(20.))
                    .bg(rgba(t.bg_canvas))
                    .border_1()
                    .border_color(rgba(t.border_color))
                    .opacity(p)
                    .p(rem(4.))
                    .flex()
                    .when(stacked_nav, |el| el.flex_col())
                    .when(!stacked_nav, |el| el.flex_row())
                    .gap(rem(4.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    // Navigation sidebar (vertical on wide viewports, horizontal wrapping bar on narrow/zoomed viewports)
                    .child({
                        let is_app = active_tab == SettingsTab::Appearance;
                        let is_dict = active_tab == SettingsTab::Dictionary;
                        let app_hov = fades.get("settings-nav-app").copied().unwrap_or(0.0);
                        let dict_hov = fades.get("settings-nav-dict").copied().unwrap_or(0.0);
                        let root_app_h = root.clone();
                        let root_app_c = root.clone();
                        let root_dict_h = root.clone();
                        let root_dict_c = root.clone();
                        div()
                            .when(stacked_nav, |el| {
                                el.w_full()
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(rem(4.))
                            })
                            .when(!stacked_nav, |el| {
                                el.w(rem(176.))
                                    .h_full()
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_col()
                                    .gap(rem(2.))
                            })
                            .rounded(rem(16.))
                            .bg(rgba(t.bg_sunken))
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .p(rem(4.))
                            .child(
                                div()
                                    .id("settings-nav-appearance")
                                    .h(rem(26.))
                                    .px(rem(6.))
                                    .rounded(rem(12.))
                                    .bg(rgba(if is_app {
                                        t.bg_active
                                    } else {
                                        with_alpha(t.bg_active, app_hov * 0.65)
                                    }))
                                    .when(
                                        focused_control
                                            == Some(SettingsModalControl::NavAppearance),
                                        |el| el.border_1().border_color(rgba(t.accent)),
                                    )
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(7.))
                                    .cursor_pointer()
                                    .on_hover(move |hovered, _, cx| {
                                        let _ = root_app_h.update(cx, |r, cx| {
                                            r.animate_fade(
                                                "settings-nav-app",
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    })
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = root_app_c.update(cx, |r, cx| {
                                            r.set_settings_tab(SettingsTab::Appearance, cx);
                                        });
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        svg()
                                            .data(APPEARANCE_SVG)
                                            .w(rem(15.))
                                            .h(rem(15.))
                                            .flex_shrink_0()
                                            .text_color(rgba(if is_app {
                                                t.text_primary
                                            } else {
                                                t.text_muted
                                            })),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_UI)
                                            .font_weight(FontWeight::NORMAL)
                                            .text_size(rem(13.))
                                            .text_color(rgba(if is_app {
                                                t.text_primary
                                            } else {
                                                t.text_secondary
                                            }))
                                            .child("Appearance"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("settings-nav-dictionary")
                                    .h(rem(26.))
                                    .px(rem(6.))
                                    .rounded(rem(12.))
                                    .bg(rgba(if is_dict {
                                        t.bg_active
                                    } else {
                                        with_alpha(t.bg_active, dict_hov * 0.65)
                                    }))
                                    .when(
                                        focused_control
                                            == Some(SettingsModalControl::NavDictionary),
                                        |el| el.border_1().border_color(rgba(t.accent)),
                                    )
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(7.))
                                    .cursor_pointer()
                                    .on_hover(move |hovered, _, cx| {
                                        let _ = root_dict_h.update(cx, |r, cx| {
                                            r.animate_fade(
                                                "settings-nav-dict",
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    })
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = root_dict_c.update(cx, |r, cx| {
                                            r.set_settings_tab(SettingsTab::Dictionary, cx);
                                        });
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        svg()
                                            .data(DICTIONARY_SVG)
                                            .w(rem(15.))
                                            .h(rem(15.))
                                            .flex_shrink_0()
                                            .text_color(rgba(if is_dict {
                                                t.text_primary
                                            } else {
                                                t.text_muted
                                            })),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_UI)
                                            .font_weight(FontWeight::NORMAL)
                                            .text_size(rem(13.))
                                            .text_color(rgba(if is_dict {
                                                t.text_primary
                                            } else {
                                                t.text_secondary
                                            }))
                                            .child("Dictionary"),
                                    ),
                            )
                    })
                    // Right content area (vertically scrollable when content exceeds modal bounds)
                    .child(if let Some(panel) = dict_panel {
                        panel
                    } else {
                        div()
                            .id("settings-appearance-scroll")
                            .flex_1()
                            .min_w(px(0.))
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                            .child(
                                div()
                                    .w_full()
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
                                                    .flex_wrap()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(rem(10.))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(rem(140.))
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
                                                                    .flex_1()
                                                                    .min_w(px(0.))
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
                                                            .rounded(rem(8.))
                                                            .when(
                                                                focused_control
                                                                    == Some(SettingsModalControl::ThemeLight),
                                                                |el| {
                                                                    el.border(px(1.5))
                                                                        .border_color(rgba(t.accent))
                                                                },
                                                            )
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
                                                            .rounded(rem(8.))
                                                            .when(
                                                                focused_control
                                                                    == Some(SettingsModalControl::ThemeDark),
                                                                |el| {
                                                                    el.border(px(1.5))
                                                                        .border_color(rgba(t.accent))
                                                                },
                                                            )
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
                                            .flex_wrap()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(10.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(rem(140.))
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
                                                            .flex_1()
                                                            .min_w(px(0.))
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
                                                                .when(
                                                                    focused_control
                                                                        == Some(SettingsModalControl::ScaleReset),
                                                                    |el| {
                                                                        el.bg(rgba(t.accent_bg))
                                                                            .border_1()
                                                                            .border_color(rgba(t.accent))
                                                                    },
                                                                )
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
                                                                    .when(
                                                                        focused_control
                                                                            == Some(SettingsModalControl::ScaleDec),
                                                                        |el| {
                                                                            el.bg(rgba(t.accent_bg))
                                                                                .border_1()
                                                                                .border_color(rgba(t.accent))
                                                                        },
                                                                    )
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
                                                                    .when(
                                                                        focused_control
                                                                            == Some(SettingsModalControl::ScaleInc),
                                                                        |el| {
                                                                            el.bg(rgba(t.accent_bg))
                                                                                .border_1()
                                                                                .border_color(rgba(t.accent))
                                                                        },
                                                                    )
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
                                            .bg(rgba(t.bg_elevated))
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(10.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(rem(140.))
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
                                                            .flex_1()
                                                            .min_w(px(0.))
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
                                                    .border(px(if focused_control
                                                        == Some(SettingsModalControl::HideTabBarToggle)
                                                    {
                                                        2.0
                                                    } else {
                                                        1.0
                                                    }))
                                                    .border_color(rgba(if focused_control
                                                        == Some(SettingsModalControl::HideTabBarToggle)
                                                    {
                                                        if hide_tab_bar {
                                                            t.text_primary
                                                        } else {
                                                            t.accent
                                                        }
                                                    } else {
                                                        lerp_rgb(
                                                            t.border_color,
                                                            t.accent,
                                                            hide_tabs_pos,
                                                        )
                                                    }))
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
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .px(rem(14.))
                                            .child(render_dashed_divider(t.border_color, 4.0, 4.0)),
                                    )
                                    // Row 4: Keep in system tray on close
                                    .child(
                                        div()
                                            .id("settings-row-close-tray")
                                            .px(rem(14.))
                                            .py(rem(12.))
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(10.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(rem(140.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(10.))
                                                    .child(
                                                        div()
                                                            .w(rem(30.))
                                                            .h(rem(30.))
                                                            .rounded(rem(9.))
                                                            .bg(rgba(t.bg_sunken))
                                                            .border_1()
                                                            .border_color(rgba(t.border_subtle))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                svg()
                                                                    .data(TRAY_ICON_SVG)
                                                                    .w(rem(16.))
                                                                    .h(rem(16.))
                                                                    .text_color(rgba(
                                                                        t.text_secondary,
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.))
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
                                                                    .child("Keep in system tray"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(11.5))
                                                                    .line_height(rem(13.))
                                                                    .text_color(rgba(t.text_muted))
                                                                    .child(
                                                                        "Hide to tray when closing window",
                                                                    ),
                                                            ),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id("settings-close-tray-toggle")
                                                    .relative()
                                                    .w(rem(36.))
                                                    .h(rem(20.))
                                                    .rounded(rem(10.))
                                                    .bg(rgba(lerp_rgb(
                                                        t.bg_sunken,
                                                        t.accent,
                                                        close_tray_pos,
                                                    )))
                                                    .border(px(if focused_control
                                                        == Some(SettingsModalControl::CloseToTrayToggle)
                                                    {
                                                        2.0
                                                    } else {
                                                        1.0
                                                    }))
                                                    .border_color(rgba(if focused_control
                                                        == Some(SettingsModalControl::CloseToTrayToggle)
                                                    {
                                                        if close_to_tray {
                                                            t.text_primary
                                                        } else {
                                                            t.accent
                                                        }
                                                    } else {
                                                        lerp_rgb(
                                                            t.border_color,
                                                            t.accent,
                                                            close_tray_pos,
                                                        )
                                                    }))
                                                    .flex_shrink_0()
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            let _ = root_close_tray.update(
                                                                cx,
                                                                |r, cx| {
                                                                    r.set_close_to_tray(
                                                                        !close_to_tray,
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
                                                            .left(rem(
                                                                1.5 + 16.0 * close_tray_pos,
                                                            ))
                                                            .w(rem(15.))
                                                            .h(rem(15.))
                                                            .rounded(rem(7.5))
                                                            .bg(rgba(lerp_rgb(
                                                                t.text_muted,
                                                                0xffffffff,
                                                                close_tray_pos,
                                                            ))),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .px(rem(14.))
                                            .child(render_dashed_divider(t.border_color, 4.0, 4.0)),
                                    )
                                    // Row 5: Reduce motion (System / On / Off)
                                    .child(
                                        div()
                                            .id("settings-row-reduce-motion")
                                            .px(rem(14.))
                                            .py(rem(12.))
                                            .rounded_b(rem(15.))
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(10.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(rem(140.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(10.))
                                                    .child(
                                                        div()
                                                            .w(rem(30.))
                                                            .h(rem(30.))
                                                            .rounded(rem(9.))
                                                            .bg(rgba(t.bg_sunken))
                                                            .border_1()
                                                            .border_color(rgba(t.border_subtle))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                svg()
                                                                    .data(REDUCE_MOTION_SVG)
                                                                    .w(rem(16.))
                                                                    .h(rem(16.))
                                                                    .text_color(rgba(
                                                                        t.text_secondary,
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.))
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
                                                                    .child("Reduce motion"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(11.5))
                                                                    .line_height(rem(13.))
                                                                    .text_color(rgba(t.text_muted))
                                                                    .child(
                                                                        "Disable animations and smooth scrolling.",
                                                                    ),
                                                            ),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .h(rem(28.))
                                                    .p(rem(2.))
                                                    .rounded(rem(9.))
                                                    .bg(rgba(t.bg_canvas))
                                                    .border_1()
                                                    .border_color(rgba(t.border_subtle))
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(2.))
                                                    .children(
                                                        [
                                                            (
                                                                "settings-motion-system",
                                                                "settings-motion-hov-system",
                                                                "System",
                                                                ReduceMotionMode::System,
                                                                SettingsModalControl::ReduceMotionSystem,
                                                                motion_sys_hov,
                                                                root_motion_sys,
                                                                root_motion_sys_h,
                                                            ),
                                                            (
                                                                "settings-motion-on",
                                                                "settings-motion-hov-on",
                                                                "On",
                                                                ReduceMotionMode::On,
                                                                SettingsModalControl::ReduceMotionOn,
                                                                motion_on_hov,
                                                                root_motion_on,
                                                                root_motion_on_h,
                                                            ),
                                                            (
                                                                "settings-motion-off",
                                                                "settings-motion-hov-off",
                                                                "Off",
                                                                ReduceMotionMode::Off,
                                                                SettingsModalControl::ReduceMotionOff,
                                                                motion_off_hov,
                                                                root_motion_off,
                                                                root_motion_off_h,
                                                            ),
                                                        ]
                                                        .into_iter()
                                                        .map(
                                                            |(
                                                                id,
                                                                hov_key,
                                                                label,
                                                                opt_mode,
                                                                ctrl,
                                                                hov,
                                                                root_click,
                                                                root_hov,
                                                            )| {
                                                                let selected =
                                                                    reduce_motion_mode == opt_mode;
                                                                let is_focused =
                                                                    focused_control == Some(ctrl);
                                                                div()
                                                                    .id(id)
                                                                    .h_full()
                                                                    .px(rem(9.))
                                                                    .rounded(rem(7.))
                                                                    .bg(rgba(if selected {
                                                                        t.bg_elevated
                                                                    } else {
                                                                        with_alpha(
                                                                            t.bg_hover,
                                                                            hov * 0.7,
                                                                        )
                                                                    }))
                                                                    .when(selected, |el| {
                                                                        el.shadow(vec![t.shadow_sm()])
                                                                    })
                                                                    .when(is_focused, |el| {
                                                                        el.border(px(1.5))
                                                                            .border_color(rgba(
                                                                                t.accent,
                                                                            ))
                                                                    })
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .cursor_pointer()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(if selected {
                                                                        FontWeight::MEDIUM
                                                                    } else {
                                                                        FontWeight::NORMAL
                                                                    })
                                                                    .text_size(rem(12.))
                                                                    .text_color(rgba(if selected {
                                                                        t.text_primary
                                                                    } else {
                                                                        lerp_rgb(
                                                                            t.text_muted,
                                                                            t.text_secondary,
                                                                            hov,
                                                                        )
                                                                    }))
                                                                    .on_hover(
                                                                        move |hovered, _, cx| {
                                                                            let _ = root_hov.update(
                                                                                cx,
                                                                                |r, cx| {
                                                                                    r.animate_fade(
                                                                                        hov_key,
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
                                                                            let _ =
                                                                                root_click.update(
                                                                                    cx,
                                                                                    |r, cx| {
                                                                                        r.set_reduce_motion_mode(
                                                                                            opt_mode,
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                );
                                                                            cx.stop_propagation();
                                                                        },
                                                                    )
                                                                    .child(label)
                                                            },
                                                        ),
                                                    ),
                                            ),
                                    ),
                            ),
                        )
                        .into_any_element()
                    }),
            ),
    )
    .with_priority(1060)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_dictionary_tab(
    t: &Theme,
    root: WeakEntity<RootView>,
    dictionary: &[DictionaryEntry],
    dict_scroll: &ScrollHandle,
    dict_term: &TextFieldState,
    dict_hint: &TextFieldState,
    dict_aliases: &TextFieldState,
    dict_focus: DictField,
    caret_visible: bool,
    focused_control: Option<SettingsModalControl>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let can_add = !dict_term.as_str().trim().is_empty();
    let add_hov = fades.get("settings-dict-add").copied().unwrap_or(0.0);

    let render_input = |id: &'static str,
                        field: DictField,
                        state: &TextFieldState,
                        placeholder: &'static str|
     -> AnyElement {
        let ctrl_focused = match field {
            DictField::Term => focused_control == Some(SettingsModalControl::DictTermInput),
            DictField::Hint => focused_control == Some(SettingsModalControl::DictHintInput),
            DictField::Aliases => focused_control == Some(SettingsModalControl::DictAliasesInput),
        };
        let focused = if focused_control.is_some() {
            ctrl_focused
        } else {
            dict_focus == field
        };
        let root_d = root.clone();
        let root_m = root.clone();
        div()
            .id(id)
            .flex_1()
            .min_w(px(0.))
            .h(rem(30.))
            .px(rem(9.))
            .rounded(rem(9.))
            .bg(rgba(t_copy.bg_sunken))
            .border(px(if ctrl_focused { 1.5 } else { 1.0 }))
            .border_color(rgba(if ctrl_focused {
                t_copy.accent
            } else {
                t_copy.border_color
            }))
            .flex()
            .flex_row()
            .items_center()
            .child(render_text_field_content(
                format!("{id}-inner"),
                &t_copy,
                state,
                placeholder,
                12.5,
                focused,
                caret_visible,
                move |x, clicks, shift, window, cx| {
                    let _ = root_d.update(cx, |r, cx| {
                        r.dict_field_mouse_down(field, x, clicks, shift, window, cx);
                    });
                },
                move |x, window, cx| {
                    let _ = root_m.update(cx, |r, cx| {
                        r.dict_field_mouse_move(field, x, window, cx);
                    });
                },
            ))
            .into_any_element()
    };

    let root_add_h = root.clone();
    let root_add_c = root.clone();
    let root_term_d = root.clone();
    let root_term_m = root.clone();

    div()
        .id("settings-dict-panel-scroll")
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.))
        .overflow_y_scroll()
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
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
                .child("Dictionary"),
        )
        // Add-term elevated card
        .child(
            div()
                .w_full()
                .p(rem(10.))
                .rounded(rem(16.))
                .bg(rgba(t.bg_elevated))
                .border_1()
                .border_color(rgba(t.border_color))
                .flex()
                .flex_col()
                .gap(rem(6.))
                // Row 1: Term input with nested up-arrow submit button inside on the right
                .child(
                    div()
                        .id("dict-input-term")
                        .w_full()
                        .h(rem(32.))
                        .pl(rem(9.))
                        .pr(rem(3.5))
                        .rounded(rem(9.))
                        .bg(rgba(t.bg_sunken))
                        .border(px(if focused_control
                            == Some(SettingsModalControl::DictTermInput)
                        {
                            1.5
                        } else {
                            1.0
                        }))
                        .border_color(rgba(if focused_control
                            == Some(SettingsModalControl::DictTermInput)
                        {
                            t.accent
                        } else {
                            t.border_color
                        }))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(6.))
                        .child(render_text_field_content(
                            "dict-input-term-inner",
                            t,
                            dict_term,
                            "Term",
                            12.5,
                            if focused_control.is_some() {
                                focused_control == Some(SettingsModalControl::DictTermInput)
                            } else {
                                dict_focus == DictField::Term
                            },
                            caret_visible,
                            move |x, clicks, shift, window, cx| {
                                let _ = root_term_d.update(cx, |r, cx| {
                                    r.dict_field_mouse_down(
                                        DictField::Term,
                                        x,
                                        clicks,
                                        shift,
                                        window,
                                        cx,
                                    );
                                });
                            },
                            move |x, window, cx| {
                                let _ = root_term_m.update(cx, |r, cx| {
                                    r.dict_field_mouse_move(DictField::Term, x, window, cx);
                                });
                            },
                        ))
                        .child(
                            div()
                                .id("settings-dict-add-btn")
                                .w(rem(23.))
                                .h(rem(23.))
                                .rounded(rem(5.5))
                                .bg(rgba(if can_add {
                                    lerp_rgb(t.accent, t.bg_elevated, add_hov * 0.14)
                                } else {
                                    t.bg_active
                                }))
                                .when(
                                    focused_control == Some(SettingsModalControl::DictAddButton),
                                    |el| {
                                        el.border(px(1.5)).border_color(rgba(if can_add {
                                            t.text_primary
                                        } else {
                                            t.accent
                                        }))
                                    },
                                )
                                .flex_shrink_0()
                                .when(can_add, |el| el.cursor_pointer())
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_hover(move |hovered, _, cx| {
                                    let _ = root_add_h.update(cx, |r, cx| {
                                        r.animate_fade(
                                            "settings-dict-add",
                                            if *hovered { 1.0 } else { 0.0 },
                                            cx,
                                        );
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    if can_add {
                                        let _ = root_add_c
                                            .update(cx, |r, cx| r.submit_dictionary_entry(cx));
                                    }
                                    cx.stop_propagation();
                                })
                                .child(
                                    svg()
                                        .data(ARROW_UP_SVG)
                                        .w(rem(13.5))
                                        .h(rem(13.5))
                                        .text_color(rgba(if can_add {
                                            t.bg_elevated
                                        } else {
                                            t.text_muted
                                        })),
                                ),
                        ),
                )
                // Row 2: Optional context hint + optional comma-separated "sounds like" aliases
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(rem(6.))
                        .child(div().flex_1().min_w(rem(130.)).child(render_input(
                            "dict-input-hint",
                            DictField::Hint,
                            dict_hint,
                            "Context hint (optional)",
                        )))
                        .child(div().flex_1().min_w(rem(130.)).child(render_input(
                            "dict-input-aliases",
                            DictField::Aliases,
                            dict_aliases,
                            "Sounds like (comma-separated)",
                        ))),
                ),
        )
        // Saved terms list card
        .child(
            div()
                .id("settings-dict-list")
                .track_scroll(dict_scroll)
                .flex_1()
                .min_h(rem(120.))
                .w_full()
                .rounded(rem(16.))
                .bg(rgba(t.bg_elevated))
                .border_1()
                .border_color(rgba(t.border_color))
                .overflow_y_scroll()
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .child(
                    smooth_scroll_wrapper(
                        SmoothScrollId::SettingsDictList,
                        dict_scroll.clone(),
                        root.clone(),
                    )
                    .flex()
                    .flex_col()
                    .child(if dictionary.is_empty() {
                    div()
                        .p(rem(16.))
                        .flex()
                        .flex_col()
                        .gap(rem(4.))
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(rem(13.))
                                .text_color(rgba(t.text_secondary))
                                .child("No custom terms yet"),
                        )
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .text_size(rem(12.))
                                .line_height(rem(17.))
                                .text_color(rgba(t.text_muted))
                                .child(
                                    "Add names, acronyms, or jargon above. Komma phonetically fixes mishearings in live transcripts and passes your vocabulary into Enhanced Notes.",
                                ),
                        )
                        .into_any_element()
                } else {
                    let mut col = div().w_full().flex().flex_col();
                    for (i, entry) in dictionary.iter().enumerate() {
                        if i > 0 {
                            col = col.child(
                                div()
                                    .w_full()
                                    .px(rem(14.))
                                    .child(render_dashed_divider(t.border_color, 4.0, 4.0)),
                            );
                        }
                        let eid = entry.id;
                        let del_key = format!("dict-del-{eid}");
                        let del_hov = fades.get(&del_key).copied().unwrap_or(0.0);
                        let root_dh = root.clone();
                        let root_dc = root.clone();
                        let has_hint = !entry.hint.trim().is_empty();
                        let has_aliases = !entry.aliases.trim().is_empty();
                        col = col.child(
                            div()
                                .id(format!("dict-row-{eid}"))
                                .w_full()
                                .px(rem(14.))
                                .py(rem(9.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(rem(8.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(rem(6.))
                                                .child(
                                                    div()
                                                        .font_family(FONT_UI)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(rem(13.))
                                                        .text_color(rgba(t_copy.text_primary))
                                                        .child(entry.term.clone()),
                                                )
                                                .when(has_hint, |el| {
                                                    el.child(
                                                        div()
                                                            .px(rem(6.))
                                                            .py(px(1.))
                                                            .rounded(rem(5.))
                                                            .bg(rgba(t_copy.bg_sunken))
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(11.))
                                                            .text_color(rgba(t_copy.text_muted))
                                                            .child(entry.hint.clone()),
                                                    )
                                                }),
                                        )
                                        .when(has_aliases, |el| {
                                            el.child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(11.5))
                                                    .text_color(rgba(t_copy.text_muted))
                                                    .child(format!(
                                                        "Sounds like: {}",
                                                        entry.aliases
                                                    )),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .id(format!("dict-del-btn-{eid}"))
                                        .w(rem(24.))
                                        .h(rem(24.))
                                        .rounded(rem(6.))
                                        .bg(rgba(if focused_control
                                            == Some(SettingsModalControl::DictDeleteEntry(eid))
                                        {
                                            t_copy.accent_bg
                                        } else {
                                            with_alpha(t_copy.bg_hover, del_hov)
                                        }))
                                        .when(
                                            focused_control
                                                == Some(SettingsModalControl::DictDeleteEntry(eid)),
                                            |el| el.border_1().border_color(rgba(t_copy.accent)),
                                        )
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_dh.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    &del_key,
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_dc.update(cx, |r, cx| {
                                                r.open_delete_dictionary_entry_modal(eid, cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_TRASH)
                                                .w(rem(14.))
                                                .h(rem(14.))
                                                .text_color(rgba(lerp_rgb(
                                                    t_copy.text_muted,
                                                    t_copy.error,
                                                    del_hov,
                                                ))),
                                        ),
                                ),
                        );
                    }
                    col.into_any_element()
                }),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_scale_steps_span_85_to_200_percent_monotonically() {
        assert_eq!(UI_SCALE_MIN, 0.85);
        assert_eq!(UI_SCALE_MAX, 2.00);
        assert!(UI_SCALE_STEPS.contains(&1.00));
        assert!(UI_SCALE_STEPS.contains(&1.50));
        assert!(UI_SCALE_STEPS.contains(&2.00));
        for pair in UI_SCALE_STEPS.windows(2) {
            assert!(
                pair[0] < pair[1],
                "UI_SCALE_STEPS must be strictly increasing: {:?}",
                pair
            );
        }
    }

    #[test]
    fn clamp_ui_scale_preserves_values_up_to_200_percent() {
        assert_eq!(clamp_ui_scale(0.50), 0.85);
        assert_eq!(clamp_ui_scale(0.85), 0.85);
        assert_eq!(clamp_ui_scale(1.00), 1.00);
        assert_eq!(clamp_ui_scale(1.50), 1.50);
        assert_eq!(clamp_ui_scale(2.00), 2.00);
        assert_eq!(clamp_ui_scale(2.50), 2.00);
    }
}

