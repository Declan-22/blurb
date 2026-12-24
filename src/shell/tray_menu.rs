//! Custom GPUI floating popup menu for the Windows System Tray right-click.
//! Styled cleanly with Komma's active Light/Dark theme, crisp custom SVGs, exact
//! pixel-tight vertical padding, and instant click-anywhere-outside dismissal.

#[cfg(target_os = "windows")]
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Bounds, Context, FocusHandle, FontWeight, KeyDownEvent, MouseButton, Render,
    WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, div, point, prelude::*, px, rgba, size, svg,
};

use super::render_dashed_divider;
use super::root::RootView;
use crate::icons::ICON_STOP;
use crate::theme::{FONT_UI, WEIGHT_MEDIUM, lerp_rgb, rem, with_alpha};
use crate::tray::TrayCommand;

const ICON_TRAY_NEW_RECORD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M13 3h-2C7.229 3 5.343 3 4.172 4.172S3 7.229 3 11v2.5c0 3.288 0 4.931.908 6.038a4 4 0 0 0 .554.554C5.57 21 7.212 21 10.5 21h2c1.396 0 2.093 0 2.661-.172a4 4 0 0 0 2.667-2.667C18 17.593 18 16.896 18 15.5m0-13v4M17 3v3a1 1 0 1 0 2 0V3a1 1 0 1 0-2 0" />
		<path d="M18 10v2m0-2c1.864 0 3.556-1.275 4-3m-4 3c-1.864 0-3.556-1.275-4-3M7 17h7m-7-4h4" />
	</g>
</svg>"#;

const ICON_TRAY_NEW_NOTE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M15.5 2v3m-9-3v3M11 2v3m8 8v-2.5c0-3.3 0-4.95-1.025-5.975S15.3 3.5 12 3.5h-2c-3.3 0-4.95 0-5.975 1.025S3 7.2 3 10.5V15c0 3.3 0 4.95 1.025 5.975S6.7 22 10 22h3m-6-7h4m-4-4h8m6 8h-3m0 0h-3m3 0v3m0-3v-3" />
</svg>"#;

const ICON_TRAY_OPEN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M3.496 9h17M18.25 5.813V6m.25 0a.25.25 0 1 1-.5 0a.25.25 0 0 1 .5 0m-3.25-.187V6m.25 0a.25.25 0 1 1-.5 0a.25.25 0 0 1 .5 0m-3.25-.187V6m.25 0a.25.25 0 1 1-.5 0a.25.25 0 0 1 .5 0" />
		<path d="M3 12c0-4.243 0-6.364 1.318-7.682S7.758 3 12 3s6.364 0 7.682 1.318S21 7.758 21 12s0 6.364-1.318 7.682S16.242 21 12 21s-6.364 0-7.682-1.318S3 16.242 3 12" />
	</g>
</svg>"#;

const ICON_TRAY_SETTINGS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-width="1.5">
		<path d="M3.956 10.583L3.033 9.07a1.5 1.5 0 0 1-.016-1.538l.618-1.062a1.5 1.5 0 0 1 1.327-.744l1.73.035a1.07 1.07 0 0 0 .651-.214Q8.023 5.05 8.8 4.7c.212-.094.392-.25.505-.452l.815-1.47a1.5 1.5 0 0 1 1.311-.771h1.263a1.5 1.5 0 0 1 1.31.772l.816 1.469c.113.203.293.358.505.452a8 8 0 0 1 1.457.847c.19.14.417.22.652.214l1.73-.035a1.5 1.5 0 0 1 1.326.744l.619 1.062a1.5 1.5 0 0 1-.017 1.538l-.923 1.512c-.12.197-.167.43-.146.66a8.3 8.3 0 0 1 0 1.529c-.021.23.025.463.146.66l.923 1.513a1.5 1.5 0 0 1 .016 1.537l-.618 1.062a1.5 1.5 0 0 1-1.327.745l-1.73-.036a1.07 1.07 0 0 0-.651.214a8 8 0 0 1-1.457.847c-.212.095-.392.25-.505.453l-.815 1.469a1.5 1.5 0 0 1-1.311.772H11.43a1.5 1.5 0 0 1-1.31-.772l-.816-1.47a1.07 1.07 0 0 0-.505-.452a8 8 0 0 1-1.457-.847a1.07 1.07 0 0 0-.652-.214l-1.73.036a1.5 1.5 0 0 1-1.326-.745l-.618-1.062a1.5 1.5 0 0 1 .016-1.537l.923-1.512c.121-.198.167-.431.146-.662a8.3 8.3 0 0 1 0-1.527a1.07 1.07 0 0 0-.146-.661Z" />
		<circle cx="12.063" cy="12.008" r="3.5" />
	</g>
