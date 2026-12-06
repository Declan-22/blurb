//! Home, Space, Folder, and Models pages.
//! - Home: clean, header-less compact list of notes grouped by Today / Yesterday / Weekly ranges.
//! - Folder: Granola-style left-aligned icon + serif title, description, [Notes] + [+ Add notes] bar, compact note list.
//! - Space: centered icon + serif title + subtitle, [Notes] + [+ Add notes] bar, compact note list.

use chrono::{Datelike, Duration, Local, TimeZone};
use gpui::{AnyElement, FontWeight, MouseButton, WeakEntity, div, prelude::*, px, rgba, svg};

use super::root::RootView;
use crate::icons::{
    CUSTOM_ICON_COLORS, CUSTOM_ICON_KEYS, ICON_CPU, ICON_NOTE, ICON_PLUS, icon_by_name,
};
use crate::persist::{FolderRecord, MeetingRecord, SpaceRecord, TabTarget};
use crate::theme::{FONT_MONO, FONT_SERIF, FONT_UI, Theme, rem, with_alpha};

fn date_bucket_label(timestamp_secs: i64) -> String {
    let today = Local::now().date_naive();
    let dt = Local
        .timestamp_opt(timestamp_secs, 0)
        .single()
        .unwrap_or_else(Local::now);
    let date = dt.date_naive();
    if date == today {
        return "Today".into();
    }
    if date == today - Duration::days(1) {
        return "Yesterday".into();
    }
    let days_from_mon = date.weekday().num_days_from_monday() as i64;
    let week_start = date - Duration::days(days_from_mon);
    let week_end = week_start + Duration::days(6);
    format!(
        "{} – {}",
        week_start.format("%b %-d"),
        week_end.format("%b %-d")
    )
}

fn format_meeting_time(timestamp_secs: i64) -> String {
    let dt = Local
        .timestamp_opt(timestamp_secs, 0)
        .single()
        .unwrap_or_else(Local::now);
    let today = Local::now().date_naive();
    if dt.date_naive() == today {
        dt.format("%-I:%M %p").to_string()
    } else {
        dt.format("%b %-d").to_string()
    }
}

pub enum CollectionKind<'a> {
    Home,
    Space(&'a SpaceRecord, usize),
    Folder(&'a FolderRecord, &'a str),
}

