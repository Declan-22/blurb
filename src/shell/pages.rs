//! Home, Space, Folder, and Models pages.
//! - Home: clean, header-less compact list of notes grouped by Today / Yesterday / Weekly ranges.
//! - Folder: Granola-style left-aligned icon + serif title, description, [Notes] + [+ Add notes] bar, compact note list.
//! - Space: centered icon + serif title + subtitle, [Notes] + [+ Add notes] bar, compact note list.

use chrono::{Datelike, Duration, Local, TimeZone};
use gpui::{AnyElement, FontWeight, MouseButton, WeakEntity, div, prelude::*, px, rgba, svg};

use super::root::RootView;
use crate::icons::{FILLED_ICONS, ICON_CHECK, ICON_NOTE, ICON_PLUS, icon_by_name};
use crate::models::{
    DownloadProgress, PARAKEET_V3_ID, QWEN3_0_6B_ID, QWEN3_1_7B_ID, QWEN3_4B_ID, files_for_model,
    is_model_downloaded,
};
use crate::persist::{FolderRecord, MeetingRecord, SpaceRecord, TabTarget};
use crate::theme::{FONT_SERIF, FONT_UI, Theme, color_index_from_stored, rem};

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
            let tag = t.tag_color(fl.color);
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
                                .bg(rgba(tag.bg))
                                .border_1()
                                .border_color(rgba(tag.border))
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
                                        .data(icon_by_name(&fl.icon))
                                        .w(rem(16.))
                                        .h(rem(16.))
                                        .text_color(rgba(tag.fg)),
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
                        .child(if fl.description.trim().is_empty() {
                            format!("Add description · {space_name}")
                        } else {
                            format!("{} · {space_name}", fl.description)
                        }),
                )
                .child(render_notes_action_bar(t, root.clone(), "+ Add notes"));
        }
        CollectionKind::Space(sp, folder_count) => {
            let tag = t.tag_color(sp.color);
            inner = inner
                .items_center()
                .child(
                    div()
                        .id("collection-icon-badge")
                        .w(rem(34.))
                        .h(rem(34.))
                        .rounded(rem(9.))
                        .bg(rgba(tag.bg))
                        .border_1()
                        .border_color(rgba(tag.border))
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
                                .text_color(rgba(tag.fg)),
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
    let cur_idx = color_index_from_stored(cur_color);
    let active_tag = t.tag_colors[cur_idx];

    div()
        .mt(rem(10.))
        .w(rem(312.))
        .p(rem(10.))
        .rounded(rem(12.))
        .bg(rgba(t.bg_canvas))
        .border_1()
        .border_color(rgba(t.border_color))
        .shadow(vec![t.shadow_lg()])
        .flex()
        .flex_col()
        .gap(rem(10.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .justify_between()
                .children((0..10).map(|idx| {
                    let tc = t_copy.tag_colors[idx];
                    let icon_keep = cur_icon_owned.clone();
                    let selected = cur_idx == idx;
                    let root = root.clone();
                    div()
                        .id(format!("pick-col-{idx}"))
                        .w(rem(22.))
                        .h(rem(22.))
                        .rounded(rem(99.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .when(selected, |el| {
                            el.border_2().border_color(rgba(t_copy.text_primary))
                        })
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| {
                                r.set_custom_icon(is_space, entity_id, &icon_keep, idx as u32, cx)
                            });
                            cx.stop_propagation();
                        })
                        .child(
                            div()
                                .w(rem(16.))
                                .h(rem(16.))
                                .rounded(rem(99.))
                                .bg(rgba(tc.fg)),
                        )
                })),
        )
        .child(div().w_full().h(px(1.)).bg(rgba(t.border_color)))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(rem(2.))
                .children(FILLED_ICONS.chunks(10).enumerate().map(|(row_i, row)| {
                    div()
                        .id(format!("cust-row-{row_i}"))
                        .w_full()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .children(row.iter().map(|(key, svg_bytes)| {
                            let key_s = (*key).to_string();
                            let active = cur_icon_owned == *key;
                            let root = root.clone();
                            div()
                                .id(format!("pick-icon-{key}"))
                                .w(rem(27.))
                                .h(rem(27.))
                                .rounded(rem(6.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .bg(rgba(if active {
                                    active_tag.bg
                                } else {
                                    0x00000000
                                }))
                                .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    let _ = root.update(cx, |r, cx| {
                                        r.set_custom_icon(
                                            is_space,
                                            entity_id,
                                            &key_s,
                                            cur_idx as u32,
                                            cx,
                                        )
                                    });
                                    cx.stop_propagation();
                                })
                                .child(
                                    svg()
                                        .data(*svg_bytes)
                                        .w(rem(15.))
                                        .h(rem(15.))
                                        .text_color(rgba(if active {
                                            active_tag.fg
                                        } else {
                                            t_copy.text_secondary
                                        })),
                                )
                        }))
                })),
        )
        .into_any_element()
}