</svg>"#;

const ICON_TRAY_QUIT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5">
		<path d="M15.5 18.5c0 .464 0 .697-.026.892a3 3 0 0 1-2.582 2.582C12.697 22 12.464 22 12 22H8.5c-2.828 0-4.243 0-5.121-.879C2.5 20.243 2.5 18.828 2.5 16V8c0-2.828 0-4.243.879-5.121C4.257 2 5.672 2 8.5 2H12c.464 0 .697 0 .892.026a3 3 0 0 1 2.582 2.582c.026.195.026.428.026.892" />
		<path d="m3.5 3l3.789 1.894c.832.538 1.249.807 1.48 1.29C9 6.669 9 7.27 9 8.473v6.387c0 1.048 0 1.572-.183 2.014s-.52.733-1.195 1.314L3.5 21m17.713-9H13.5m5.133-3c.972.76 2.868 2.329 2.868 3c0 .673-1.896 2.242-2.868 3.002" />
	</g>
</svg>"#;

pub const TRAY_MENU_W: f32 = 196.0;
const TRAY_ROW_H: f32 = 28.0;

pub struct TrayMenuView {
    focus: FocusHandle,
    root: WeakEntity<RootView>,
    is_recording: bool,
    recording_title: String,
    hovered_idx: Option<usize>,
    #[cfg(target_os = "windows")]
    _outside_click_task: Option<gpui::Task<()>>,
}