pub fn render_collection_page(
    t: &Theme,
    root: WeakEntity<RootView>,
    kind: CollectionKind<'_>,
    meetings: &[MeetingRecord],
    icon_picker_open: bool,
) -> AnyElement {
    let t_copy = *t;

    let mut groups: Vec<(String, Vec<&MeetingRecord>)> = Vec::new();
    for m in meetings {
        let label = date_bucket_label(m.created_at);
        if let Some(last) = groups.last_mut().filter(|(l, _)| *l == label) {
            last.1.push(m);
        } else {
            groups.push((label, vec![m]));
        }
    }

    let mut inner = div()
        .w_full()
        .max_w(rem(680.))
        .flex()
        .flex_col();

    match kind {
        CollectionKind::Home => {
            // Home has NO header, NO icon, NO subtitle — literally just the compact notes list.
        }
        CollectionKind::Folder(fl, space_name) => {
            // Granola Folder layout: left-aligned icon + serif title, subtle description, [Notes] + [+ Add notes] bar.
            let icon_color = if fl.color == 0 {
                t.text_secondary
            } else {
                fl.color
            };
            inner = inner
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(10.))
                        .child(
                            div()
                                .id("collection-icon-badge")
                                .w(rem(32.))
                                .h(rem(32.))
                                .rounded(rem(8.))
                                .bg(rgba(with_alpha(icon_color, 0.16)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(rgba(with_alpha(icon_color, 0.24))))
                                .on_mouse_down(MouseButton::Left, {
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| r.toggle_icon_picker(cx));
                                        cx.stop_propagation();
                                    }
                                })
                                .child(
                                    svg()
                                        .data(icon_by_name(&fl.icon))
                                        .w(rem(17.))
                                        .h(rem(17.))
                                        .text_color(rgba(icon_color)),
                                ),
                        )
                        .child(
                            div()
                                .font_family(FONT_SERIF)
                                .font_weight(FontWeight::BOLD)
                                .text_size(rem(26.))
                                .text_color(rgba(t.text_primary))
                                .child(fl.name.clone()),
                        ),
                )
                .when(icon_picker_open, |el| {
                    el.child(render_icon_customizer(
                        &t_copy,
                        root.clone(),
                        false,
                        fl.id,
                        &fl.icon,
                        fl.color,
                    ))
                })
                .child(
                    div()
                        .mt(rem(6.))
                        .font_family(FONT_UI)
                        .text_size(rem(13.))
                        .text_color(rgba(t.text_muted))
                        .child(format!("Add description · {space_name}")),
                )
                .child(render_notes_action_bar(t, root.clone(), "+ Add notes"));
        }
        CollectionKind::Space(sp, folder_count) => {
            let icon_color = if sp.color == 0 {
                t.text_secondary
            } else {
                sp.color
            };
            inner = inner
                .items_center()
                .child(
                    div()
                        .id("collection-icon-badge")
                        .w(rem(34.))
                        .h(rem(34.))
                        .rounded(rem(9.))
                        .bg(rgba(with_alpha(icon_color, 0.15)))
                        .border_1()
                        .border_color(rgba(t.border_color))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.border_color(rgba(t.border_strong)))
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| r.toggle_icon_picker(cx));
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            svg()
                                .data(icon_by_name(&sp.icon))
                                .w(rem(17.))
                                .h(rem(17.))
                                .text_color(rgba(icon_color)),
                        ),
                )
                .when(icon_picker_open, |el| {
                    el.child(render_icon_customizer(
                        &t_copy,
                        root.clone(),
                        true,
                        sp.id,
                        &sp.icon,
                        sp.color,
                    ))
                })
                .child(
                    div()
                        .mt(rem(10.))
                        .font_family(FONT_SERIF)
                        .font_weight(FontWeight::BOLD)
                        .text_size(rem(26.))
                        .text_color(rgba(t.text_primary))
                        .child(sp.name.clone()),
                )
                .child(
                    div()
                        .mt(rem(4.))
                        .font_family(FONT_UI)
                        .text_size(rem(12.5))
                        .text_color(rgba(t.text_muted))
                        .child(format!(
                            "{} · {} {}",
                            if sp.description.is_empty() {
                                "Private space"
                            } else {
                                &sp.description
                            },
                            folder_count,
                            if folder_count == 1 { "folder" } else { "folders" }
                        )),
                )
                .child(render_notes_action_bar(t, root.clone(), "+ Add notes"));
        }
    }

    // Compact grouped notes list
    let list = div()
        .mt(rem(12.))
        .w_full()
        .flex()
        .flex_col()
        .gap(rem(14.))
        .when(groups.is_empty(), |el| {
            el.child(
                div()
                    .py(rem(24.))
                    .font_family(FONT_UI)
                    .text_size(rem(13.))
                    .text_color(rgba(t.text_muted))
                    .child("No notes yet."),
            )
        })
        .children(groups.into_iter().map(|(bucket, items)| {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(rem(2.))
                .child(
                    div()
                        .px(rem(8.))
                        .pb(rem(3.))
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(12.))
                        .text_color(rgba(t_copy.text_muted))
                        .child(bucket),
                )
                .children(items.into_iter().map(|m| {
                    let mid = m.id;
                    let is_solo = m.participants.trim().eq_ignore_ascii_case("me")
                        || m.participants.trim().is_empty();
                    let initial = m
                        .participants
                        .chars()
                        .next()
                        .unwrap_or('M')
                        .to_uppercase()
                        .to_string();
                    let time_str = format_meeting_time(m.created_at);

                    div()
                        .id(format!("meeting-row-{mid}"))
                        .w_full()
                        .px(rem(8.))
                        .py(rem(5.))
                        .rounded(rem(12.))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(10.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.open_or_focus(TabTarget::Meeting(mid), cx)
                                });
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            div()
                                .w(rem(30.))
                                .h(rem(30.))
                                .rounded(rem(8.))
                                .bg(rgba(t_copy.bg_sunken))
                                .border_1()
                                .border_color(rgba(t_copy.border_color))
                                .flex()
                                .items_center()
                                .justify_center()
                                .flex_shrink_0()
                                .when(is_solo, |el| {
                                    el.child(
                                        svg()
                                            .data(ICON_NOTE)
                                            .w(rem(16.))
                                            .h(rem(16.))
                                            .text_color(rgba(t_copy.text_secondary)),
                                    )
                                })
                                .when(!is_solo, |el| {
                                    el.font_family(FONT_SERIF)
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(rem(12.))
                                        .text_color(rgba(t_copy.text_secondary))
                                        .child(initial)
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .font_family(FONT_UI)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_size(rem(13.5))
                                        .line_height(rem(18.))
                                        .text_color(rgba(t_copy.text_primary))
                                        .child(m.title.clone()),
                                )
                                .child(
                                    div()
                                        .font_family(FONT_UI)
                                        .text_size(rem(12.))
                                        .line_height(rem(16.))
                                        .text_color(rgba(t_copy.text_muted))
                                        .child(m.participants.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .font_family(FONT_UI)
                                .text_size(rem(12.))
                                .text_color(rgba(t_copy.text_muted))
                                .child(time_str),
                        )
                }))
        }));

    div()
        .id("collection-page")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .bg(rgba(t.bg_canvas))
        .flex()
        .flex_col()
        .items_center()
        .px(rem(32.))
        .py(rem(24.))
        .child(inner.child(list))
        .into_any_element()
}

