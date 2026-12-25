//! Home "Coming up" card (List + inline Day Timeline toggle + undated Todos)
//! and the Calendar & Time-Block Popup Modal for scheduling events & todos.

use std::collections::HashMap;

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, Timelike};
use gpui::{
    AnyElement, Bounds, FontWeight, MouseButton, WeakEntity, canvas, deferred, div, fill, point,
    prelude::*, px, rgba, size as gpui_size, svg,
};

use super::root::RootView;
use super::text_field::{TextFieldState, render_text_field_content};
use crate::events::{EventSchedule, EventSource, HomeEventItem, format_12h};
use crate::persist::TabTarget;
use crate::theme::{FONT_MONO, FONT_SERIF, FONT_UI, Theme, lerp_rgb, rem, with_alpha};

const CHEVRON_LEFT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="m15 6l-6 6l6 6" />
</svg>"#;

const CHEVRON_RIGHT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="m9 6l6 6l-6 6" />
</svg>"#;

const CAL_ICON_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M16 2v4M8 2v4m5-2h-2C7.229 4 5.343 4 4.172 5.172S3 8.229 3 12v2c0 3.771 0 5.657 1.172 6.828S7.229 22 11 22h2c3.771 0 5.657 0 6.828-1.172S21 17.771 21 14v-2c0-3.771 0-5.657-1.172-6.828S16.771 4 13 4M3 10h18" />
</svg>"#;

const CLOSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="m18 6l-12 12M6 6l12 12" />
</svg>"#;

#[derive(Clone, Debug)]
pub struct EventModalState {
    /// `None` when creating a brand-new standalone event from Home `+ New`.
    pub source: Option<EventSource>,
    pub title: TextFieldState,
    pub checkable: bool,
    pub checked: bool,
    pub has_date: bool,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub range_mode: bool,
    pub has_time: bool,
    pub start_hour: u32,
    pub start_min: u32,
    pub has_end_time: bool,
    pub end_hour: u32,
    pub end_min: u32,
    pub view_year: i32,
    pub view_month: u32,
    pub focused_date: NaiveDate,
    pub anchor: Option<(f32, f32)>,
    pub progress: f32,
    pub closing: bool,
}

