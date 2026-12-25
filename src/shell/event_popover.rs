//! Compact Notion-style floating date/time/range popover for inline `@event` blocks.

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime};
use gpui::{
    AnyElement, BoxShadow, FontWeight, MouseButton, Point, WeakEntity, Window, deferred, div,
    prelude::*, px, rgba, svg,
};

use super::calendar_ui::EventModalState;
use super::overlay_manager::EventPopoverControl;
use super::root::RootView;
use crate::events::format_12h;
use crate::theme::{FONT_MONO, FONT_UI, Theme, rem, with_alpha};

const CHEV_L: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="m15 6l-6 6l6 6" />
</svg>"#;

const CHEV_R: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="m9 6l6 6l-6 6" />
</svg>"#;

pub fn render_event_popover(
    t: &Theme,
    root: WeakEntity<RootView>,
    state: &EventModalState,
    focused_control: Option<EventPopoverControl>,
    window: &Window,
) -> AnyElement {
    let today = Local::now().date_naive();
    let month_first = NaiveDate::from_ymd_opt(state.view_year, state.view_month, 1).unwrap_or(today);
    let month_label = month_first.format("%b %Y").to_string();
    // Sunday-first calendar grid (Su Mo Tu We Th Fr Sa) matching reference image
    let first_wd = month_first.weekday().num_days_from_sunday() as i64;
    let grid_start = month_first - Duration::days(first_wd);

    let start_date_str = state.start_date.format("%b %-d, %Y").to_string();
    let end_date_val = state.end_date.unwrap_or(state.start_date);
    let end_date_str = end_date_val.format("%b %-d, %Y").to_string();
    let start_time_str = NaiveTime::from_hms_opt(state.start_hour, state.start_min, 0)
        .map(format_12h)
        .unwrap_or_else(|| "9:00 AM".into());
    let end_time_str = NaiveTime::from_hms_opt(state.end_hour, state.end_min, 0)
        .map(format_12h)
        .unwrap_or_else(|| "10:00 AM".into());

    let show_end_row = state.range_mode || (state.has_time && state.has_end_time);

    // Clamp popover inside the window viewport near the anchored `@date` chip
    let scale = (window.rem_size().as_f32() / 16.0).max(0.5);
    let vp = window.viewport_size();
    let max_w_px = (vp.width.as_f32() - 24.0).max(200.0);
    let max_h_px = (vp.height.as_f32() - 56.0).max(200.0);
    let pop_w = (264.0 * scale).min(max_w_px);
    let pop_h = (if show_end_row { 420.0 } else { 382.0 } * scale).min(max_h_px);
    let (left_px, top_px) = if let Some((ax, ay)) = state.anchor {
        let lx = ax.clamp(12.0, (vp.width.as_f32() - pop_w - 12.0).max(12.0));
        let ty = if ay + pop_h + 12.0 > vp.height.as_f32() {
            (ay - pop_h - 32.0).max(44.0)
        } else {
            ay.max(44.0)
        };
        (lx, ty)
    } else {
        (
            ((vp.width.as_f32() - pop_w) * 0.5).max(12.0),
            ((vp.height.as_f32() - pop_h) * 0.45).max(44.0),
        )
    };

    let root_bg = root.clone();
    let root_now = root.clone();
    let root_prev = root.clone();
    let root_next = root.clone();
    let root_end_tog = root.clone();
    let root_time_tog = root.clone();
    let root_chk_tog = root.clone();
    let root_clear = root.clone();
    let root_st_dec = root.clone();
    let root_st_inc = root.clone();
    let root_et_dec = root.clone();
    let root_et_inc = root.clone();

    deferred(
        div()
            .id("event-popover-catcher")
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                // Click outside saves & closes cleanly (just like Notion)
                let _ = root_bg.update(cx, |r, cx| r.save_event_modal(cx));
                cx.stop_propagation();
            })
            .child(
                div()
                    .id("event-popover-card")
                    .absolute()
                    .left(px(left_px))
                    .top(px(top_px))
                    .w(rem(264.))
                    .max_w(px(max_w_px))
                    .max_h(px(max_h_px))
                    .overflow_y_scroll()
                    .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                    .rounded(rem(12.))
                    .bg(rgba(t.bg_canvas))
                    .border_1()
                    .border_color(rgba(t.border_color))
                    .shadow(vec![BoxShadow {
                        color: rgba(with_alpha(
                            0x000000ff,
                            if t.is_dark() { 0.42 } else { 0.12 },
                        ))
                        .into(),
                        offset: Point {
                            x: px(0.),
                            y: px(6.),
                        },
                        blur_radius: px(20.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                    .p(rem(10.))
                    .flex()
                    .flex_col()
                    .gap(rem(8.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    // Start Date / Time Pill
                    .child(render_date_time_pill(
                        t,
                        "ep-start",
                        &start_date_str,
                        state.has_time.then_some(start_time_str.as_str()),
                        focused_control == Some(EventPopoverControl::StartDatePill),
                        focused_control == Some(EventPopoverControl::StartTimeDec),
                        focused_control == Some(EventPopoverControl::StartTimeInc),
                        root_st_dec,
                        root_st_inc,
                        true,
                    ))
                    // Optional End Date / Time Pill
                    .when(show_end_row, |el| {
                        el.child(render_date_time_pill(
                            t,
                            "ep-end",
                            &end_date_str,
                            (state.has_time && state.has_end_time)
                                .then_some(end_time_str.as_str()),
                            focused_control == Some(EventPopoverControl::EndDatePill),
                            focused_control == Some(EventPopoverControl::EndTimeDec),
                            focused_control == Some(EventPopoverControl::EndTimeInc),
                            root_et_dec,
                            root_et_inc,
                            false,
                        ))
                    })
                    // Month navigation row: "Dec 2026" | "Now" < >
                    .child(
                        div()
                            .w_full()
                            .pt(rem(2.))
                            .px(rem(4.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(13.))
                                    .text_color(rgba(t.text_primary))
                                    .child(month_label),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(4.))
                                    .child(
                                        div()
                                            .id("ep-now")
                                            .px(rem(6.))
                                            .py(rem(2.))
                                            .rounded(rem(5.))
                                            .cursor_pointer()
                                            .when(
                                                focused_control
                                                    == Some(EventPopoverControl::NowButton),
                                                |el| {
                                                    el.bg(rgba(t.accent_bg))
                                                        .border_1()
                                                        .border_color(rgba(t.accent))
                                                },
                                            )
                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                            .font_family(FONT_UI)
                                            .text_size(rem(12.))
                                            .text_color(rgba(t.text_muted))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = root_now.update(cx, |r, cx| {
                                                    if let Some(m) = r.event_modal.as_mut() {
                                                        m.range_mode = false;
                                                        m.pick_date(today);
                                                    }
                                                    cx.notify();
                                                });
                                                cx.stop_propagation();
                                            })
                                            .child("Now"),
                                    )
                                    .child(
                                        div()
                                            .id("ep-prev-m")
                                            .w(rem(22.))
                                            .h(rem(22.))
                                            .rounded(rem(5.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .when(
                                                focused_control
                                                    == Some(EventPopoverControl::PrevMonthButton),
                                                |el| {
                                                    el.bg(rgba(t.accent_bg))
                                                        .border_1()
                                                        .border_color(rgba(t.accent))
                                                },
                                            )
                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = root_prev.update(cx, |r, cx| {
                                                    if let Some(m) = r.event_modal.as_mut() {
                                                        m.shift_month(-1);
                                                    }
                                                    cx.notify();
                                                });
                                                cx.stop_propagation();
                                            })
                                            .child(
                                                svg()
                                                    .data(CHEV_L)
                                                    .w(rem(14.))
                                                    .h(rem(14.))
                                                    .text_color(rgba(t.text_muted)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("ep-next-m")
                                            .w(rem(22.))
                                            .h(rem(22.))
                                            .rounded(rem(5.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .when(
                                                focused_control
                                                    == Some(EventPopoverControl::NextMonthButton),
                                                |el| {
                                                    el.bg(rgba(t.accent_bg))
                                                        .border_1()
                                                        .border_color(rgba(t.accent))
                                                },
                                            )
                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = root_next.update(cx, |r, cx| {
                                                    if let Some(m) = r.event_modal.as_mut() {
                                                        m.shift_month(1);
                                                    }
                                                    cx.notify();
                                                });
                                                cx.stop_propagation();
                                            })
                                            .child(
                                                svg()
                                                    .data(CHEV_R)
                                                    .w(rem(14.))
                                                    .h(rem(14.))
                                                    .text_color(rgba(t.text_muted)),
                                            ),
                                    ),
                            ),
                    )
                    // Weekday row: Su Mo Tu We Th Fr Sa
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .children(["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"].map(|wd| {
                                div()
                                    .flex_1()
                                    .flex()
                                    .justify_center()
                                    .font_family(FONT_UI)
                                    .text_size(rem(11.))
                                    .text_color(rgba(t.text_faint))
                                    .child(wd)
                            })),
                    )
                    // 6x7 day grid
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .children((0..6).map(|week| {
                                let root_w = root.clone();
                                div().w_full().flex().flex_row().gap(px(2.)).children(
                                    (0..7).map(move |dow| {
                                        let cell_date = grid_start + Duration::days(week * 7 + dow);
                                        let in_month = cell_date.month() == state.view_month;
                                        let is_start =
                                            state.has_date && cell_date == state.start_date;
                                        let is_end = state.has_date
                                            && state.range_mode
                                            && state.end_date == Some(cell_date);
                                        let in_range = state.has_date
                                            && state.range_mode
                                            && state.end_date.is_some_and(|ed| {
                                                cell_date > state.start_date && cell_date < ed
                                            });
                                        let is_cell_today = cell_date == today;
                                        let is_cell_focused = focused_control
                                            == Some(EventPopoverControl::CalendarGrid)
                                            && cell_date == state.focused_date;
                                        let root_d = root_w.clone();

                                        let bg = if is_start || is_end {
                                            t.accent
                                        } else if is_cell_focused {
                                            t.accent_bg
                                        } else if in_range {
                                            t.accent_bg
                                        } else {
                                            0x00000000
                                        };
                                        let fg = if is_start || is_end {
                                            0xFFFFFFff
                                        } else if in_range {
                                            t.accent_text
                                        } else if in_month {
                                            t.text_primary
                                        } else {
                                            t.text_faint
                                        };

                                        div()
                                            .id(format!("ep-day-{week}-{dow}"))
                                            .flex_1()
                                            .h(rem(27.))
                                            .rounded(rem(6.))
                                            .bg(rgba(bg))
                                            .when(is_cell_focused, |el| {
                                                el.border(px(1.5)).border_color(rgba(
                                                    if is_start || is_end {
                                                        t.text_primary
                                                    } else {
                                                        t.accent
                                                    },
                                                ))
                                            })
                                            .when(
                                                !is_cell_focused
                                                    && is_cell_today
                                                    && !is_start
                                                    && !is_end,
                                                |el| {
                                                    el.border_1().border_color(rgba(t.accent_border))
                                                },
                                            )
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgba(if is_start || is_end {
                                                    t.accent
                                                } else {
                                                    t.bg_hover
                                                }))
                                            })
                                            .font_family(FONT_UI)
                                            .font_weight(if is_start || is_end {
                                                FontWeight::MEDIUM
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_size(rem(12.5))
                                            .text_color(rgba(fg))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = root_d.update(cx, |r, cx| {
                                                    if let Some(m) = r.event_modal.as_mut() {
                                                        m.pick_date(cell_date);
                                                    }
                                                    cx.notify();
                                                });
                                                cx.stop_propagation();
                                            })
                                            .child(cell_date.day().to_string())
                                    }),
                                )
                            })),
                    )
                    // Hairline divider
                    .child(div().w_full().h(px(1.)).bg(rgba(t.border_subtle)))
                    // Toggle switches: End date, Include time, Checkbox
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(rem(2.))
                            .child(render_toggle_row(
                                t,
                                "ep-tog-end",
                                "End date",
                                state.range_mode,
                                focused_control == Some(EventPopoverControl::ToggleEndDate),
                                move |r, cx| {
                                    if let Some(m) = r.event_modal.as_mut() {
                                        m.range_mode = !m.range_mode;
                                        if m.range_mode && m.end_date.is_none() {
                                            m.end_date = Some(m.start_date + Duration::days(1));
                                        } else if !m.range_mode {
                                            m.end_date = None;
                                        }
                                    }
                                    cx.notify();
                                },
                                root_end_tog,
                            ))
                            .child(render_toggle_row(
                                t,
                                "ep-tog-time",
                                "Include time",
                                state.has_time,
                                focused_control == Some(EventPopoverControl::ToggleIncludeTime),
                                move |r, cx| {
                                    if let Some(m) = r.event_modal.as_mut() {
                                        m.has_time = !m.has_time;
                                        m.has_end_time = m.has_time;
                                        if m.has_time {
                                            m.has_date = true;
                                        }
                                    }
                                    cx.notify();
                                },
                                root_time_tog,
                            ))
                            .child(render_toggle_row(
                                t,
                                "ep-tog-chk",
                                "Checkbox",
                                state.checkable,
                                focused_control == Some(EventPopoverControl::ToggleCheckbox),
                                move |r, cx| {
                                    if let Some(m) = r.event_modal.as_mut() {
                                        m.checkable = !m.checkable;
                                    }
                                    cx.notify();
                                },
                                root_chk_tog,
                            )),
                    )
                    // Hairline divider + Clear
                    .child(div().w_full().h(px(1.)).bg(rgba(t.border_subtle)))
                    .child(
                        div()
                            .id("ep-clear")
                            .w_full()
                            .h(rem(28.))
                            .px(rem(6.))
                            .rounded(rem(6.))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .when(
                                focused_control == Some(EventPopoverControl::ClearButton),
                                |el| {
                                    el.bg(rgba(t.accent_bg))
                                        .border_1()
                                        .border_color(rgba(t.accent))
                                },
                            )
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .font_family(FONT_UI)
                            .text_size(rem(12.5))
                            .text_color(rgba(t.text_secondary))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = root_clear.update(cx, |r, cx| {
                                    if let Some(m) = r.event_modal.as_mut() {
                                        m.has_date = false;
                                        m.has_time = false;
                                        m.range_mode = false;
                                        m.end_date = None;
                                    }
                                    r.save_event_modal(cx);
                                });
                                cx.stop_propagation();
                            })
                            .child("Clear"),
                    ),
            ),
    )
    .with_priority(1050)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_date_time_pill(
    t: &Theme,
    id_prefix: &'static str,
    date_label: &str,
    time_label: Option<&str>,
    focused: bool,
    dec_focused: bool,
    inc_focused: bool,
    root_dec: WeakEntity<RootView>,
    root_inc: WeakEntity<RootView>,
    is_start: bool,
) -> AnyElement {
    div()
        .w_full()
        .h(rem(32.))
        .px(rem(9.))
        .rounded(rem(7.))
        .bg(rgba(if focused { t.accent_bg } else { t.bg_sunken }))
        .border(px(if focused { 1.5 } else { 1.0 }))
        .border_color(rgba(if focused { t.accent } else { t.border_color }))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(rem(6.))
        .child(
            div()
                .font_family(FONT_UI)
                .text_size(rem(12.5))
                .text_color(rgba(t.text_primary))
                .child(date_label.to_string()),
        )
        .when_some(time_label, |el, tl| {
            el.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(4.))
                    .child(div().w(px(1.)).h(rem(14.)).bg(rgba(t.border_strong)))
                    .child(
                        div()
                            .id(format!("{id_prefix}-dec"))
                            .w(rem(16.))
                            .h(rem(20.))
                            .rounded(rem(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .when(dec_focused, |el| {
                                el.bg(rgba(t.accent_bg))
                                    .border_1()
                                    .border_color(rgba(t.accent))
                            })
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .font_family(FONT_MONO)
                            .text_size(rem(11.))
                            .text_color(rgba(t.text_muted))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = root_dec.update(cx, |r, cx| {
                                    if let Some(m) = r.event_modal.as_mut() {
                                        if is_start {
                                            m.step_start_time(-15);
                                        } else {
                                            m.step_end_time(-15);
                                        }
                                    }
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            })
                            .child("−"),
                    )
                    .child(
                        div()
                            .font_family(FONT_UI)
                            .text_size(rem(12.5))
                            .text_color(rgba(t.text_primary))
                            .child(tl.to_string()),
                    )
                    .child(
                        div()
                            .id(format!("{id_prefix}-inc"))
                            .w(rem(16.))
                            .h(rem(20.))
                            .rounded(rem(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .when(inc_focused, |el| {
                                el.bg(rgba(t.accent_bg))
                                    .border_1()
                                    .border_color(rgba(t.accent))
                            })
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .font_family(FONT_MONO)
                            .text_size(rem(11.))
                            .text_color(rgba(t.text_muted))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = root_inc.update(cx, |r, cx| {
                                    if let Some(m) = r.event_modal.as_mut() {
                                        if is_start {
                                            m.step_start_time(15);
                                        } else {
                                            m.step_end_time(15);
                                        }
                                    }
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            })
                            .child("+"),
                    ),
            )
        })
        .into_any_element()
}

fn render_toggle_row(
    t: &Theme,
    id: &'static str,
    label: &'static str,
    on: bool,
    focused: bool,
    on_toggle: impl Fn(&mut RootView, &mut gpui::Context<RootView>) + 'static,
    root: WeakEntity<RootView>,
) -> AnyElement {
    div()
        .id(id)
        .w_full()
        .h(rem(28.))
        .px(rem(6.))
        .rounded(rem(6.))
        .cursor_pointer()
        .when(focused, |el| {
            el.bg(rgba(t.accent_bg))
                .border_1()
                .border_color(rgba(t.accent))
        })
        .hover(|s| s.bg(rgba(t.bg_hover)))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root.update(cx, |r, cx| on_toggle(r, cx));
            cx.stop_propagation();
        })
        .child(
            div()
                .font_family(FONT_UI)
                .text_size(rem(12.5))
                .text_color(rgba(t.text_primary))
                .child(label),
        )
        // Compact pill switch
        .child(
            div()
                .w(rem(30.))
                .h(rem(17.))
                .p(px(2.))
                .rounded(rem(99.))
                .bg(rgba(if on { t.accent } else { t.border_strong }))
                .flex()
                .flex_row()
                .items_center()
                .when(on, |el| el.justify_end())
                .child(
                    div()
                        .w(rem(13.))
                        .h(rem(13.))
                        .rounded(rem(99.))
                        .bg(rgba(0xFFFFFFff)),
                ),
        )
        .into_any_element()
}