impl TrayMenuView {
    pub fn open(
        root: WeakEntity<RootView>,
        is_recording: bool,
        recording_title: String,
        cursor_x: i32,
        cursor_y: i32,
        cx: &mut gpui::App,
    ) -> Option<WindowHandle<Self>> {
        // Exact pixel-tight heights so top and bottom padding (4px) are 100% equal:
        // Idle: 5 rows (140) + 2 dividers (10) + 6 gaps (12) + pad top/bottom (8) = 170px
        // Recording: status (24) + 3 rows (84) + 1 divider (5) + 4 gaps (8) + pad (8) = 129px
        let menu_h: f32 = if is_recording { 129.0 } else { 170.0 };
        let displays = cx.displays();
        let display = displays
            .into_iter()
            .find(|d| {
                let b = d.bounds();
                let x = cursor_x as f32;
                let y = cursor_y as f32;
                x >= b.origin.x.as_f32()
                    && x <= (b.origin.x + b.size.width).as_f32()
                    && y >= b.origin.y.as_f32()
                    && y <= (b.origin.y + b.size.height).as_f32()
            })
            .or_else(|| cx.primary_display());

        let (x, y) = if let Some(d) = display {
            let b = d.bounds();
            let min_x = b.origin.x.as_f32() + 8.0;
            let max_x = (b.origin.x + b.size.width).as_f32() - TRAY_MENU_W - 8.0;
            let min_y = b.origin.y.as_f32() + 8.0;
            let max_y = (b.origin.y + b.size.height).as_f32() - menu_h - 8.0;
            let target_x = (cursor_x as f32 - TRAY_MENU_W + 16.0).clamp(min_x, max_x.max(min_x));
            let target_y = (cursor_y as f32 - menu_h - 8.0).clamp(min_y, max_y.max(min_y));
            (target_x, target_y)
        } else {
            (
                (cursor_x as f32 - TRAY_MENU_W).max(8.0),
                (cursor_y as f32 - menu_h - 8.0).max(8.0),
            )
        };

        let bounds = Bounds::new(point(px(x), px(y)), size(px(TRAY_MENU_W), px(menu_h)));

        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: None,
                    focus: true,
                    show: true,
                    kind: WindowKind::PopUp,
                    is_movable: false,
                    is_resizable: false,
                    is_minimizable: false,
                    window_background: WindowBackgroundAppearance::Opaque,
                    ..Default::default()
                },
                move |window, cx| {
                    cx.new(|cx| {
                        let focus = cx.focus_handle();
                        window.focus(&focus, cx);
                        // 1. Auto-close on window deactivation
                        cx.observe_window_activation(window, |_this, window, _cx| {
                            if !window.is_window_active() {
                                window.remove_window();
                            }
                        })
                        .detach();
                        // 2. Global outside left/right click watcher (catches taskbar & desktop clicks immediately).
                        // Owned by `TrayMenuView` so closing or replacing the popup cancels the timer automatically.
                        #[cfg(target_os = "windows")]
                        let _outside_click_task = {
                            let opened_at = Instant::now();
                            Some(cx.spawn_in(window, async move |_this, cx| {
                                loop {
                                    cx.background_executor()
                                        .timer(Duration::from_millis(25))
                                        .await;
                                    if opened_at.elapsed() < Duration::from_millis(140) {
                                        continue;
                                    }
                                    if crate::tray::is_mouse_down_outside_rect(
                                        x,
                                        y,
                                        TRAY_MENU_W,
                                        menu_h,
                                    ) {
                                        let _ = cx.update(|window, _| {
                                            window.remove_window();
                                        });
                                        break;
                                    }
                                }
                            }))
                        };

                        Self {
                            focus,
                            root: root.clone(),
                            is_recording,
                            recording_title: recording_title.clone(),
                            hovered_idx: None,
                            #[cfg(target_os = "windows")]
                            _outside_click_task,
                        }
                    })
                },
            )
            .ok()?;

        Some(handle)
    }

    fn dispatch(&mut self, cmd: TrayCommand, window: &mut Window, cx: &mut Context<Self>) {
        window.remove_window();
        match cmd {
            TrayCommand::ShowWindow | TrayCommand::NewNote | TrayCommand::OpenSettings => {
                crate::tray::show_main_window();
            }
            _ => {}
        }
        let _ = self.root.update(cx, |root, cx| {
            root.handle_tray_command(cmd, cx);
        });
    }
}