pub fn render_models_page(
    t: &Theme,
    root: WeakEntity<RootView>,
    selected_asr: &str,
    selected_llm: &str,
    download: Option<&DownloadProgress>,
) -> AnyElement {
    let asr_options = [
        (
            PARAKEET_V3_ID,
            "Parakeet TDT 0.6B v3",
            "~710 MB · Q8_0 GGUF · Vulkan GPU / CPU",
            "Multilingual FastConformer-TDT (25 languages) via transcribe.cpp.",
        ),
        (
            "moonshine-base",
            "Moonshine Base",
            "~140 MB · ONNX · Coming soon",
            "Fast on short speech chunks with the lowest recording footprint.",
        ),
        (
            "whisper-base-en",
            "Whisper base.en",
            "~180 MB · whisper.cpp · Coming soon",
            "Balanced English accuracy and punctuation via transcribe-rs.",
        ),
    ];

    let llm_options = [
        (
            QWEN3_0_6B_ID,
            "Qwen3 0.6B",
            "~400 MB · Q4_K_M · Vulkan GPU / CPU · Apache 2.0",
            "Fastest local synthesis under 800 MB peak; best for short notes.",
        ),
        (
            QWEN3_1_7B_ID,
            "Qwen3 1.7B",
            "~1.28 GB · Q4_K_M · Vulkan GPU / CPU · Apache 2.0",
            "Much stronger detail retention on 10–30 min transcripts; unloads immediately.",
        ),
        (
            QWEN3_4B_ID,
            "Qwen3 4B",
            "~2.5 GB · Q4_K_M · Vulkan GPU / CPU · Apache 2.0",
            "Closest to cloud/Granola synthesis quality on long transcripts; unloads immediately.",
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
        .py(rem(32.))
        .child(
            div()
                .w_full()
                .max_w(rem(640.))
                .flex()
                .flex_col()
                .gap(rem(24.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(4.))
                        .child(
                            div()
                                .font_family(FONT_SERIF)
                                .font_weight(FontWeight::BOLD)
                                .text_size(rem(26.))
                                .text_color(rgba(t.text_primary))
                                .child("Models"),
                        )
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .text_size(rem(13.))
                                .text_color(rgba(t.text_muted))
                                .child("Models run locally and unload automatically when idle."),
                        ),
                )
                .child(render_model_section(
                    t,
                    root.clone(),
                    "Transcription",
                    true,
                    &asr_options,
                    selected_asr,
                    download,
                ))
                .child(render_model_section(
                    t,
                    root,
                    "Note Enhancement",
                    false,
                    &llm_options,
                    selected_llm,
                    download,
                )),
        )
        .into_any_element()
}

fn render_model_section(
    t: &Theme,
    root: WeakEntity<RootView>,
    title: &'static str,
    is_asr: bool,
    options: &[(&'static str, &'static str, &'static str, &'static str)],
    selected_id: &str,
    download: Option<&DownloadProgress>,
) -> AnyElement {
    let t_copy = *t;
    let count = options.len();

    div()
        .flex()
        .flex_col()
        .gap(rem(6.))
        .child(
            div()
                .px(rem(4.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_size(rem(12.))
                .text_color(rgba(t.text_muted))
                .child(title),
        )
        .child(
            div()
                .w_full()
                .rounded(rem(12.))
                .bg(rgba(t.bg_elevated))
                .border_1()
                .border_color(rgba(t.border_color))
                .overflow_hidden()
                .flex()
                .flex_col()
                .children(options.iter().enumerate().map(|(i, (id, name, meta, desc))| {
                    let selected = selected_id == *id;
                    let is_last = i + 1 == count;
                    let id_str = *id;
                    let root_row = root.clone();
                    let root_dl = root.clone();
                    let is_downloadable = !files_for_model(id_str).is_empty();
                    let downloaded = is_downloadable && is_model_downloaded(id_str);
                    let dl_state = download.filter(|d| d.model_id == id_str);
                    let is_downloading = dl_state.is_some_and(|d| !d.done);
                    let dl_error = dl_state.and_then(|d| d.error.as_deref());
                    let dl_frac = dl_state.map(|d| d.fraction()).unwrap_or(0.0);
                    let dl_label = dl_state.map(|d| {
                        let mb_done = d.bytes_downloaded as f64 / (1024.0 * 1024.0);
                        let mb_tot = d.total_bytes as f64 / (1024.0 * 1024.0);
                        format!("{:.0}% · {:.0} / {:.0} MB", d.fraction() * 100.0, mb_done, mb_tot)
                    });

                    div()
                        .id(format!("model-row-{id_str}"))
                        .px(rem(14.))
                        .py(rem(11.))
                        .when(i == 0, |el| el.rounded_t(rem(11.)))
                        .when(is_last, |el| el.rounded_b(rem(11.)))
                        .when(!is_last, |el| {
                            el.border_b_1().border_color(rgba(t_copy.border_color))
                        })
                        .bg(rgba(if selected {
                            t_copy.bg_sunken
                        } else {
                            t_copy.bg_elevated
                        }))
                        .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = root_row.update(cx, |r, cx| {
                                if is_asr {
                                    r.set_selected_asr(id_str, cx);
                                } else {
                                    r.set_selected_llm(id_str, cx);
                                }
                            });
                            cx.stop_propagation();
                        })
                        .flex()
                        .flex_col()
                        .gap(rem(8.))
                        .child(
                            div()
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
                                        .flex_col()
                                        .gap(rem(2.))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_baseline()
                                                .gap(rem(8.))
                                                .child(
                                                    div()
                                                        .font_family(FONT_UI)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(rem(13.5))
                                                        .text_color(rgba(t_copy.text_primary))
                                                        .child(*name),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(FONT_UI)
                                                        .text_size(rem(11.5))
                                                        .text_color(rgba(t_copy.text_muted))
                                                        .child(*meta),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .font_family(FONT_UI)
                                                .text_size(rem(12.5))
                                                .text_color(rgba(t_copy.text_secondary))
                                                .child(*desc),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(rem(8.))
                                        .flex_shrink_0()
                                        .when(is_downloadable && !downloaded && !is_downloading, |el| {
                                            el.child(
                                                div()
                                                    .id(format!("model-dl-{id_str}"))
                                                    .h(rem(26.))
                                                    .px(rem(10.))
                                                    .rounded(rem(7.))
                                                    .bg(rgba(t_copy.bg_sunken))
                                                    .border_1()
                                                    .border_color(rgba(t_copy.border_color))
                                                    .hover(|s| s.bg(rgba(t_copy.bg_active)))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .font_family(FONT_UI)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_size(rem(12.))
                                                    .text_color(rgba(t_copy.text_primary))
                                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                        let _ = root_dl.update(cx, |r, cx| {
                                                            r.start_model_download(id_str, cx);
                                                        });
                                                        cx.stop_propagation();
                                                    })
                                                    .child("Download"),
                                            )
                                        })
                                        .when(downloaded, |el| {
                                            el.child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(11.5))
                                                    .text_color(rgba(t_copy.text_muted))
                                                    .child("Downloaded"),
                                            )
                                        })
                                        .child(
                                            div()
                                                .w(rem(20.))
                                                .h(rem(20.))
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .when(selected, |el| {
                                                    el.child(
                                                        svg()
                                                            .data(ICON_CHECK)
                                                            .w(rem(14.))
                                                            .h(rem(14.))
                                                            .text_color(rgba(t_copy.text_primary)),
                                                    )
                                                }),
                                        ),
                                ),
                        )
                        .when(is_downloading, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(rem(4.))
                                    .child(
                                        div()
                                            .w_full()
                                            .h(rem(5.))
                                            .rounded(rem(99.))
                                            .bg(rgba(t_copy.bg_active))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(gpui::relative(dl_frac))
                                                    .rounded(rem(99.))
                                                    .bg(rgba(t_copy.accent)),
                                            ),
                                    )
                                    .when_some(dl_label.clone(), |el2, lbl| {
                                        el2.child(
                                            div()
                                                .font_family(FONT_UI)
                                                .text_size(rem(11.5))
                                                .text_color(rgba(t_copy.text_muted))
                                                .child(lbl),
                                        )
                                    }),
                            )
                        })
                        .when_some(dl_error, |el, err| {
                            el.child(
                                div()
                                    .font_family(FONT_UI)
                                    .text_size(rem(11.5))
                                    .text_color(rgba(t_copy.error))
                                    .child(err.to_string()),
                            )
                        })
                })),
        )
        .into_any_element()
}
