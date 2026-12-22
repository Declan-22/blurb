//! Compact Settings modal styled identically to the Models page sections
//! (rounded elevated cards + dashed dividers) with Theme and UI Scale controls.

use std::collections::HashMap;

use gpui::{
    AnyElement, FontWeight, MouseButton, WeakEntity, deferred, div, prelude::*, px, rgba, svg,
};

use super::render_dashed_divider;
use super::root::RootView;
use crate::theme::{FONT_MONO, FONT_SERIF, FONT_UI, Theme, ThemeMode, lerp_rgb, rem, with_alpha};

pub const UI_SCALE_STEPS: &[f32] = &[0.85, 0.90, 0.95, 1.00, 1.05, 1.10, 1.15, 1.25];

const CLOSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="m18 6l-12 12M6 6l12 12" />
</svg>"#;

const SUN_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<circle cx="12" cy="12" r="4" fill="none" stroke="currentColor" stroke-width="1.8" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.8" d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32l1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32l1.41-1.41" />
</svg>"#;

const MOON_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79Z" />
</svg>"#;

const SCALE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7" />
</svg>"#;

pub fn render_settings_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    mode: ThemeMode,
    ui_scale: f32,
    progress: f32,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let p = progress.clamp(0.0, 1.0);
    let is_dark = mode == ThemeMode::Dark;
    let scale_pct = (ui_scale * 100.0).round() as i32;
    let can_dec = ui_scale > UI_SCALE_STEPS[0] + 0.005;
    let can_inc = ui_scale < UI_SCALE_STEPS[UI_SCALE_STEPS.len() - 1] - 0.005;
    let is_default_scale = (ui_scale - 1.0).abs() < 0.005;

    let close_hov = fades.get("settings-close").copied().unwrap_or(0.0);
    let row_theme_hov = fades.get("settings-row-theme").copied().unwrap_or(0.0);
    let row_scale_hov = fades.get("settings-row-scale").copied().unwrap_or(0.0);
    let dec_hov = fades.get("settings-scale-dec").copied().unwrap_or(0.0);
    let inc_hov = fades.get("settings-scale-inc").copied().unwrap_or(0.0);
    let reset_hov = fades.get("settings-scale-reset").copied().unwrap_or(0.0);

    let root_bg = root.clone();
    let root_close = root.clone();
    let root_close_h = root.clone();
    let root_row_t = root.clone();
    let root_row_s = root.clone();
    let root_light = root.clone();
    let root_dark = root.clone();
    let root_dec = root.clone();
    let root_dec_h = root.clone();
    let root_inc = root.clone();
    let root_inc_h = root.clone();
    let root_reset = root.clone();
    let root_reset_h = root.clone();

    let theme_row_bg = lerp_rgb(t.bg_elevated, t.bg_canvas, row_theme_hov);
    let scale_row_bg = lerp_rgb(t.bg_elevated, t.bg_canvas, row_scale_hov);
    let theme_badge_bg = lerp_rgb(t.bg_canvas, t.bg_hover, row_theme_hov);
    let scale_badge_bg = lerp_rgb(t.bg_canvas, t.bg_hover, row_scale_hov);

    deferred(
        div()
            .id("settings-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(with_alpha(0x000000ff, 0.34 * p)))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let _ = root_bg.update(cx, |r, cx| r.close_settings(cx));
                cx.stop_propagation();
            })
            .child(
                div()
                    .id("settings-modal-card")
                    .w(rem(480.))
                    .rounded(rem(22.))
                    .bg(rgba(t.bg_canvas))
                    .border_1()
                    .border_color(rgba(t.border_color))
                    .opacity(p)
                    .p(rem(20.))
                    .flex()
                    .flex_col()
                    .gap(rem(16.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    // Header
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(FONT_SERIF)
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(rem(22.))
                                    .line_height(rem(26.))
                                    .text_color(rgba(t.text_primary))
                                    .child("Settings"),
                            )
                            .child(
                                div()
                                    .id("settings-close")
                                    .w(rem(28.))
                                    .h(rem(28.))
                                    .rounded(rem(8.))
                                    .bg(rgba(with_alpha(t.bg_hover, close_hov)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_hover(move |hovered, _, cx| {
                                        let _ = root_close_h.update(cx, |r, cx| {
                                            r.animate_fade(
                                                "settings-close",
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    })
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ =
                                            root_close.update(cx, |r, cx| r.close_settings(cx));
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        svg()
                                            .data(CLOSE_SVG)
                                            .w(rem(15.))
                                            .h(rem(15.))
                                            .text_color(rgba(lerp_rgb(
                                                t.text_muted,
                                                t.text_primary,
                                                close_hov,
                                            ))),
                                    ),
                            ),
                    )
                    // Appearance Section (styled identically to Models page sections)
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(rem(8.))
                            .child(
                                div()
                                    .pl(rem(14.))
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::NORMAL)
                                    .text_size(rem(13.5))
                                    .text_color(rgba(t.text_muted))
                                    .child("Appearance"),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .rounded(rem(18.))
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
                                            .px(rem(16.))
                                            .py(rem(13.))
                                            .rounded_t(rem(17.))
                                            .bg(rgba(theme_row_bg))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(12.))
                                            .on_hover(move |hovered, _, cx| {
                                                let _ = root_row_t.update(cx, |r, cx| {
                                                    r.animate_fade(
                                                        "settings-row-theme",
                                                        if *hovered { 1.0 } else { 0.0 },
                                                        cx,
                                                    );
                                                });
                                            })
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(12.))
                                                    .child(
                                                        div()
                                                            .w(rem(30.))
                                                            .h(rem(30.))
                                                            .rounded(rem(8.))
                                                            .bg(rgba(theme_badge_bg))
                                                            .border_1()
                                                            .border_color(rgba(t.border_subtle))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                svg()
                                                                    .data(if is_dark {
                                                                        MOON_SVG
                                                                    } else {
                                                                        SUN_SVG
                                                                    })
                                                                    .w(rem(15.))
                                                                    .h(rem(15.))
                                                                    .text_color(rgba(t.accent)),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(rem(1.5))
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(13.5))
                                                                    .text_color(rgba(
                                                                        t.text_primary,
                                                                    ))
                                                                    .child("Theme"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(12.))
                                                                    .text_color(rgba(t.text_muted))
                                                                    .child("Light or dark paper."),
                                                            ),
                                                    ),
                                            )
                                            // Light / Dark segmented control
                                            .child(
                                                div()
                                                    .h(rem(28.))
                                                    .p(px(2.))
                                                    .rounded(rem(8.))
                                                    .bg(rgba(t.bg_canvas))
                                                    .border_1()
                                                    .border_color(rgba(t.border_subtle))
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(2.))
                                                    .child(
                                                        div()
                                                            .id("settings-theme-light")
                                                            .h_full()
                                                            .px(rem(10.))
                                                            .rounded(rem(6.))
                                                            .bg(rgba(if !is_dark {
                                                                t.bg_elevated
                                                            } else {
                                                                0x00000000
                                                            }))
                                                            .flex()
                                                            .items_center()
                                                            .cursor_pointer()
                                                            .font_family(FONT_UI)
                                                            .font_weight(if !is_dark {
                                                                FontWeight::MEDIUM
                                                            } else {
                                                                FontWeight::NORMAL
                                                            })
                                                            .text_size(rem(12.))
                                                            .text_color(rgba(if !is_dark {
                                                                t.text_primary
                                                            } else {
                                                                t.text_muted
                                                            }))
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
                                                            .child("Light"),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("settings-theme-dark")
                                                            .h_full()
                                                            .px(rem(10.))
                                                            .rounded(rem(6.))
                                                            .bg(rgba(if is_dark {
                                                                t.bg_elevated
                                                            } else {
                                                                0x00000000
                                                            }))
                                                            .flex()
                                                            .items_center()
                                                            .cursor_pointer()
                                                            .font_family(FONT_UI)
                                                            .font_weight(if is_dark {
                                                                FontWeight::MEDIUM
                                                            } else {
                                                                FontWeight::NORMAL
                                                            })
                                                            .text_size(rem(12.))
                                                            .text_color(rgba(if is_dark {
                                                                t.text_primary
                                                            } else {
                                                                t.text_muted
                                                            }))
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
                                                            .child("Dark"),
                                                    ),
                                            ),
                                    )
                                    // Dashed divider identical to Models page
                                    .child(render_dashed_divider(t.border_color, 16.0, 0.0))
                                    // Row 2: UI Scale
                                    .child(
                                        div()
                                            .id("settings-row-scale")
                                            .px(rem(16.))
                                            .py(rem(13.))
                                            .rounded_b(rem(17.))
                                            .bg(rgba(scale_row_bg))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(12.))
                                            .on_hover(move |hovered, _, cx| {
                                                let _ = root_row_s.update(cx, |r, cx| {
                                                    r.animate_fade(
                                                        "settings-row-scale",
                                                        if *hovered { 1.0 } else { 0.0 },
                                                        cx,
                                                    );
                                                });
                                            })
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(12.))
                                                    .child(
                                                        div()
                                                            .w(rem(30.))
                                                            .h(rem(30.))
                                                            .rounded(rem(8.))
                                                            .bg(rgba(scale_badge_bg))
                                                            .border_1()
                                                            .border_color(rgba(t.border_subtle))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(
                                                                svg()
                                                                    .data(SCALE_SVG)
                                                                    .w(rem(15.))
                                                                    .h(rem(15.))
                                                                    .text_color(rgba(t.accent)),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(rem(1.5))
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(13.5))
                                                                    .text_color(rgba(
                                                                        t.text_primary,
                                                                    ))
                                                                    .child("UI Scale"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(12.))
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
                                    ),
                            ),
                    ),
            ),
    )
    .with_priority(1060)
    .into_any_element()
}