impl Render for TrayMenuView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *crate::theme::active(cx);

        let make_row = |idx: usize,
                        icon: &'static [u8],
                        icon_col: u32,
                        label: &'static str,
                        danger: bool,
                        cmd: TrayCommand,
                        hovered_idx: Option<usize>,
                        cx: &mut Context<Self>|
         -> AnyElement {
            let is_hov = hovered_idx == Some(idx);
            let fg = if danger && is_hov {
                t.error
            } else {
                t.text_primary
            };
            let ic = if danger && is_hov {
                t.error
            } else {
                icon_col
            };
            div()
                .id(format!("tray-menu-row-{idx}"))
                .w_full()
                .h(rem(TRAY_ROW_H))
                .px(rem(8.))
                .rounded(rem(6.))
                .bg(rgba(if is_hov {
                    t.popup_item_hover()
                } else {
                    0x00000000
                }))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(8.))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    this.hovered_idx = if *hovered { Some(idx) } else { None };
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.dispatch(cmd.clone(), window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    svg()
                        .data(icon)
                        .w(rem(14.5))
                        .h(rem(14.5))
                        .flex_shrink_0()
                        .text_color(rgba(ic)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(FONT_UI)
                        .font_weight(WEIGHT_MEDIUM)
                        .text_size(rem(12.5))
                        .text_color(rgba(fg))
                        .child(label),
                )
                .into_any_element()
        };

        let hovered = self.hovered_idx;
        let rec_title = if self.recording_title.trim().is_empty() {
            "Untitled meeting".to_string()
        } else {
            self.recording_title.clone()
        };

        // No redundant inner border/radius — Windows 11 DWM frames `WindowKind::PopUp` cleanly
        // with its native rounded corners & shadow so there's zero double-border artifact.
        let mut panel = div()
            .id("komma-tray-popup")
            .track_focus(&self.focus)
            .size_full()
            .p(rem(4.))
            .bg(rgba(t.bg_canvas))
            .flex()
            .flex_col()
            .gap(rem(2.))
            .on_key_down(cx.listener(|_this, ev: &KeyDownEvent, window, _cx| {
                if ev.keystroke.key == "escape" {
                    window.remove_window();
                }
            }));

        if self.is_recording {
            panel = panel
                .child(
                    div()
                        .w_full()
                        .h(rem(24.))
                        .px(rem(8.))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(7.))
                        .child(
                            div()
                                .w(rem(7.))
                                .h(rem(7.))
                                .rounded(rem(4.))
                                .flex_shrink_0()
                                .bg(rgba(t.error)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .font_family(FONT_UI)
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(rem(12.))
                                .text_color(rgba(t.text_muted))
                                .child(format!("Recording · {rec_title}")),
                        ),
                )
                .child(make_row(
                    0,
                    ICON_STOP,
                    t.error,
                    "Stop Recording",
                    false,
                    TrayCommand::StopRecording,
                    hovered,
                    cx,
                ))
                .child(render_dashed_divider(t.border_color, 4.0, 2.0))
                .child(make_row(
                    1,
                    ICON_TRAY_OPEN,
                    t.text_secondary,
                    "Open Komma",
                    false,
                    TrayCommand::ShowWindow,
                    hovered,
                    cx,
                ))
                .child(make_row(
                    2,
                    ICON_TRAY_QUIT,
                    lerp_rgb(
                        t.text_secondary,
                        t.error,
                        if hovered == Some(2) { 1.0 } else { 0.0 },
                    ),
                    "Quit Komma",
                    true,
                    TrayCommand::Quit,
                    hovered,
                    cx,
                ));
        } else {
            panel = panel
                .child(make_row(
                    0,
                    ICON_TRAY_NEW_RECORD,
                    t.text_secondary,
                    "New Note & Record",
                    false,
                    TrayCommand::NewNoteAndRecord,
                    hovered,
                    cx,
                ))
                .child(make_row(
                    1,
                    ICON_TRAY_NEW_NOTE,
                    t.text_secondary,
                    "New Note",
                    false,
                    TrayCommand::NewNote,
                    hovered,
                    cx,
                ))
                .child(render_dashed_divider(t.border_color, 4.0, 2.0))
                .child(make_row(
                    2,
                    ICON_TRAY_SETTINGS,
                    t.text_secondary,
                    "Settings",
                    false,
                    TrayCommand::OpenSettings,
                    hovered,
                    cx,
                ))
                .child(render_dashed_divider(
                    with_alpha(t.border_color, 0.8),
                    4.0,
                    2.0,
                ))
                .child(make_row(
                    3,
                    ICON_TRAY_OPEN,
                    t.text_secondary,
                    "Open Komma",
                    false,
                    TrayCommand::ShowWindow,
                    hovered,
                    cx,
                ))
                .child(make_row(
                    4,
                    ICON_TRAY_QUIT,
                    lerp_rgb(
                        t.text_secondary,
                        t.error,
                        if hovered == Some(4) { 1.0 } else { 0.0 },
                    ),
                    "Quit Komma",
                    true,
                    TrayCommand::Quit,
                    hovered,
                    cx,
                ));
        }

        panel
    }
}