fn render_notes_action_bar(
    t: &Theme,
    root: WeakEntity<RootView>,
    add_label: &'static str,
) -> AnyElement {
    div()
        .mt(rem(20.))
        .w_full()
        .pb(rem(10.))
        .border_b_1()
        .border_color(rgba(t.border_color))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .px(rem(10.))
                .py(rem(4.))
                .rounded(rem(14.))
                .bg(rgba(t.bg_sunken))
                .border_1()
                .border_color(rgba(t.border_color))
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(6.))
                .child(
                    svg()
                        .data(ICON_NOTE)
                        .w(rem(13.))
                        .h(rem(13.))
                        .text_color(rgba(t.text_secondary)),
                )
                .child(
                    div()
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(12.5))
                        .text_color(rgba(t.text_primary))
                        .child("Notes"),
                ),
        )
        .child(
            div()
                .id("collection-new-meeting")
                .px(rem(11.))
                .py(rem(4.))
                .rounded(rem(14.))
                .bg(rgba(t.bg_elevated))
                .border_1()
                .border_color(rgba(t.border_color))
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(5.))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(t.bg_hover)))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| r.create_and_open_meeting(cx));
                    cx.stop_propagation();
                })
                .child(
                    svg()
                        .data(ICON_PLUS)
                        .w(rem(12.))
                        .h(rem(12.))
                        .text_color(rgba(t.text_secondary)),
                )
                .child(
                    div()
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(12.5))
                        .text_color(rgba(t.text_primary))
                        .child(add_label.trim_start_matches("+ ")),
                ),
        )
        .into_any_element()
}