impl EventModalState {
    pub fn new_standalone(default_date: NaiveDate) -> Self {
        let now = Local::now();
        let next_hour = (now.hour() + 1).min(22);
        Self {
            source: None,
            title: TextFieldState::default(),
            checkable: false,
            checked: false,
            has_date: true,
            start_date: default_date,
            end_date: None,
            range_mode: false,
            has_time: true,
            start_hour: next_hour,
            start_min: 0,
            has_end_time: true,
            end_hour: (next_hour + 1).min(23),
            end_min: 0,
            view_year: default_date.year(),
            view_month: default_date.month(),
            focused_date: default_date,
            anchor: None,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn from_item(
        source: EventSource,
        title: String,
        schedule: Option<EventSchedule>,
        checkable: bool,
        checked: bool,
    ) -> Self {
        let today = Local::now().date_naive();
        let has_date = schedule.is_some();
        let start_date = schedule
            .as_ref()
            .map(|s| s.start_date)
            .unwrap_or(today);
        let end_date = schedule.as_ref().and_then(|s| s.end_date);
        let range_mode = end_date.is_some();
        let (has_time, start_hour, start_min, has_end_time, end_hour, end_min) =
            if let Some(st) = schedule.as_ref().and_then(|s| s.start_time) {
                if let Some(et) = schedule.as_ref().and_then(|s| s.end_time) {
                    (true, st.hour(), st.minute(), true, et.hour(), et.minute())
                } else {
                    (
                        true,
                        st.hour(),
                        st.minute(),
                        false,
                        (st.hour() + 1).min(23),
                        st.minute(),
                    )
                }
            } else {
                (false, 9, 0, false, 10, 0)
            };

        Self {
            source: Some(source),
            title: TextFieldState::new(title),
            checkable,
            checked,
            has_date,
            start_date,
            end_date,
            range_mode,
            has_time,
            start_hour,
            start_min,
            has_end_time,
            end_hour,
            end_min,
            view_year: start_date.year(),
            view_month: start_date.month(),
            focused_date: start_date,
            anchor: None,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn to_schedule(&self) -> Option<EventSchedule> {
        if !self.has_date {
            return None;
        }
        let start_time = if self.has_time {
            NaiveTime::from_hms_opt(self.start_hour.min(23), self.start_min.min(59), 0)
        } else {
            None
        };
        let end_time = if self.has_time && self.has_end_time {
            NaiveTime::from_hms_opt(self.end_hour.min(23), self.end_min.min(59), 0)
        } else {
            None
        };
        let end_date = if self.range_mode {
            self.end_date.filter(|&d| d > self.start_date)
        } else {
            None
        };
        Some(EventSchedule {
            start_date: self.start_date,
            start_time,
            end_date,
            end_time,
        })
    }

    pub fn pick_date(&mut self, date: NaiveDate) {
        self.has_date = true;
        if self.range_mode {
            if self.end_date.is_none() && date > self.start_date {
                self.end_date = Some(date);
            } else {
                self.start_date = date;
                self.end_date = None;
            }
        } else {
            self.start_date = date;
            self.end_date = None;
        }
        self.view_year = date.year();
        self.view_month = date.month();
        self.focused_date = date;
    }

    pub fn move_focused_date(&mut self, delta_days: i64) {
        let next = self.focused_date + Duration::days(delta_days);
        self.focused_date = next;
        self.view_year = next.year();
        self.view_month = next.month();
    }

    pub fn step_start_time(&mut self, delta_mins: i32) {
        let cur = self.start_hour as i32 * 60 + self.start_min as i32;
        let next = (cur + delta_mins).clamp(0, 23 * 60 + 45);
        self.start_hour = (next / 60) as u32;
        self.start_min = (next % 60) as u32;
        if self.has_end_time {
            let end_cur = self.end_hour as i32 * 60 + self.end_min as i32;
            if end_cur <= next {
                let bumped = (next + 30).min(23 * 60 + 45);
                self.end_hour = (bumped / 60) as u32;
                self.end_min = (bumped % 60) as u32;
            }
        }
    }

    pub fn step_end_time(&mut self, delta_mins: i32) {
        let start = self.start_hour as i32 * 60 + self.start_min as i32;
        let cur = self.end_hour as i32 * 60 + self.end_min as i32;
        let next = (cur + delta_mins).clamp((start + 15).min(23 * 60 + 45), 23 * 60 + 45);
        self.end_hour = (next / 60) as u32;
        self.end_min = (next % 60) as u32;
    }

    pub fn shift_month(&mut self, delta: i32) {
        let mut y = self.view_year;
        let mut m = self.view_month as i32 + delta;
        while m > 12 {
            m -= 12;
            y += 1;
        }
        while m < 1 {
            m += 12;
            y -= 1;
        }
        self.view_year = y;
        self.view_month = m as u32;
    }
}

/// Maximum visible height (in rem) for the Home events list before it scrolls vertically.
pub const HOME_EVENTS_MAX_VISIBLE_HEIGHT_REM: f32 = 340.0;

/// Compute the full unclipped height (in rem) of all events scheduled for a day.
pub fn compute_day_events_raw_height(day_events: &[&HomeEventItem]) -> f32 {
    if day_events.is_empty() {
        return 46.0;
    }
    let mut h = 0.0_f32;
    for (i, item) in day_events.iter().enumerate() {
        if i > 0 {
            h += 7.0;
        }
        let has_sub = item.schedule.is_some() || item.container_name.is_some();
        // py(12)*2 + title(20) + optional (gap(2) + subtitle(16))
        h += if has_sub { 62.0 } else { 44.0 };
    }
    h
}

/// Estimate the visible height (in rem) of the Home events body from already-filtered day events.
/// Days with more events than fit in `HOME_EVENTS_MAX_VISIBLE_HEIGHT_REM` scroll vertically so
/// every event remains reachable without silent truncation.
pub fn compute_day_events_height(day_events: &[&HomeEventItem]) -> f32 {
    compute_day_events_raw_height(day_events).min(HOME_EVENTS_MAX_VISIBLE_HEIGHT_REM)
}

/// Estimate the visible height (in rem) of the Home events body so the outer container
/// smoothly slides its height up or down when switching days or weeks.
pub fn compute_home_events_height(selected_date: NaiveDate, scheduled: &[HomeEventItem]) -> f32 {
    let day_events: Vec<&HomeEventItem> = scheduled
        .iter()
        .filter(|e| e.schedule.as_ref().is_some_and(|s| s.occurs_on(selected_date)))
        .collect();
    compute_day_events_height(&day_events)
}

/// Compute a 7-day event presence array `[bool; 7]` for the Monday-anchored week starting at
/// `week_start` in a single pass over `scheduled`.
pub fn compute_week_event_presence(
    week_start: NaiveDate,
    scheduled: &[HomeEventItem],
) -> [bool; 7] {
    let mut presence = [false; 7];
    let week_end = week_start + Duration::days(6);
    let mut filled = 0usize;
    for e in scheduled {
        let Some(sched) = e.schedule.as_ref() else {
            continue;
        };
        let ev_start = sched.start_date;
        let ev_end = sched.effective_end_date();
        if ev_end < week_start || ev_start > week_end {
            continue;
        }
        let start_idx = (ev_start.max(week_start) - week_start).num_days() as usize;
        let end_idx = (ev_end.min(week_end) - week_start).num_days() as usize;
        for day_has in &mut presence[start_idx..=end_idx] {
            if !*day_has {
                *day_has = true;
                filled += 1;
            }
        }
        if filled == 7 {
            break;
        }
    }
    presence
}

/// Renders the Home page "Upcoming" section above the Notes list:
/// - Header ("Upcoming" + smooth fade-in/out "Today" button) padded to align with the
///   outer shell's `38px` top corner curve.
/// - Super-rounded outer shell (`rounded(38)` at 50% `bg_elevated`) containing a concentrically
///   rounded top week-strip card (`rounded_t(28)` / `rounded_b(14)` in `bg_hover`) with a
///   horizontal week-slide animation, stacked rounded event row cards below, and a smooth
///   bottom gradient fade overlay.
#[allow(clippy::too_many_arguments)]
pub fn render_home_coming_up(
    t: &Theme,
    root: WeakEntity<RootView>,
    selected_date: NaiveDate,
    prev_week_start: Option<NaiveDate>,
    week_slide_dir: f32,
    scheduled: &[HomeEventItem],
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let now = Local::now();
    let today = now.date_naive();
    let is_today = selected_date == today;
    let active_red: u32 = if t.is_dark() { 0xEF4444ff } else { 0xD92B2Bff };

    let day_events: Vec<&HomeEventItem> = scheduled
        .iter()
        .filter(|e| e.schedule.as_ref().is_some_and(|s| s.occurs_on(selected_date)))
        .collect();

    // Monday-anchored 7-day week containing `selected_date`
    let days_from_mon = selected_date.weekday().num_days_from_monday() as i64;
    let week_start = selected_date - Duration::days(days_from_mon);
    let month_label = selected_date.format("%B").to_string();

    let today_hov = fades.get("home-cal-today").copied().unwrap_or(0.0);
    let today_vis = fades.get("home-today-vis").copied().unwrap_or(0.0);
    let prev_wk_hov = fades.get("home-wk-prev").copied().unwrap_or(0.0);
    let next_wk_hov = fades.get("home-wk-next").copied().unwrap_or(0.0);
    let slide_k = fades.get("home-wk-slide").copied().unwrap_or(1.0);
    let is_sliding = slide_k < 0.995 && prev_week_start.is_some();
    let raw_ev_h = compute_day_events_raw_height(&day_events);
    let target_ev_h = raw_ev_h.min(HOME_EVENTS_MAX_VISIBLE_HEIGHT_REM);
    let needs_scroll = raw_ev_h > HOME_EVENTS_MAX_VISIBLE_HEIGHT_REM;
    let anim_ev_h = fades.get("home-ev-h").copied().unwrap_or(target_ev_h);

    let root_today = root.clone();
    let root_today_h = root.clone();
    let root_prev_wk = root.clone();
    let root_prev_wk_h = root.clone();
    let root_next_wk = root.clone();
    let root_next_wk_h = root.clone();

    div()
        .w_full()
        .min_w(px(0.))
        .max_w(rem(680.))
        .overflow_hidden()
        .mb(rem(22.))
        .flex()
        .flex_col()
        .gap(rem(10.))
        // Header row aligned with px(26) (matching Home note items below)
        .child(
            div()
                .w_full()
                .px(rem(26.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(FONT_SERIF)
                        .font_weight(FontWeight::NORMAL)
                        .text_size(rem(24.))
                        .line_height(rem(28.))
                        .text_color(rgba(t.text_primary))
                        .child("Upcoming"),
                )
                .when(today_vis > 0.01, |el| {
                    el.child(
                        div()
                            .id("home-cal-today")
                            .h(rem(24.))
                            .px(rem(9.))
                            .rounded(rem(7.))
                            .opacity(today_vis.clamp(0.0, 1.0))
                            .bg(rgba(lerp_rgb(t.bg_sunken, t.bg_hover, today_hov)))
                            .border_1()
                            .border_color(rgba(t.border_color))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .font_family(FONT_UI)
                            .text_size(rem(11.5))
                            .text_color(rgba(lerp_rgb(
                                t.text_secondary,
                                t.text_primary,
                                today_hov,
                            )))
                            .on_hover(move |hovered, _, cx| {
                                let _ = root_today_h.update(cx, |r, cx| {
                                    r.animate_fade(
                                        "home-cal-today",
                                        if *hovered { 1.0 } else { 0.0 },
                                        cx,
                                    );
                                });
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = root_today.update(cx, |r, cx| {
                                    r.set_home_calendar_date(today, cx);
                                });
                                cx.stop_propagation();
                            })
                            .child("Today"),
                    )
                }),
        )
        // Super-rounded outer shell (rounded(38), 50% bg_elevated, relative for bottom fade)
        .child(
            div()
                .relative()
                .w_full()
                .min_w(px(0.))
                .rounded(rem(38.))
                .bg(rgba(with_alpha(t.bg_elevated, 0.50)))
                .border_1()
                .border_color(rgba(with_alpha(t.border_color, 0.65)))
                .p(rem(10.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(rem(8.))
                // Top nested week-strip card: concentric top corners (38 - 10 = 28), tight bottom corners (14),
                // bg_hover fill, extra top padding only
                .child(
                    div()
                        .w_full()
                        .rounded_t(rem(28.))
                        .rounded_b(rem(14.))
                        .bg(rgba(t.bg_hover))
                        .pt(rem(16.))
                        .pb(rem(8.))
                        .px(rem(12.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(rem(6.))
                        // Centered Month name
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(rem(13.))
                                .line_height(rem(16.))
                                .text_color(rgba(t.text_muted))
                                .child(month_label),
                        )
                        // Compact vertically-centered rounded-square < > week arrows flanking sliding 7-day strip
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .id("home-wk-prev")
                                        .w(rem(26.))
                                        .h(rem(28.))
                                        .rounded(rem(8.))
                                        .bg(rgba(with_alpha(t.bg_active, prev_wk_hov)))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_prev_wk_h.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "home-wk-prev",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_prev_wk.update(cx, |r, cx| {
                                                r.shift_home_calendar_day(-7, cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            svg()
                                                .data(CHEVRON_LEFT_SVG)
                                                .w(rem(22.))
                                                .h(rem(22.))
                                                .text_color(rgba(lerp_rgb(
                                                    t.text_muted,
                                                    t.text_primary,
                                                    prev_wk_hov,
                                                ))),
                                        ),
                                )
                                // Sliding 7-day M T W T F S S viewport with soft left & right edge fades
                                .child({
                                    let strip_w = 334.0_f32;
                                    let strip_h = 54.0_f32;
                                    let edge_bg = t.bg_hover;
                                    let mut viewport = div()
                                        .relative()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .max_w(rem(strip_w))
                                        .h(rem(strip_h))
                                        .overflow_hidden();

                                    if is_sliding {
                                        if let Some(prev_ws) = prev_week_start {
                                            let out_x = -week_slide_dir * strip_w * slide_k;
                                            viewport = viewport.child(
                                                div()
                                                    .absolute()
                                                    .top_0()
                                                    .left(rem(out_x))
                                                    .w_full()
                                                    .px(rem(8.))
                                                    .child(render_week_days_row(
                                                        &t_copy,
                                                        root.clone(),
                                                        prev_ws,
                                                        selected_date,
                                                        today,
                                                        active_red,
                                                        scheduled,
                                                        fades,
                                                        false,
                                                    )),
                                            );
                                        }
                                        let in_x = week_slide_dir * strip_w * (1.0 - slide_k);
                                        viewport = viewport.child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .left(rem(in_x))
                                                .w_full()
                                                .px(rem(8.))
                                                .child(render_week_days_row(
                                                    &t_copy,
                                                    root.clone(),
                                                    week_start,
                                                    selected_date,
                                                    today,
                                                    active_red,
                                                    scheduled,
                                                    fades,
                                                    true,
                                                )),
                                        );
                                    } else {
                                        viewport = viewport.child(
                                            div()
                                                .w_full()
                                                .px(rem(8.))
                                                .child(render_week_days_row(
                                                    &t_copy,
                                                    root.clone(),
                                                    week_start,
                                                    selected_date,
                                                    today,
                                                    active_red,
                                                    scheduled,
                                                    fades,
                                                    true,
                                                )),
                                        );
                                    }

                                    // Left & right horizontal gradient fades so sliding dates dissolve smoothly
                                    viewport
                                        .child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .bottom_0()
                                                .left_0()
                                                .w(rem(22.))
                                                .child(
                                                    canvas(
                                                        |_, _, _| {},
                                                        move |bounds, _, window, _| {
                                                            let steps: usize = 12;
                                                            let x0 = bounds.origin.x.as_f32();
                                                            let y0 = bounds.origin.y.as_f32();
                                                            let h = bounds.size.height.as_f32();
                                                            let sw =
                                                                bounds.size.width.as_f32()
                                                                    / steps as f32;
                                                            for i in 0..steps {
                                                                let t_frac = 1.0
                                                                    - (i as f32 + 0.5)
                                                                        / steps as f32;
                                                                let alpha = t_frac * t_frac;
                                                                window.paint_quad(fill(
                                                                    Bounds {
                                                                        origin: point(
                                                                            px(x0 + i as f32 * sw),
                                                                            px(y0),
                                                                        ),
                                                                        size: gpui_size(
                                                                            px(sw + 0.75),
                                                                            px(h),
                                                                        ),
                                                                    },
                                                                    rgba(with_alpha(
                                                                        edge_bg, alpha,
                                                                    )),
                                                                ));
                                                            }
                                                        },
                                                    )
                                                    .w_full()
                                                    .h_full(),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .bottom_0()
                                                .right_0()
                                                .w(rem(22.))
                                                .child(
                                                    canvas(
                                                        |_, _, _| {},
                                                        move |bounds, _, window, _| {
                                                            let steps: usize = 12;
                                                            let x0 = bounds.origin.x.as_f32();
                                                            let y0 = bounds.origin.y.as_f32();
                                                            let h = bounds.size.height.as_f32();
                                                            let sw =
                                                                bounds.size.width.as_f32()
                                                                    / steps as f32;
                                                            for i in 0..steps {
                                                                let t_frac = (i as f32 + 0.5)
                                                                    / steps as f32;
                                                                let alpha = t_frac * t_frac;
                                                                window.paint_quad(fill(
                                                                    Bounds {
                                                                        origin: point(
                                                                            px(x0 + i as f32 * sw),
                                                                            px(y0),
                                                                        ),
                                                                        size: gpui_size(
                                                                            px(sw + 0.75),
                                                                            px(h),
                                                                        ),
                                                                    },
                                                                    rgba(with_alpha(
                                                                        edge_bg, alpha,
                                                                    )),
                                                                ));
                                                            }
                                                        },
                                                    )
                                                    .w_full()
                                                    .h_full(),
                                                ),
                                        )
                                })
                                .child(
                                    div()
                                        .id("home-wk-next")
                                        .w(rem(26.))
                                        .h(rem(28.))
                                        .rounded(rem(8.))
                                        .bg(rgba(with_alpha(t.bg_active, next_wk_hov)))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_next_wk_h.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "home-wk-next",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_next_wk.update(cx, |r, cx| {
                                                r.shift_home_calendar_day(7, cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            svg()
                                                .data(CHEVRON_RIGHT_SVG)
                                                .w(rem(22.))
                                                .h(rem(22.))
                                                .text_color(rgba(lerp_rgb(
                                                    t.text_muted,
                                                    t.text_primary,
                                                    next_wk_hov,
                                                ))),
                                        ),
                                ),
                        ),
                )
                // Smoothly height-animated, vertically scrollable event cards below the week strip
                .child(
                    div()
                        .id("home-events-list-scroll")
                        .w_full()
                        .min_w(px(0.))
                        .h(rem(anim_ev_h))
                        .when(needs_scroll, |el| {
                            el.overflow_y_scroll()
                                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                        })
                        .child({
                            let mut list = div()
                                .w_full()
                                .min_w(px(0.))
                                .flex()
                                .flex_col()
                                .gap(rem(7.));
                            if day_events.is_empty() {
                                list = list.child(
                                    div()
                                        .w_full()
                                        .rounded(rem(16.))
                                        .bg(rgba(t.bg_canvas))
                                        .px(rem(14.))
                                        .py(rem(12.))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .child(
                                            div()
                                                .font_family(FONT_UI)
                                                .text_size(rem(13.5))
                                                .text_color(rgba(t.text_muted))
                                                .child(if is_today {
                                                    "No events today".to_string()
                                                } else {
                                                    format!(
                                                        "No events on {}",
                                                        selected_date.format("%a, %b %-d")
                                                    )
                                                }),
                                        ),
                                );
                            } else {
                                for (idx, item) in day_events.iter().enumerate() {
                                    list = list.child(render_home_event_row(
                                        &t_copy,
                                        root.clone(),
                                        item,
                                        now,
                                        idx,
                                        fades,
                                    ));
                                }
                            }
                            list
                        }),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_week_days_row(
    t: &Theme,
    root: WeakEntity<RootView>,
    week_start: NaiveDate,
    selected_date: NaiveDate,
    today: NaiveDate,
    active_red: u32,
    scheduled: &[HomeEventItem],
    fades: &HashMap<String, f32>,
    interactive: bool,
) -> AnyElement {
    let week_presence = compute_week_event_presence(week_start, scheduled);
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(rem(6.))
        .children((0..7).map(|offset| {
            let d = week_start + Duration::days(offset);
            let wd_letter = ["M", "T", "W", "T", "F", "S", "S"][offset as usize];
            let is_sel = interactive && d == selected_date;
            let is_past = d < today;
            let has_events = week_presence[offset as usize];
            let day_key = format!(
                "home-wk-{}-{offset}",
                if interactive { "day" } else { "prev-day" }
            );
            let sel_key = format!("home-wk-sel-{offset}");
            let day_hov = if interactive {
                fades.get(&day_key).copied().unwrap_or(0.0)
            } else {
                0.0
            };
            let sel_k = if interactive {
                fades
                    .get(&sel_key)
                    .copied()
                    .unwrap_or(if is_sel { 1.0 } else { 0.0 })
            } else {
                0.0
            };
            let root_d = root.clone();
            let root_dh = root.clone();
            let day_key_h = day_key.clone();

            let is_d_today = d == today;
            let base_wd = if is_past {
                lerp_rgb(t.text_faint, t.text_muted, day_hov)
            } else {
                lerp_rgb(t.text_secondary, t.text_primary, day_hov)
            };
            let base_num = if is_past {
                lerp_rgb(t.text_faint, t.text_muted, day_hov)
            } else {
                t.text_primary
            };
            let wd_col = if is_d_today {
                active_red
            } else {
                lerp_rgb(base_wd, t.text_primary, sel_k)
            };
            let num_col = if is_d_today {
                active_red
            } else {
                lerp_rgb(base_num, t.text_primary, sel_k)
            };
            let pill_alpha = sel_k.max(0.55 * day_hov);

            div()
                .id(day_key)
                .flex_1()
                .min_w(px(0.))
                .max_w(rem(38.))
                .flex()
                .flex_col()
                .items_center()
                .gap(rem(2.))
                .when(interactive, |el| {
                    el.cursor_pointer()
                        .on_hover(move |hovered, _, cx| {
                            let _ = root_dh.update(cx, |r, cx| {
                                r.animate_fade(&day_key_h, if *hovered { 1.0 } else { 0.0 }, cx);
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = root_d.update(cx, |r, cx| {
                                r.set_home_calendar_date(d, cx);
                            });
                            cx.stop_propagation();
                        })
                })
                .child(
                    div()
                        .font_family(FONT_UI)
                        .font_weight(if is_sel {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_size(rem(13.5))
                        .line_height(rem(16.))
                        .text_color(rgba(wd_col))
                        .child(wd_letter),
                )
                .child(
                    div()
                        .w_full()
                        .max_w(rem(34.))
                        .h(rem(26.))
                        .rounded(rem(99.))
                        .bg(rgba(with_alpha(t.bg_elevated, pill_alpha)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(FONT_UI)
                        .font_weight(if is_sel {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_size(rem(16.))
                        .text_color(rgba(num_col))
                        .child(d.day().to_string()),
                )
                .child(
                    div()
                        .mt(px(1.))
                        .w(rem(4.5))
                        .h(rem(4.5))
                        .rounded(rem(99.))
                        .bg(rgba(if !has_events {
                            0x00000000
                        } else if is_past {
                            t.text_faint
                        } else {
                            t.text_primary
                        })),
                )
        }))
        .into_any_element()
}

fn item_chip_color(t: &Theme, item: &HomeEventItem) -> u32 {
    item.container_color
        .map(|c| t.tag_color(c).fg)
        .unwrap_or(t.accent)
}

fn render_home_event_row(
    t: &Theme,
    root: WeakEntity<RootView>,
    item: &HomeEventItem,
    now: chrono::DateTime<Local>,
    row_idx: usize,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let time_or_span = item
        .schedule
        .as_ref()
        .map(|s| {
            if let Some(tr) = s.format_time_range() {
                tr
            } else if s.is_multi_day() {
                s.format_chip(now.date_naive())
            } else {
                "All day".to_string()
            }
        })
        .unwrap_or_default();

    let subtitle = match (time_or_span.is_empty(), item.container_name.as_deref()) {
        (false, Some(name)) => format!("{time_or_span} · {name}"),
        (false, None) => time_or_span,
        (true, Some(name)) => name.to_string(),
        (true, None) => String::new(),
    };
    let imminent = item
        .schedule
        .as_ref()
        .is_some_and(|s| s.is_imminent_or_live(now));
    let chip_color = item_chip_color(t, item);

    let row_key = format!("home-evt-row-{row_idx}");
    let row_hov = fades.get(&row_key).copied().unwrap_or(0.0);
    let row_bg = lerp_rgb(t.bg_canvas, t.bg_hover, row_hov);
    let chev_col = lerp_rgb(t.text_faint, t.text_secondary, row_hov);

    let src_open = item.source.clone();
    let title_c = item.title.clone();
    let sched_c = item.schedule.clone();
    let checkable = item.checkable;
    let checked = item.checked;
    let root_h = root.clone();
    let row_key_h = row_key.clone();

    div()
        .id(row_key)
        .w_full()
        .min_w(px(0.))
        .overflow_hidden()
        .px(rem(14.))
        .py(rem(12.))
        .rounded(rem(16.))
        .bg(rgba(row_bg))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_start()
        .gap(rem(11.))
        .on_hover(move |hovered, _, cx| {
            let _ = root_h.update(cx, |r, cx| {
                r.animate_fade(&row_key_h, if *hovered { 1.0 } else { 0.0 }, cx);
            });
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root.update(cx, |r, cx| match &src_open {
                EventSource::NoteBlock { meeting_id, .. } => {
                    r.open_or_focus(TabTarget::Meeting(*meeting_id), cx);
                }
                EventSource::Standalone(_) => {
                    r.open_event_modal(
                        src_open.clone(),
                        title_c.clone(),
                        sched_c.clone(),
                        checkable,
                        checked,
                        cx,
                    );
                }
            });
            cx.stop_propagation();
        })
        // Left indicator: folder/space color chip aligned with the event name line
        .child(
            div()
                .mt(rem(5.5))
                .w(rem(9.5))
                .h(rem(9.5))
                .rounded(rem(3.))
                .flex_shrink_0()
                .bg(rgba(chip_color)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.))
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(15.5))
                        .line_height(rem(20.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(rgba(t.text_primary))
                        .child(item.title.clone()),
                )
                .when(!subtitle.is_empty(), |el| {
                    el.child(
                        div()
                            .w_full()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(FONT_UI)
                            .text_size(rem(12.5))
                            .line_height(rem(16.))
                            .text_color(rgba(if imminent { t.warning } else { t.text_muted }))
                            .child(subtitle),
                    )
                }),
        )
        // Larger right chevron centered vertically on the card
        .child(
            div()
                .self_center()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .data(CHEVRON_RIGHT_SVG)
                        .w(rem(22.))
                        .h(rem(22.))
                        .text_color(rgba(chev_col)),
                ),
        )
        .into_any_element()
}

/// Vertical time-block timeline preview inside the Calendar & Time-Block Popup Modal.
#[allow(dead_code)]
fn render_day_timeline(
    t: &Theme,
    root_for_clicks: Option<WeakEntity<RootView>>,
    date: NaiveDate,
    now: chrono::DateTime<Local>,
    day_events: &[&HomeEventItem],
    preview_block: Option<(&str, NaiveTime, Option<NaiveTime>)>,
    height_px: f32,
) -> AnyElement {
    let is_today = date == now.date_naive();

    // Pick a smart 5-hour window centered around existing timed events / preview / current hour
    let mut min_hour: i32 = 24;
    let mut max_hour: i32 = 0;
    for ev in day_events {
        if let Some(st) = ev.schedule.as_ref().and_then(|s| s.start_time) {
            min_hour = min_hour.min(st.hour() as i32);
            let eh = ev
                .schedule
                .as_ref()
                .and_then(|s| s.end_time)
                .map(|et| et.hour() as i32 + if et.minute() > 0 { 1 } else { 0 })
                .unwrap_or(st.hour() as i32 + 1);
            max_hour = max_hour.max(eh);
        }
    }
    if let Some((_, pst, pet)) = preview_block {
        min_hour = min_hour.min(pst.hour() as i32);
        let eh = pet
            .map(|et| et.hour() as i32 + if et.minute() > 0 { 1 } else { 0 })
            .unwrap_or(pst.hour() as i32 + 1);
        max_hour = max_hour.max(eh);
    }
    if min_hour > max_hour {
        let anchor = if is_today {
            now.hour() as i32
        } else {
            9
        };
        min_hour = (anchor - 1).clamp(6, 18);
        max_hour = (min_hour + 4).min(23);
    } else {
        min_hour = (min_hour - 1).max(0);
        max_hour = (max_hour + 1).min(24).max(min_hour + 4);
        if max_hour - min_hour > 8 {
            // Keep density readable
            max_hour = (min_hour + 8).min(24);
        }
    }

    let span_hours = (max_hour - min_hour).max(3) as f32;
    let px_per_hour = height_px / span_hours;
    let start_mins = min_hour as f32 * 60.0;

    let mut grid = div()
        .relative()
        .flex_1()
        .h(px(height_px))
        .border_l_1()
        .border_color(rgba(t.border_subtle));

    // Hour hairlines
    for h in min_hour..=max_hour {
        let y = (h - min_hour) as f32 * px_per_hour;
        grid = grid.child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(px(y))
                .h(px(1.))
                .bg(rgba(with_alpha(t.border_subtle, 0.7))),
        );
    }

    // Current-time indicator line when viewing today
    if is_today {
        let now_m = now.hour() as f32 * 60.0 + now.minute() as f32;
        if now_m >= start_mins && now_m <= max_hour as f32 * 60.0 {
            let y = (now_m - start_mins) / 60.0 * px_per_hour;
            grid = grid.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .top(px(y))
                    .h(px(1.5))
                    .bg(rgba(t.error)),
            );
        }
    }

    // Existing timed event blocks
    for (idx, ev) in day_events.iter().enumerate() {
        let Some(sched) = ev.schedule.as_ref() else {
            continue;
        };
        let Some(st) = sched.start_time else {
            continue;
        };
        let sm = st.hour() as f32 * 60.0 + st.minute() as f32;
        let em = sched
            .end_time
            .map(|et| et.hour() as f32 * 60.0 + et.minute() as f32)
            .unwrap_or(sm + 45.0)
            .max(sm + 30.0);
        if em <= start_mins || sm >= max_hour as f32 * 60.0 {
            continue;
        }
        let top = ((sm - start_mins).max(0.0) / 60.0) * px_per_hour;
        let h = (((em - sm) / 60.0) * px_per_hour).max(26.0);
        let time_str = sched.format_time_range().unwrap_or_default();

        let is_muted = preview_block.is_some();
        let ev_col = item_chip_color(t, ev);
        let bg = if is_muted {
            with_alpha(ev_col, 0.10)
        } else {
            with_alpha(ev_col, 0.16)
        };
        let bar_col = if is_muted {
            with_alpha(ev_col, 0.45)
        } else {
            ev_col
        };
        let title_col = if is_muted {
            t.text_muted
        } else {
            t.text_primary
        };

        let mut blk = div()
            .id(format!("tl-blk-{idx}"))
            .absolute()
            .left(px(6.))
            .right(px(4.))
            .top(px(top + 1.0))
            .h(px((h - 2.0).max(22.0)))
            .rounded(rem(7.))
            .bg(rgba(bg))
            .border_1()
            .border_color(rgba(with_alpha(ev_col, if is_muted { 0.18 } else { 0.35 })))
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_stretch()
            .child(
                div()
                    .w(px(3.))
                    .my(px(4.))
                    .ml(px(4.))
                    .rounded(rem(99.))
                    .bg(rgba(bar_col)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .px(rem(7.))
                    .py(rem(3.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(
                        div()
                            .font_family(FONT_UI)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(rem(12.))
                            .line_height(rem(14.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(rgba(title_col))
                            .child(ev.title.clone()),
                    )
                    .when(h >= 34.0, |el| {
                        el.child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(rem(10.5))
                                .line_height(rem(13.))
                                .text_color(rgba(t.text_muted))
                                .child(time_str),
                        )
                    }),
            );

        if let Some(ref root) = root_for_clicks {
            let root_c = root.clone();
            let src = ev.source.clone();
            let title_c = ev.title.clone();
            let sched_c = ev.schedule.clone();
            let chk = ev.checkable;
            let chkd = ev.checked;
            blk = blk
                .cursor_pointer()
                .hover(|s| s.bg(rgba(with_alpha(t.accent, 0.24))))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let _ = root_c.update(cx, |r, cx| match &src {
                        EventSource::NoteBlock { meeting_id, .. } => {
                            r.open_or_focus(TabTarget::Meeting(*meeting_id), cx);
                        }
                        EventSource::Standalone(_) => {
                            r.open_event_modal(
                                src.clone(),
                                title_c.clone(),
                                sched_c.clone(),
                                chk,
                                chkd,
                                cx,
                            );
                        }
                    });
                    cx.stop_propagation();
                });
        }
        grid = grid.child(blk);
    }

    // Active preview block (Image 2 highlighted dashed accent block!)
    if let Some((ptitle, pst, pet)) = preview_block {
        let sm = pst.hour() as f32 * 60.0 + pst.minute() as f32;
        let em = pet
            .map(|et| et.hour() as f32 * 60.0 + et.minute() as f32)
            .unwrap_or(sm + 45.0)
            .max(sm + 30.0);
        let top = ((sm - start_mins).max(0.0) / 60.0) * px_per_hour;
        let h = (((em - sm) / 60.0) * px_per_hour).max(30.0);
        let time_label = if let Some(et) = pet {
            format!("{} – {}", format_12h(pst), format_12h(et))
        } else {
            format_12h(pst)
        };
        let display_title = if ptitle.trim().is_empty() {
            "New event".to_string()
        } else {
            ptitle.to_string()
        };

        grid = grid.child(
            div()
                .absolute()
                .left(px(6.))
                .right(px(4.))
                .top(px(top + 1.0))
                .h(px((h - 2.0).max(28.0)))
                .rounded(rem(7.))
                .bg(rgba(with_alpha(t.accent, 0.22)))
                .border(px(1.5))
                .border_color(rgba(t.accent))
                .overflow_hidden()
                .flex()
                .flex_row()
                .items_stretch()
                .child(
                    div()
                        .w(px(3.))
                        .my(px(4.))
                        .ml(px(4.))
                        .rounded(rem(99.))
                        .bg(rgba(t.accent)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .px(rem(7.))
                        .py(rem(3.))
                        .flex()
                        .flex_col()
                        .justify_center()
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(rem(12.))
                                .line_height(rem(14.))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(rgba(t.accent_text))
                                .child(display_title),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(rem(10.5))
                                .line_height(rem(13.))
                                .text_color(rgba(t.accent_text_muted))
                                .child(time_label),
                        ),
                ),
        );
    }

    // Left time gutter
    let mut gutter = div().relative().w(rem(42.)).h(px(height_px)).flex_shrink_0();
    for h in min_hour..=max_hour {
        let y = (h - min_hour) as f32 * px_per_hour;
        let label = format!("{:02}:00", h % 24);
        gutter = gutter.child(
            div()
                .absolute()
                .right(rem(6.))
                .top(px((y - 6.0).max(0.0)))
                .font_family(FONT_MONO)
                .text_size(rem(10.))
                .text_color(rgba(t.text_faint))
                .child(label),
        );
    }
    if is_today {
        let now_m = now.hour() as f32 * 60.0 + now.minute() as f32;
        if now_m >= start_mins && now_m <= max_hour as f32 * 60.0 {
            let y = (now_m - start_mins) / 60.0 * px_per_hour;
            gutter = gutter.child(
                div()
                    .absolute()
                    .right(rem(6.))
                    .top(px((y - 6.0).max(0.0)))
                    .px(px(2.))
                    .rounded(px(3.))
                    .bg(rgba(t.bg_elevated))
                    .font_family(FONT_MONO)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(rem(10.))
                    .text_color(rgba(t.error))
                    .child(format!("{:02}:{:02}", now.hour(), now.minute())),
            );
        }
    }

    div()
        .w_full()
        .flex()
        .flex_row()
        .items_start()
        .child(gutter)
        .child(grid)
        .into_any_element()
}

/// Centered Calendar & Time-Block Popup Modal for creating/editing any Event or Todo schedule.
#[allow(dead_code)]
pub fn render_event_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    state: &EventModalState,
    all_scheduled: &[HomeEventItem],
) -> AnyElement {
    let p = state.progress.clamp(0.0, 1.0);
    let now = Local::now();
    let today = now.date_naive();

    // Other scheduled events on `state.start_date` for the live Day Timeline preview
    let day_events: Vec<&HomeEventItem> = all_scheduled
        .iter()
        .filter(|e| {
            state.source.as_ref() != Some(&e.source)
                && e.schedule
                    .as_ref()
                    .is_some_and(|s| s.occurs_on(state.start_date))
        })
        .collect();

    let preview_block = if state.has_date && state.has_time {
        NaiveTime::from_hms_opt(state.start_hour, state.start_min, 0).map(|st| {
            let et = if state.has_end_time {
                NaiveTime::from_hms_opt(state.end_hour, state.end_min, 0)
            } else {
                None
            };
            (state.title.as_str(), st, et)
        })
    } else {
        None
    };

    let month_first = NaiveDate::from_ymd_opt(state.view_year, state.view_month, 1).unwrap_or(today);
    let month_label = month_first.format("%B %Y").to_string();
    let first_wd = month_first.weekday().num_days_from_monday() as i64;
    let grid_start = month_first - Duration::days(first_wd);

    let start_time_str = NaiveTime::from_hms_opt(state.start_hour, state.start_min, 0)
        .map(format_12h)
        .unwrap_or_else(|| "9:00 AM".into());
    let end_time_str = NaiveTime::from_hms_opt(state.end_hour, state.end_min, 0)
        .map(format_12h)
        .unwrap_or_else(|| "10:00 AM".into());

    let is_note_backed = matches!(state.source, Some(EventSource::NoteBlock { .. }));
    let is_existing_standalone = matches!(state.source, Some(EventSource::Standalone(_)));

    let root_bg = root.clone();
    let root_close = root.clone();
    let root_cancel = root.clone();
    let root_save = root.clone();
    let root_clear = root.clone();
    let root_del = root.clone();
    let root_open_note = root.clone();
    let root_chk_tog = root.clone();
    let root_prev_m = root.clone();
    let root_next_m = root.clone();
    let root_range = root.clone();
    let root_q_today = root.clone();
    let root_q_tmrw = root.clone();
    let root_q_week = root.clone();
    let root_time_tog = root.clone();
    let root_st_dec = root.clone();
    let root_st_inc = root.clone();
    let root_et_tog = root.clone();
    let root_et_dec = root.clone();
    let root_et_inc = root.clone();

    deferred(
        div()
            .id("event-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .p(px(16.))
            .bg(rgba(with_alpha(
                0x000000ff,
                (if t.is_dark() { 0.22 } else { 0.12 }) * p,
            )))
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let _ = root_bg.update(cx, |r, cx| r.close_event_modal(cx));
                cx.stop_propagation();
            })
            .child(
                div()
                    .id("event-modal-card")
                    .w_full()
                    .max_w(rem(660.))
                    .max_h_full()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .rounded(rem(16.))
                    .bg(rgba(t.bg_canvas))
                    .border_1()
                    .border_color(rgba(t.border_color))
                    .opacity(p)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    // Header: Title input + Checkable toggle + Close
                    .child(
                        div()
                            .w_full()
                            .flex_shrink_0()
                            .px(rem(18.))
                            .py(rem(14.))
                            .border_b_1()
                            .border_color(rgba(t.border_subtle))
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(rem(10.))
                            .child(
                                svg()
                                    .data(CAL_ICON_SVG)
                                    .w(rem(16.))
                                    .h(rem(16.))
                                    .flex_shrink_0()
                                    .text_color(rgba(t.accent)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .h(rem(26.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .child(render_text_field_content(
                                        "evt-modal-title-field",
                                        t,
                                        &state.title,
                                        "Event title",
                                        15.0,
                                        true,
                                        true,
                                        {
                                            let root = root.clone();
                                            move |x, clicks, shift, window, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.event_modal_title_mouse_down(
                                                        x, clicks, shift, window, cx,
                                                    );
                                                });
                                            }
                                        },
                                        {
                                            let root = root.clone();
                                            move |x, window, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.event_modal_title_mouse_move(x, window, cx);
                                                });
                                            }
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id("evt-modal-chk-toggle")
                                    .h(rem(24.))
                                    .px(rem(8.))
                                    .rounded(rem(6.))
                                    .bg(rgba(if state.checkable {
                                        t.accent_bg
                                    } else {
                                        t.bg_sunken
                                    }))
                                    .border_1()
                                    .border_color(rgba(if state.checkable {
                                        t.accent_border
                                    } else {
                                        t.border_subtle
                                    }))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .font_family(FONT_UI)
                                    .text_size(rem(11.5))
                                    .text_color(rgba(if state.checkable {
                                        t.accent_text
                                    } else {
                                        t.text_muted
                                    }))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = root_chk_tog.update(cx, |r, cx| {
                                            if let Some(m) = r.event_modal.as_mut() {
                                                m.checkable = !m.checkable;
                                            }
                                            cx.notify();
                                        });
                                        cx.stop_propagation();
                                    })
                                    .child("Checkbox"),
                            )
                            .child(
                                div()
                                    .id("evt-modal-close")
                                    .w(rem(26.))
                                    .h(rem(26.))
                                    .rounded(rem(7.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgba(t.bg_hover)))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ =
                                            root_close.update(cx, |r, cx| r.close_event_modal(cx));
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        svg()
                                            .data(CLOSE_SVG)
                                            .w(rem(15.))
                                            .h(rem(15.))
                                            .text_color(rgba(t.text_muted)),
                                    ),
                            ),
                    )
                    // Body: Left Calendar + Time controls | Right Live Day Timeline (vertically scrollable + wraps on narrow viewports)
                    .child(
                        div()
                            .id("event-modal-body-scroll")
                            .flex_1()
                            .min_h(px(0.))
                            .w_full()
                            .overflow_y_scroll()
                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_stretch()
                                    // Left column: Month picker + Date Range + Time controls
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(rem(260.))
                                            .max_w_full()
                                            .p(rem(16.))
                                            .border_r_1()
                                            .border_color(rgba(t.border_subtle))
                                            .flex()
                                            .flex_col()
                                            .gap(rem(12.))
                                    // Month navigation + Range toggle
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(4.))
                                                    .child(
                                                        div()
                                                            .id("evt-cal-prev-m")
                                                            .w(rem(24.))
                                                            .h(rem(24.))
                                                            .rounded(rem(6.))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_prev_m.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            if let Some(m) =
                                                                                r.event_modal.as_mut()
                                                                            {
                                                                                m.shift_month(-1);
                                                                            }
                                                                            cx.notify();
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(
                                                                svg()
                                                                    .data(CHEVRON_LEFT_SVG)
                                                                    .w(rem(13.))
                                                                    .h(rem(13.))
                                                                    .text_color(rgba(t.text_muted)),
                                                            ),
                                                    )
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
                                                            .id("evt-cal-next-m")
                                                            .w(rem(24.))
                                                            .h(rem(24.))
                                                            .rounded(rem(6.))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_next_m.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            if let Some(m) =
                                                                                r.event_modal.as_mut()
                                                                            {
                                                                                m.shift_month(1);
                                                                            }
                                                                            cx.notify();
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(
                                                                svg()
                                                                    .data(CHEVRON_RIGHT_SVG)
                                                                    .w(rem(13.))
                                                                    .h(rem(13.))
                                                                    .text_color(rgba(t.text_muted)),
                                                            ),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id("evt-cal-range-toggle")
                                                    .h(rem(22.))
                                                    .px(rem(7.))
                                                    .rounded(rem(6.))
                                                    .bg(rgba(if state.range_mode {
                                                        t.accent_bg
                                                    } else {
                                                        t.bg_sunken
                                                    }))
                                                    .border_1()
                                                    .border_color(rgba(if state.range_mode {
                                                        t.accent_border
                                                    } else {
                                                        t.border_subtle
                                                    }))
                                                    .flex()
                                                    .items_center()
                                                    .cursor_pointer()
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(11.))
                                                    .text_color(rgba(if state.range_mode {
                                                        t.accent_text
                                                    } else {
                                                        t.text_muted
                                                    }))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            let _ = root_range.update(cx, |r, cx| {
                                                                if let Some(m) =
                                                                    r.event_modal.as_mut()
                                                                {
                                                                    m.range_mode = !m.range_mode;
                                                                    if !m.range_mode {
                                                                        m.end_date = None;
                                                                    }
                                                                }
                                                                cx.notify();
                                                            });
                                                            cx.stop_propagation();
                                                        },
                                                    )
                                                    .child("Range"),
                                            ),
                                    )
                                    // Weekday labels
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .flex_row()
                                            .children(["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map(
                                                |wd| {
                                                    div()
                                                        .flex_1()
                                                        .flex()
                                                        .justify_center()
                                                        .font_family(FONT_UI)
                                                        .text_size(rem(10.5))
                                                        .text_color(rgba(t.text_faint))
                                                        .child(wd)
                                                },
                                            )),
                                    )
                                    // 6x7 day grid
                                    .child(
                                        div().w_full().flex().flex_col().gap(px(2.)).children(
                                            (0..6).map(|week| {
                                                let root_w = root.clone();
                                                div().w_full().flex().flex_row().gap(px(2.)).children(
                                                    (0..7).map(move |dow| {
                                                        let cell_date =
                                                            grid_start + Duration::days(week * 7 + dow);
                                                        let in_month =
                                                            cell_date.month() == state.view_month;
                                                        let is_start = state.has_date
                                                            && cell_date == state.start_date;
                                                        let is_end = state.has_date
                                                            && state.end_date == Some(cell_date);
                                                        let in_range = state.has_date
                                                            && state.end_date.is_some_and(|ed| {
                                                                cell_date > state.start_date
                                                                    && cell_date < ed
                                                            });
                                                        let is_cell_today = cell_date == today;
                                                        let root_d = root_w.clone();

                                                        let bg = if is_start || is_end {
                                                            t.accent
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
                                                            .id(format!(
                                                                "evt-day-{}-{}",
                                                                week, dow
                                                            ))
                                                            .flex_1()
                                                            .h(rem(28.))
                                                            .rounded(rem(7.))
                                                            .bg(rgba(bg))
                                                            .when(
                                                                is_cell_today
                                                                    && !is_start
                                                                    && !is_end,
                                                                |el| {
                                                                    el.border_1().border_color(
                                                                        rgba(t.accent_border),
                                                                    )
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
                                                                FontWeight::SEMIBOLD
                                                            } else {
                                                                FontWeight::NORMAL
                                                            })
                                                            .text_size(rem(12.))
                                                            .text_color(rgba(fg))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_d.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            if let Some(m) =
                                                                                r.event_modal.as_mut()
                                                                            {
                                                                                m.pick_date(
                                                                                    cell_date,
                                                                                );
                                                                            }
                                                                            cx.notify();
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(cell_date.day().to_string())
                                                    }),
                                                )
                                            }),
                                        ),
                                    )
                                    // Quick date presets
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap(rem(6.))
                                            .child(render_quick_pill(
                                                t,
                                                "evt-q-today",
                                                "Today",
                                                move |r, cx| {
                                                    if let Some(m) = r.event_modal.as_mut() {
                                                        m.range_mode = false;
                                                        m.pick_date(today);
                                                    }
                                                    cx.notify();
                                                },
                                                root_q_today,
                                            ))
                                            .child(render_quick_pill(
                                                t,
                                                "evt-q-tmrw",
                                                "Tomorrow",
                                                move |r, cx| {
                                                    if let Some(m) = r.event_modal.as_mut() {
                                                        m.range_mode = false;
                                                        m.pick_date(today + Duration::days(1));
                                                    }
                                                    cx.notify();
                                                },
                                                root_q_tmrw,
                                            ))
                                            .child(render_quick_pill(
                                                t,
                                                "evt-q-week",
                                                "+1 week",
                                                move |r, cx| {
                                                    if let Some(m) = r.event_modal.as_mut() {
                                                        m.range_mode = false;
                                                        m.pick_date(today + Duration::days(7));
                                                    }
                                                    cx.notify();
                                                },
                                                root_q_week,
                                            )),
                                    )
                                    // Time & Time Range controls
                                    .child(
                                        div()
                                            .pt(rem(8.))
                                            .border_t_1()
                                            .border_color(rgba(t.border_subtle))
                                            .flex()
                                            .flex_col()
                                            .gap(rem(8.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(12.))
                                                            .text_color(rgba(t.text_secondary))
                                                            .child("Time"),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("evt-time-toggle")
                                                            .h(rem(22.))
                                                            .px(rem(8.))
                                                            .rounded(rem(6.))
                                                            .bg(rgba(if state.has_time {
                                                                t.accent_bg
                                                            } else {
                                                                t.bg_sunken
                                                            }))
                                                            .border_1()
                                                            .border_color(rgba(if state.has_time {
                                                                t.accent_border
                                                            } else {
                                                                t.border_subtle
                                                            }))
                                                            .flex()
                                                            .items_center()
                                                            .cursor_pointer()
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(11.))
                                                            .text_color(rgba(if state.has_time {
                                                                t.accent_text
                                                            } else {
                                                                t.text_muted
                                                            }))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_time_tog.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            if let Some(m) =
                                                                                r.event_modal.as_mut()
                                                                            {
                                                                                m.has_time =
                                                                                    !m.has_time;
                                                                                if m.has_time {
                                                                                    m.has_date =
                                                                                        true;
                                                                                }
                                                                            }
                                                                            cx.notify();
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(if state.has_time {
                                                                "Timed"
                                                            } else {
                                                                "All day"
                                                            }),
                                                    ),
                                            )
                                            .when(state.has_time, |el| {
                                                el.child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(rem(6.))
                                                        .child(render_time_stepper(
                                                            t,
                                                            "evt-st",
                                                            &start_time_str,
                                                            root_st_dec,
                                                            root_st_inc,
                                                            true,
                                                        ))
                                                        .child(if state.has_end_time {
                                                            render_time_stepper(
                                                                t,
                                                                "evt-et",
                                                                &end_time_str,
                                                                root_et_dec,
                                                                root_et_inc,
                                                                false,
                                                            )
                                                        } else {
                                                            div()
                                                                .id("evt-add-end-time")
                                                                .h(rem(26.))
                                                                .px(rem(8.))
                                                                .rounded(rem(6.))
                                                                .bg(rgba(t.bg_sunken))
                                                                .border_1()
                                                                .border_color(rgba(
                                                                    t.border_subtle,
                                                                ))
                                                                .flex()
                                                                .items_center()
                                                                .cursor_pointer()
                                                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                                                .font_family(FONT_UI)
                                                                .text_size(rem(11.5))
                                                                .text_color(rgba(t.text_muted))
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    move |_, _, cx| {
                                                                        let _ = root_et_tog.update(
                                                                            cx,
                                                                            |r, cx| {
                                                                                if let Some(m) = r
                                                                                    .event_modal
                                                                                    .as_mut()
                                                                                {
                                                                                    m.has_end_time =
                                                                                        true;
                                                                                }
                                                                                cx.notify();
                                                                            },
                                                                        );
                                                                        cx.stop_propagation();
                                                                    },
                                                                )
                                                                .child("+ End time")
                                                                .into_any_element()
                                                        }),
                                                )
                                            }),
                                    ),
                            )
                            // Right column: Live Day Timeline preview (Image 2)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(rem(240.))
                                    .max_w_full()
                                    .p(rem(16.))
                                    .bg(rgba(t.bg_canvas))
                                    .flex()
                                    .flex_col()
                                    .gap(rem(10.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_size(rem(12.5))
                                                    .text_color(rgba(t.text_primary))
                                                    .child(
                                                        state
                                                            .start_date
                                                            .format("%A, %b %-d")
                                                            .to_string(),
                                                    ),
                                            )
                                            .when_some(
                                                state.to_schedule(),
                                                |el, sched| {
                                                    el.child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .text_size(rem(10.5))
                                                            .text_color(rgba(t.accent_text_muted))
                                                            .child(sched.format_chip(today)),
                                                    )
                                                },
                                            ),
                                    )
                                    .child(render_day_timeline(
                                        t,
                                        None,
                                        state.start_date,
                                        now,
                                        &day_events,
                                        preview_block,
                                        290.0,
                                    )),
                            ),
                        ),
                    )
                    // Footer bar
                    .child(
                        div()
                            .w_full()
                            .flex_shrink_0()
                            .px(rem(18.))
                            .py(rem(12.))
                            .border_t_1()
                            .border_color(rgba(t.border_subtle))
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(rem(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(8.))
                                    .when(is_note_backed, |el| {
                                        el.child(
                                            div()
                                                .id("evt-modal-open-note")
                                                .h(rem(28.))
                                                .px(rem(10.))
                                                .rounded(rem(7.))
                                                .bg(rgba(t.bg_sunken))
                                                .border_1()
                                                .border_color(rgba(t.border_color))
                                                .flex()
                                                .items_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                                .font_family(FONT_UI)
                                                .text_size(rem(12.))
                                                .text_color(rgba(t.text_secondary))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |_, _, cx| {
                                                        let _ = root_open_note.update(cx, |r, cx| {
                                                            r.open_event_modal_source_note(cx);
                                                        });
                                                        cx.stop_propagation();
                                                    },
                                                )
                                                .child("Open note"),
                                        )
                                    })
                                    .when(state.has_date && state.checkable, |el| {
                                        el.child(
                                            div()
                                                .id("evt-modal-clear-date")
                                                .h(rem(28.))
                                                .px(rem(10.))
                                                .rounded(rem(7.))
                                                .flex()
                                                .items_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                                .font_family(FONT_UI)
                                                .text_size(rem(12.))
                                                .text_color(rgba(t.text_muted))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |_, _, cx| {
                                                        let _ = root_clear.update(cx, |r, cx| {
                                                            if let Some(m) = r.event_modal.as_mut()
                                                            {
                                                                m.has_date = false;
                                                                m.has_time = false;
                                                                m.end_date = None;
                                                            }
                                                            r.save_event_modal(cx);
                                                        });
                                                        cx.stop_propagation();
                                                    },
                                                )
                                                .child("Clear date"),
                                        )
                                    })
                                    .when(is_existing_standalone, |el| {
                                        el.child(
                                            div()
                                                .id("evt-modal-delete")
                                                .h(rem(28.))
                                                .px(rem(10.))
                                                .rounded(rem(7.))
                                                .flex()
                                                .items_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                                .font_family(FONT_UI)
                                                .text_size(rem(12.))
                                                .text_color(rgba(t.error))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |_, _, cx| {
                                                        let _ = root_del.update(cx, |r, cx| {
                                                            r.open_delete_event_modal(cx);
                                                        });
                                                        cx.stop_propagation();
                                                    },
                                                )
                                                .child("Delete"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(8.))
                                    .child(
                                        div()
                                            .id("evt-modal-cancel")
                                            .h(rem(28.))
                                            .px(rem(12.))
                                            .rounded(rem(7.))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                            .font_family(FONT_UI)
                                            .text_size(rem(12.5))
                                            .text_color(rgba(t.text_secondary))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = root_cancel
                                                    .update(cx, |r, cx| r.close_event_modal(cx));
                                                cx.stop_propagation();
                                            })
                                            .child("Cancel"),
                                    )
                                    .child(
                                        div()
                                            .id("evt-modal-save")
                                            .h(rem(28.))
                                            .px(rem(14.))
                                            .rounded(rem(7.))
                                            .bg(rgba(t.accent))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .hover(|s| s.opacity(0.9))
                                            .font_family(FONT_UI)
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_size(rem(12.5))
                                            .text_color(rgba(0xFFFFFFff))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = root_save
                                                    .update(cx, |r, cx| r.save_event_modal(cx));
                                                cx.stop_propagation();
                                            })
                                            .child("Save"),
                                    ),
                            ),
                    ),
            ),
    )
    .with_priority(1050)
    .into_any_element()
}