fn render_icon_customizer(
    t: &Theme,
    root: WeakEntity<RootView>,
    is_space: bool,
    entity_id: i64,
    cur_icon: &str,
    cur_color: u32,
) -> AnyElement {
    let t_copy = *t;
    let cur_icon_owned = cur_icon.to_string();

    div()
        .mt(rem(10.))
        .p(rem(8.))
        .rounded(rem(10.))
        .bg(rgba(t.bg_canvas))
        .border_1()
        .border_color(rgba(t.border_color))
        .shadow(vec![t.shadow_lg()])
        .flex()
        .flex_col()
        .gap(rem(8.))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(rem(4.))
                .children(CUSTOM_ICON_KEYS.iter().map(|(key, _)| {
                    let key_s = (*key).to_string();
                    let active = cur_icon_owned == *key;
                    div()
                        .id(format!("pick-icon-{key}"))
                        .w(rem(26.))
                        .h(rem(26.))
                        .rounded(rem(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(rgba(if active {
                            t_copy.bg_active
                        } else {
                            0x00000000
                        }))
                        .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.set_custom_icon(is_space, entity_id, &key_s, cur_color, cx)
                                });
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            svg()
                                .data(icon_by_name(key))
                                .w(rem(15.))
                                .h(rem(15.))
                                .text_color(rgba(if cur_color == 0 {
                                    t_copy.text_primary
                                } else {
                                    cur_color
                                })),
                        )
                })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(rem(6.))
                .children(CUSTOM_ICON_COLORS.iter().copied().map(|col| {
                    let icon_keep = cur_icon_owned.clone();
                    let selected = cur_color == col;
                    div()
                        .id(format!("pick-col-{col:x}"))
                        .w(rem(16.))
                        .h(rem(16.))
                        .rounded(rem(99.))
                        .bg(rgba(col))
                        .cursor_pointer()
                        .when(selected, |el| {
                            el.border_2().border_color(rgba(t_copy.text_primary))
                        })
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.set_custom_icon(is_space, entity_id, &icon_keep, col, cx)
                                });
                                cx.stop_propagation();
                            }
                        })
                })),
        )
        .into_any_element()
}

pub fn render_models_page(
    t: &Theme,
    root: WeakEntity<RootView>,
    selected_asr: &str,
    selected_llm: &str,
) -> AnyElement {
    let asr_options = [
        (
            "moonshine-base",
            "Moonshine Base (ONNX)",
            "~140 MB RAM · MIT · DirectML / CoreML GPU",
            "Ultra-fast on short VAD speech chunks. Recommended for lowest recording RAM.",
        ),
        (
            "whisper-base-en",
            "Whisper base.en (whisper.cpp)",
            "~180 MB RAM · MIT · Vulkan / Metal GPU",
            "Battle-tested accuracy and punctuation via transcribe-rs whisper-cpp.",
        ),
        (
            "parakeet-tdt-0.6b",
            "Parakeet TDT 0.6B v2 (INT8 ONNX)",
            "~400 MB RAM · Apache 2.0 · DirectML / CoreML GPU",
            "Top-tier English transcription accuracy with fast streaming chunks.",
        ),
    ];

    let llm_options = [
        (
            "qwen3-0.6b-q4",
            "Qwen3-0.6B (Q4_K_M · /no_think)",
            "~400 MB file · ~600 MB peak RSS · Apache 2.0",
            "Strict <800 MB peak default. Unloads immediately after 3–5s enhancement.",
        ),
        (
            "qwen2.5-1.5b-q4",
            "Qwen2.5-1.5B-Instruct (Q4_K_M)",
            "~980 MB file · ~1.1 GB 5s burst · Apache 2.0",
            "Optional higher-quality burst profile for 16–32 GB machines; drops back under 100 MB when done.",
        ),
    ];

    div()
        .id("models-page")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .bg(rgba(t.bg_canvas))
        .flex()
        .flex_col()
        .items_center()
        .px(rem(32.))
        .py(rem(36.))
        .child(
            div()
                .w_full()
                .max_w(rem(680.))
                .flex()
                .flex_col()
                .gap(rem(22.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(10.))
                        .child(
                            div()
                                .w(rem(32.))
                                .h(rem(32.))
                                .rounded(rem(8.))
                                .bg(rgba(with_alpha(t.accent, 0.22)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .data(ICON_CPU)
                                        .w(rem(17.))
                                        .h(rem(17.))
                                        .text_color(rgba(t.text_primary)),
                                ),
                        )
                        .child(
                            div()
                                .font_family(FONT_SERIF)
                                .font_weight(FontWeight::BOLD)
                                .text_size(rem(26.))
                                .text_color(rgba(t.text_primary))
                                .child("Models"),
                        ),
                )
                .child(
                    div()
                        .p(rem(12.))
                        .rounded(rem(10.))
                        .bg(rgba(t.bg_elevated))
                        .border_1()
                        .border_color(rgba(t.border_color))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(render_stat_pill(t, "Idle App", "<100 MB"))
                        .child(render_stat_pill(t, "Recording (ASR)", "~180–320 MB"))
                        .child(render_stat_pill(t, "Enhancing (LLM)", "<800 MB peak"))
                        .child(render_stat_pill(t, "Network", "0 packets")),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(6.))
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(rem(13.))
                                .text_color(rgba(t.text_primary))
                                .child("Transcription Engine (transcribe-rs)"),
                        )
                        .children(asr_options.iter().map(|(id, name, meta, desc)| {
                            render_model_card(
                                t,
                                root.clone(),
                                true,
                                id,
                                name,
                                meta,
                                desc,
                                selected_asr == *id,
                            )
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(6.))
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(rem(13.))
                                .text_color(rgba(t.text_primary))
                                .child("Note Enhancement Model (llama-cpp-2)"),
                        )
                        .children(llm_options.iter().map(|(id, name, meta, desc)| {
                            render_model_card(
                                t,
                                root.clone(),
                                false,
                                id,
                                name,
                                meta,
                                desc,
                                selected_llm == *id,
                            )
                        })),
                ),
        )
        .into_any_element()
}

fn render_stat_pill(t: &Theme, label: &'static str, value: &'static str) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(rem(2.))
        .child(
            div()
                .font_family(FONT_UI)
                .text_size(rem(11.))
                .text_color(rgba(t.text_muted))
                .child(label),
        )
        .child(
            div()
                .font_family(FONT_MONO)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(rem(13.))
                .text_color(rgba(t.text_primary))
                .child(value),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_model_card(
    t: &Theme,
    root: WeakEntity<RootView>,
    is_asr: bool,
    id: &'static str,
    name: &'static str,
    meta: &'static str,
    desc: &'static str,
    selected: bool,
) -> AnyElement {
    div()
        .id(format!("model-card-{id}"))
        .p(rem(12.))
        .rounded(rem(10.))
        .bg(rgba(if selected {
            t.bg_elevated
        } else {
            t.bg_sunken
        }))
        .border_1()
        .border_color(rgba(if selected {
            t.accent
        } else {
            t.border_color
        }))
        .cursor_pointer()
        .hover(|s| s.border_color(rgba(t.border_strong)))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root.update(cx, |r, cx| {
                if is_asr {
                    r.set_selected_asr(id, cx);
                } else {
                    r.set_selected_llm(id, cx);
                }
            });
            cx.stop_propagation();
        })
        .flex()
        .flex_col()
        .gap(rem(3.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(rem(13.5))
                        .text_color(rgba(t.text_primary))
                        .child(name),
                )
                .child(
                    div()
                        .px(rem(8.))
                        .py(rem(2.))
                        .rounded(rem(8.))
                        .bg(rgba(if selected {
                            with_alpha(t.accent, 0.28)
                        } else {
                            t.bg_hover
                        }))
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(11.))
                        .text_color(rgba(t.text_primary))
                        .child(if selected { "Selected" } else { "Select" }),
                ),
        )
        .child(
            div()
                .font_family(FONT_MONO)
                .text_size(rem(11.5))
                .text_color(rgba(t.text_secondary))
                .child(meta),
        )
        .child(
            div()
                .mt(rem(1.))
                .font_family(FONT_UI)
                .text_size(rem(12.5))
                .text_color(rgba(t.text_muted))
                .child(desc),
        )
        .into_any_element()
}