#[allow(dead_code)]
fn render_quick_pill(
    t: &Theme,
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&mut RootView, &mut gpui::Context<RootView>) + 'static,
    root: WeakEntity<RootView>,
) -> AnyElement {
    div()
        .id(id)
        .h(rem(22.))
        .px(rem(8.))
        .rounded(rem(6.))
        .bg(rgba(t.bg_sunken))
        .border_1()
        .border_color(rgba(t.border_subtle))
        .flex()
        .items_center()
        .cursor_pointer()
        .hover(|s| s.bg(rgba(t.bg_hover)))
        .font_family(FONT_UI)
        .text_size(rem(11.))
        .text_color(rgba(t.text_secondary))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root.update(cx, |r, cx| on_click(r, cx));
            cx.stop_propagation();
        })
        .child(label)
        .into_any_element()
}

#[allow(dead_code)]
fn render_time_stepper(
    t: &Theme,
    id_prefix: &'static str,
    label: &str,
    root_dec: WeakEntity<RootView>,
    root_inc: WeakEntity<RootView>,
    is_start: bool,
) -> AnyElement {
    div()
        .h(rem(26.))
        .rounded(rem(6.))
        .bg(rgba(t.bg_sunken))
        .border_1()
        .border_color(rgba(t.border_subtle))
        .flex()
        .flex_row()
        .items_center()
        .child(
            div()
                .id(format!("{id_prefix}-dec"))
                .w(rem(22.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(rgba(t.bg_hover)))
                .font_family(FONT_MONO)
                .text_size(rem(12.))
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
                .px(rem(6.))
                .font_family(FONT_MONO)
                .text_size(rem(11.5))
                .text_color(rgba(t.text_primary))
                .child(label.to_string()),
        )
        .child(
            div()
                .id(format!("{id_prefix}-inc"))
                .w(rem(22.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(rgba(t.bg_hover)))
                .font_family(FONT_MONO)
                .text_size(rem(12.))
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
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::EventSource;

    fn make_event(
        id: i64,
        schedule_tag: Option<&str>,
        container_name: Option<&str>,
    ) -> HomeEventItem {
        HomeEventItem {
            source: EventSource::Standalone(id),
            title: format!("Event {id}"),
            schedule: schedule_tag.and_then(EventSchedule::parse),
            checkable: false,
            checked: false,
            meeting_title: None,
            container_name: container_name.map(ToString::to_string),
            container_color: None,
        }
    }

    #[test]
    fn compute_day_events_height_matches_compute_home_events_height() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let other = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let scheduled = vec![
            make_event(1, Some("2026-12-24 09:00"), Some("Work")),
            make_event(2, Some("2026-12-24 10:00"), None),
            make_event(3, Some("2026-12-24 11:00"), Some("Personal")),
            make_event(4, Some("2026-12-24 12:00"), Some("Work")),
            make_event(5, Some("2026-12-24 13:00"), Some("Work")),
            make_event(6, Some("2026-12-24 14:00"), Some("Work")),
            make_event(7, Some("2026-12-26 10:00"), Some("Work")),
        ];

        for target_day in [day, other] {
            let filtered: Vec<&HomeEventItem> = scheduled
                .iter()
                .filter(|e| e.schedule.as_ref().is_some_and(|s| s.occurs_on(target_day)))
                .collect();
            assert_eq!(
                compute_day_events_height(&filtered),
                compute_home_events_height(target_day, &scheduled)
            );
        }
        assert_eq!(compute_day_events_height(&[]), 46.0);
    }

    #[test]
    fn compute_week_event_presence_matches_occurs_on() {
        let week_start = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(); // Monday
        let scheduled = vec![
            // Ends before week
            make_event(1, Some("2026-12-18..2026-12-20"), None),
            // Starts before week, overlaps Mon-Tue
            make_event(2, Some("2026-12-19..2026-12-22"), None),
            // Single-day on Thu
            make_event(3, Some("2026-12-24 15:00"), None),
            // Spans Sat into next week
            make_event(4, Some("2026-12-26..2026-12-30"), None),
            // Starts after week
            make_event(5, Some("2026-12-28"), None),
            // Unscheduled item
            make_event(6, None, None),
        ];

        let actual = compute_week_event_presence(week_start, &scheduled);
        let mut expected = [false; 7];
        for offset in 0..7 {
            let d = week_start + Duration::days(offset);
            expected[offset as usize] = scheduled
                .iter()
                .any(|e| e.schedule.as_ref().is_some_and(|s| s.occurs_on(d)));
        }
        assert_eq!(actual, expected);
        assert_eq!(actual, [true, true, false, true, false, true, true]);

        // Full-week span should set all 7 days to true.
        let full_week = vec![make_event(7, Some("2026-12-15..2027-01-05"), None)];
        assert_eq!(compute_week_event_presence(week_start, &full_week), [true; 7]);
    }

    #[test]
    fn home_events_beyond_five_grow_raw_height_and_bound_scroll_viewport() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let events: Vec<HomeEventItem> = (1..=8)
            .map(|i| make_event(i, Some(&format!("2026-12-24 {:02}:00", 8 + i)), Some("Work")))
            .collect();
        let five: Vec<&HomeEventItem> = events.iter().take(5).collect();
        let eight: Vec<&HomeEventItem> = events.iter().collect();

        let raw_five = compute_day_events_raw_height(&five);
        let raw_eight = compute_day_events_raw_height(&eight);
        assert!(
            raw_eight > raw_five,
            "raw height must include events past 5 (five={raw_five}, eight={raw_eight})"
        );
        assert!(raw_eight > HOME_EVENTS_MAX_VISIBLE_HEIGHT_REM);
        assert_eq!(
            compute_day_events_height(&eight),
            HOME_EVENTS_MAX_VISIBLE_HEIGHT_REM
        );
        assert_eq!(
            compute_home_events_height(day, &events),
            HOME_EVENTS_MAX_VISIBLE_HEIGHT_REM
        );
    }
}
