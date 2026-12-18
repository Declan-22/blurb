//! Home, Space, Folder, and Models pages.
//! - Home: clean, header-less compact list of notes grouped by Today / Yesterday / Weekly ranges.
//! - Folder: Granola-style left-aligned icon + serif title, description, [Notes] + [+ Add notes] bar, compact note list.
//! - Space: centered icon + serif title + subtitle, [Notes] + [+ Add notes] bar, compact note list.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{Datelike, Duration, Local, TimeZone};
use gpui::{
    AnyElement, FontWeight, MouseButton, WeakEntity, deferred, div, prelude::*, px, rgba, svg,
};

use super::root::RootView;
use crate::diarize::list_speaker_samples;
use crate::icons::{
    FILLED_ICONS, ICON_CHECK, ICON_CHEVRON_DOWN, ICON_MODEL_FOLDER, ICON_NOTE, ICON_PLAY,
    ICON_PLUS, ICON_SPEAKERS, ICON_STOP, ICON_TRASH, icon_by_name,
};
use crate::models::{
    BLURB_BRIEF_1_7B_ID, BLURB_JOT_0_6B_ID, DownloadProgress, PARAKEET_V3_ID, QWEN3_0_6B_ID,
    QWEN3_1_7B_ID, QWEN3_4B_ID, WESPEAKER_RESNET34_ID, files_for_model, is_model_downloaded,
    open_models_folder,
};
use crate::persist::{
    FolderRecord, MeetingRecord, SpaceRecord, SpeakerChannel, SpeakerProfileRecord, TabTarget,
};
use crate::theme::{
    FONT_MONO, FONT_SERIF, FONT_UI, SPEAKER_ACCENT_COUNT, TAG_COLOR_COUNT, Theme,
    color_index_from_stored, lerp_rgb, rem, with_alpha,
};

const PICKER_CHECK_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="m5 13.26l2.586 2.697C8.252 16.652 8.586 17 9 17s.748-.348 1.414-1.043L19 7" />
</svg>"#;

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
    icon_picker_progress: f32,
    fades: &HashMap<String, f32>,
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
        CollectionKind::Folder(fl, _space_name) => {
            let tag = t.tag_color(fl.color);
            let folder_id = fl.id;
            let desc_fade = fades.get("col-desc-btn").copied().unwrap_or(0.0);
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
                                .relative()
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
                                                let _ = root.update(cx, |r, cx| {
                                                    r.toggle_icon_picker(cx)
                                                });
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
                                .when(icon_picker_progress > 0.005, |el| {
                                    el.child(render_icon_customizer(
                                        &t_copy,
                                        root.clone(),
                                        false,
                                        fl.id,
                                        &fl.icon,
                                        fl.color,
                                        icon_picker_progress,
                                        fades,
                                    ))
                                }),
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
                .child(
                    div()
                        .mt(rem(4.))
                        .flex()
                        .flex_row()
                        .items_center()
                        .child(
                            div()
                                .id("folder-description-btn")
                                .ml(rem(-8.))
                                .px(rem(8.))
                                .py(rem(4.))
                                .rounded(rem(8.))
                                .bg(rgba(with_alpha(t.bg_hover, desc_fade)))
                                .cursor_pointer()
                                .font_family(FONT_UI)
                                .text_size(rem(13.))
                                .text_color(rgba(if fl.description.trim().is_empty() {
                                    lerp_rgb(t.text_muted, t.text_secondary, desc_fade)
                                } else {
                                    lerp_rgb(t.text_secondary, t.text_primary, desc_fade)
                                }))
                                .on_hover({
                                    let root = root.clone();
                                    move |hovered, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.animate_fade(
                                                "col-desc-btn",
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    }
                                })
                                .on_mouse_down(MouseButton::Left, {
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.open_rename_folder_modal_on_description(
                                                folder_id, cx,
                                            )
                                        });
                                        cx.stop_propagation();
                                    }
                                })
                                .child(if fl.description.trim().is_empty() {
                                    "Add description".to_string()
                                } else {
                                    fl.description.clone()
                                }),
                        ),
                )
                .child(render_notes_action_bar(t, root.clone(), "+ Add notes", fades));
        }
        CollectionKind::Space(sp, folder_count) => {
            let tag = t.tag_color(sp.color);
            inner = inner
                .items_center()
                .child(
                    div()
                        .relative()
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
                        .when(icon_picker_progress > 0.005, |el| {
                            el.child(render_icon_customizer(
                                &t_copy,
                                root.clone(),
                                true,
                                sp.id,
                                &sp.icon,
                                sp.color,
                                icon_picker_progress,
                                fades,
                            ))
                        }),
                )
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
                .child(render_notes_action_bar(t, root.clone(), "+ Add notes", fades));
        }
    }

    let allow_row_delete = !matches!(kind, CollectionKind::Home);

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
                    let row_hov_key = format!("row-hov-{mid}");
                    let row_del_key = format!("row-del-{mid}");
                    let row_fade = if allow_row_delete {
                        fades.get(&row_hov_key).copied().unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let del_fade = if allow_row_delete {
                        fades.get(&row_del_key).copied().unwrap_or(0.0)
                    } else {
                        0.0
                    };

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
                        .when(allow_row_delete, |el| {
                            let root = root.clone();
                            let key = row_hov_key.clone();
                            el.on_hover(move |hovered, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.animate_fade(&key, if *hovered { 1.0 } else { 0.0 }, cx);
                                });
                            })
                        })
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
                                .border_color(rgba(t_copy.border_subtle))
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
                                .relative()
                                .flex_shrink_0()
                                .h(rem(26.))
                                .flex()
                                .items_center()
                                .justify_end()
                                .child(
                                    div()
                                        .opacity((1.0 - row_fade).clamp(0.0, 1.0))
                                        .font_family(FONT_UI)
                                        .text_size(rem(12.))
                                        .text_color(rgba(t_copy.text_muted))
                                        .child(time_str),
                                )
                                .when(allow_row_delete && row_fade > 0.01, |el| {
                                    let root_h = root.clone();
                                    let root_c = root.clone();
                                    let key = row_del_key.clone();
                                    let del_bg = with_alpha(t_copy.bg_active, del_fade);
                                    let del_fg =
                                        lerp_rgb(t_copy.text_muted, t_copy.error, del_fade);
                                    el.child(
                                        div()
                                            .id(format!("meeting-row-del-{mid}"))
                                            .absolute()
                                            .right_0()
                                            .w(rem(26.))
                                            .h(rem(26.))
                                            .rounded(rem(7.))
                                            .bg(rgba(del_bg))
                                            .opacity(row_fade.clamp(0.0, 1.0))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .on_hover(move |hovered, _, cx| {
                                                let _ = root_h.update(cx, |r, cx| {
                                                    r.animate_fade(
                                                        &key,
                                                        if *hovered { 1.0 } else { 0.0 },
                                                        cx,
                                                    );
                                                });
                                            })
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = root_c.update(cx, |r, cx| {
                                                    r.open_delete_meeting_modal(mid, cx);
                                                });
                                                cx.stop_propagation();
                                            })
                                            .child(
                                                svg()
                                                    .data(ICON_TRASH)
                                                    .w(rem(14.))
                                                    .h(rem(14.))
                                                    .text_color(rgba(del_fg)),
                                            ),
                                    )
                                }),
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
    _add_label: &'static str,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let add_fade = fades.get("col-add-notes").copied().unwrap_or(0.0);
    let root_h = root.clone();
    let btn_bg = lerp_rgb(t.bg_elevated, t.bg_hover, add_fade);
    let btn_border = lerp_rgb(t.border_color, t.border_strong, add_fade);
    let icon_fg = lerp_rgb(t.text_secondary, t.text_primary, add_fade);

    div()
        .mt(rem(14.))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .child(
            div()
                .id("collection-new-meeting")
                .relative()
                .w(rem(30.))
                .h(rem(30.))
                .rounded(rem(9.))
                .bg(rgba(btn_bg))
                .border_1()
                .border_color(rgba(btn_border))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_hover(move |hovered, _, cx| {
                    let _ = root_h.update(cx, |r, cx| {
                        r.animate_fade("col-add-notes", if *hovered { 1.0 } else { 0.0 }, cx);
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| r.create_and_open_meeting(cx));
                    cx.stop_propagation();
                })
                .child(
                    svg()
                        .data(ICON_PLUS)
                        .w(rem(16.))
                        .h(rem(16.))
                        .text_color(rgba(icon_fg)),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_icon_customizer(
    t: &Theme,
    root: WeakEntity<RootView>,
    is_space: bool,
    entity_id: i64,
    cur_icon: &str,
    cur_color: u32,
    progress: f32,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let is_dark = t.is_dark();
    let cur_icon_owned = cur_icon.to_string();
    let cur_idx = color_index_from_stored(cur_color);
    let active_tag = t.tag_colors[cur_idx];
    let chip_check_color = |rgb: u32| -> u32 {
        let r = ((rgb >> 24) & 0xff) as f32;
        let g = ((rgb >> 16) & 0xff) as f32;
        let b = ((rgb >> 8) & 0xff) as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        if luma > 165.0 { 0x201f1cff } else { 0xffffffff }
    };

    // Floating deferred popover — identical to Rename modal's icon picker, shifts nothing on page
    deferred(
        div()
            .id("collection-icon-popover")
            .occlude()
            .absolute()
            .top(rem(40.))
            .left(rem(if is_space { -110.0 } else { 0.0 }))
            .w(rem(254.))
            .p(rem(7.))
            .rounded(rem(11.))
            .bg(rgba(t.bg_canvas))
            .border_1()
            .border_color(rgba(t.border_color))
            .shadow(vec![t.shadow_lg()])
            .opacity(progress.clamp(0.0, 1.0))
            .flex()
            .flex_col()
            .gap(rem(7.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // 20 compact squircle color chips (2 rows x 10) identical to Rename modal
            .child(
                div()
                    .w_full()
                    .px(rem(2.))
                    .flex()
                    .flex_col()
                    .gap(rem(5.))
                    .children([0..10, 10..TAG_COLOR_COUNT].into_iter().enumerate().map(
                        |(row_i, range)| {
                            div()
                                .id(format!("pick-col-row-{row_i}"))
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .children(range.map(|idx| {
                                    let tc = t_copy.tag_colors[idx];
                                    let icon_keep = cur_icon_owned.clone();
                                    let is_sel = cur_idx == idx;
                                    let key = format!("col-chip-{idx}");
                                    let hov = fades.get(&key).copied().unwrap_or(0.0);
                                    let chip_bg = lerp_rgb(tc.fg, 0x000000ff, hov * 0.20);
                                    let chip_border = if is_dark {
                                        lerp_rgb(chip_bg, 0xffffffff, 0.28)
                                    } else {
                                        lerp_rgb(chip_bg, 0x000000ff, 0.24)
                                    };
                                    let check_col = chip_check_color(chip_bg);
                                    let root_h = root.clone();
                                    let root_c = root.clone();
                                    div()
                                        .id(format!("pick-col-{idx}"))
                                        .w(rem(18.))
                                        .h(rem(18.))
                                        .rounded(rem(7.))
                                        .bg(rgba(chip_bg))
                                        .border_1()
                                        .border_color(rgba(chip_border))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_h.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    &key,
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_c.update(cx, |r, cx| {
                                                r.set_custom_icon(
                                                    is_space,
                                                    entity_id,
                                                    &icon_keep,
                                                    idx as u32,
                                                    cx,
                                                )
                                            });
                                            cx.stop_propagation();
                                        })
                                        .when(is_sel, |el| {
                                            el.child(
                                                svg()
                                                    .data(PICKER_CHECK_ICON)
                                                    .w(rem(11.))
                                                    .h(rem(11.))
                                                    .text_color(rgba(check_col)),
                                            )
                                        })
                                }))
                        },
                    )),
            )
            .child(div().w_full().h(px(1.)).bg(rgba(t.border_color)))
            // 70 compact solid filled icons in 7 rows x 10 columns (all tinted by selected color)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(rem(1.))
                    .children(FILLED_ICONS.chunks(10).enumerate().map(|(row_i, row)| {
                        div()
                            .id(format!("cust-row-{row_i}"))
                            .w_full()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .gap(rem(1.))
                            .children(row.iter().map(|(key, svg_bytes)| {
                                let key_s = (*key).to_string();
                                let active = cur_icon_owned == *key;
                                let root = root.clone();
                                div()
                                    .id(format!("pick-icon-{key}"))
                                    .w(rem(23.))
                                    .h(rem(23.))
                                    .rounded(rem(5.))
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
                                            .w(rem(14.))
                                            .h(rem(14.))
                                            .text_color(rgba(active_tag.fg)),
                                    )
                            }))
                    })),
            ),
    )
    .with_priority(960)
    .into_any_element()
}

pub fn render_models_page(
    t: &Theme,
    root: WeakEntity<RootView>,
    selected_asr: &str,
    selected_llm: &str,
    download: Option<&DownloadProgress>,
    fades: &HashMap<String, f32>,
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

    let diarize_options = [(
        WESPEAKER_RESNET34_ID,
        "PyAnnote Seg 3.0 + WeSpeaker ResNet34-LM",
        "~32 MB · Pure Rust ONNX · CPU · Apache 2.0",
        "Zero-silence speaker turn segmentation + overlap filtering + 256-dim voiceprints. Unloads when idle.",
    )];

    let llm_options = [
        (
            BLURB_BRIEF_1_7B_ID,
            "Blurb Brief 1.7B",
            "~1.85 GB · Q8_0 · Fine-tuned · Vulkan GPU / CPU",
            "Custom fine-tuned Qwen3 1.7B for sharper detail retention, rough-note headers, and long recordings.",
        ),
        (
            BLURB_JOT_0_6B_ID,
            "Blurb Jot 0.6B",
            "~400 MB · Q4_K_M · Fine-tuned · Vulkan GPU / CPU",
            "Custom fine-tuned Qwen3 0.6B trained on Blurb's formatting spec and rough-note anchoring.",
        ),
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
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(rem(12.))
                                .child(
                                    div()
                                        .font_family(FONT_SERIF)
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(rem(26.))
                                        .text_color(rgba(t.text_primary))
                                        .child("Models"),
                                )
                                .child({
                                    let mf_fade =
                                        fades.get("models-folder-btn").copied().unwrap_or(0.0);
                                    let mf_bg = lerp_rgb(t.bg_canvas, t.bg_sunken, mf_fade);
                                    let mf_border =
                                        lerp_rgb(t.border_subtle, t.border_color, mf_fade);
                                    let root_mf = root.clone();
                                    div()
                                        .id("open-models-folder-btn")
                                        .h(rem(30.))
                                        .px(rem(10.))
                                        .rounded(rem(8.))
                                        .bg(rgba(mf_bg))
                                        .border_1()
                                        .border_color(rgba(mf_border))
                                        .cursor_pointer()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(rem(6.))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_mf.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "models-folder-btn",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            open_models_folder();
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_MODEL_FOLDER)
                                                .w(rem(15.))
                                                .h(rem(15.))
                                                .flex_shrink_0()
                                                .text_color(rgba(t.text_secondary)),
                                        )
                                        .child(
                                            div()
                                                .font_family(FONT_UI)
                                                .font_weight(FontWeight::NORMAL)
                                                .text_size(rem(12.5))
                                                .text_color(rgba(t.text_secondary))
                                                .child("Model Folder"),
                                        )
                                }),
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
                    ModelSectionKind::Asr,
                    &asr_options,
                    selected_asr,
                    download,
                ))
                .child(render_model_section(
                    t,
                    root.clone(),
                    "Speaker Diarization",
                    ModelSectionKind::Diarize,
                    &diarize_options,
                    WESPEAKER_RESNET34_ID,
                    download,
                ))
                .child(render_model_section(
                    t,
                    root,
                    "Note Enhancement",
                    ModelSectionKind::Llm,
                    &llm_options,
                    selected_llm,
                    download,
                )),
        )
        .into_any_element()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelSectionKind {
    Asr,
    Diarize,
    Llm,
}

fn render_model_section(
    t: &Theme,
    root: WeakEntity<RootView>,
    title: &'static str,
    kind: ModelSectionKind,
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
                    let downloaded = is_model_downloaded(id_str);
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
                            let _ = root_row.update(cx, |r, cx| match kind {
                                ModelSectionKind::Asr => r.set_selected_asr(id_str, cx),
                                ModelSectionKind::Llm => r.set_selected_llm(id_str, cx),
                                ModelSectionKind::Diarize => {}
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

/// Active voice-sample enrollment UI state passed into `render_speakers_page`.
#[derive(Clone, Debug)]
pub struct SpeakerEnrollUi {
    pub speaker_id: i64,
    pub source: SpeakerChannel,
    pub elapsed_secs: f32,
    pub level: f32,
    pub processing: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn render_speakers_page(
    t: &Theme,
    root: WeakEntity<RootView>,
    speakers: &[SpeakerProfileRecord],
    expanded_speakers: &HashSet<i64>,
    playing_sample_path: Option<&Path>,
    editing_speaker_id: Option<i64>,
    editing_name_buf: &str,
    caret_visible: bool,
    enroll_ui: Option<&SpeakerEnrollUi>,
    enroll_status: Option<&str>,
    download: Option<&DownloadProgress>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let model_ready = is_model_downloaded(WESPEAKER_RESNET34_ID);
    let dl_state = download.filter(|d| d.model_id == WESPEAKER_RESNET34_ID);
    let is_downloading = dl_state.is_some_and(|d| !d.done);
    let dl_frac = dl_state.map(|d| d.fraction()).unwrap_or(0.0);
    let dl_label = dl_state.map(|d| {
        let mb_done = d.bytes_downloaded as f64 / (1024.0 * 1024.0);
        let mb_tot = d.total_bytes as f64 / (1024.0 * 1024.0);
        format!("{:.0}% · {:.0} / {:.0} MB", d.fraction() * 100.0, mb_done, mb_tot)
    });
    let add_fade = fades.get("speakers-add-btn").copied().unwrap_or(0.0);

    div()
        .id("speakers-page")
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
                .gap(rem(20.))
                // Page header
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(4.))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(rem(12.))
                                .child(
                                    div()
                                        .font_family(FONT_SERIF)
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(rem(26.))
                                        .text_color(rgba(t.text_primary))
                                        .child("Speakers"),
                                )
                                .child({
                                    let root_add = root.clone();
                                    let root_hov = root.clone();
                                    let bg = lerp_rgb(t.bg_elevated, t.bg_hover, add_fade);
                                    let bd = lerp_rgb(t.border_color, t.border_strong, add_fade);
                                    div()
                                        .id("add-speaker-btn")
                                        .h(rem(30.))
                                        .px(rem(11.))
                                        .rounded(rem(8.))
                                        .bg(rgba(bg))
                                        .border_1()
                                        .border_color(rgba(bd))
                                        .cursor_pointer()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(rem(6.))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_hov.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "speakers-add-btn",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_add.update(cx, |r, cx| {
                                                r.create_new_speaker(cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_PLUS)
                                                .w(rem(13.))
                                                .h(rem(13.))
                                                .text_color(rgba(t.text_primary)),
                                        )
                                        .child(
                                            div()
                                                .font_family(FONT_UI)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(rem(12.5))
                                                .text_color(rgba(t.text_primary))
                                                .child("Add Speaker"),
                                        )
                                }),
                        )
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .text_size(rem(13.))
                                .text_color(rgba(t.text_muted))
                                .child("Memorize speakers via short local voiceprints so transcripts automatically color-code and label them."),
                        ),
                )
                // Model download callout if WeSpeaker isn't downloaded yet
                .when(!model_ready, |el| {
                    let root_dl = root.clone();
                    el.child(
                        div()
                            .w_full()
                            .px(rem(14.))
                            .py(rem(12.))
                            .rounded(rem(12.))
                            .bg(rgba(t.bg_elevated))
                            .border_1()
                            .border_color(rgba(t.border_color))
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
                                            .flex()
                                            .flex_col()
                                            .gap(rem(2.))
                                            .child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_size(rem(13.))
                                                    .text_color(rgba(t.text_primary))
                                                    .child("WeSpeaker ResNet34-LM required"),
                                            )
                                            .child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(12.))
                                                    .text_color(rgba(t.text_muted))
                                                    .child("~26 MB · Pure Rust ONNX · 0 MB idle RAM"),
                                            ),
                                    )
                                    .when(!is_downloading, |b| {
                                        b.child(
                                            div()
                                                .id("speakers-dl-model-btn")
                                                .h(rem(28.))
                                                .px(rem(11.))
                                                .rounded(rem(7.))
                                                .bg(rgba(t.accent_bg))
                                                .border_1()
                                                .border_color(rgba(t.accent_border))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .font_family(FONT_UI)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(rem(12.))
                                                .text_color(rgba(t.accent_text))
                                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                    let _ = root_dl.update(cx, |r, cx| {
                                                        r.start_model_download(
                                                            WESPEAKER_RESNET34_ID,
                                                            cx,
                                                        );
                                                    });
                                                    cx.stop_propagation();
                                                })
                                                .child("Download Model"),
                                        )
                                    }),
                            )
                            .when(is_downloading, |b| {
                                b.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(rem(4.))
                                        .child(
                                            div()
                                                .w_full()
                                                .h(rem(5.))
                                                .rounded(rem(99.))
                                                .bg(rgba(t.bg_active))
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(gpui::relative(dl_frac))
                                                        .rounded(rem(99.))
                                                        .bg(rgba(t.accent)),
                                                ),
                                        )
                                        .when_some(dl_label.clone(), |el2, lbl| {
                                            el2.child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(11.5))
                                                    .text_color(rgba(t.text_muted))
                                                    .child(lbl),
                                            )
                                        }),
                                )
                            }),
                    )
                })
                // Optional status toast
                .when_some(enroll_status, |el, msg| {
                    el.child(
                        div()
                            .w_full()
                            .px(rem(12.))
                            .py(rem(8.))
                            .rounded(rem(9.))
                            .bg(rgba(t.bg_sunken))
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .font_family(FONT_UI)
                            .text_size(rem(12.))
                            .text_color(rgba(t.text_secondary))
                            .child(msg.to_string()),
                    )
                })
                // Empty state
                .when(speakers.is_empty(), |el| {
                    el.child(
                        div()
                            .w_full()
                            .py(rem(40.))
                            .px(rem(20.))
                            .rounded(rem(12.))
                            .bg(rgba(t.bg_elevated))
                            .border_1()
                            .border_color(rgba(t.border_color))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(rem(8.))
                            .child(
                                svg()
                                    .data(ICON_SPEAKERS)
                                    .w(rem(24.))
                                    .h(rem(24.))
                                    .text_color(rgba(t.text_muted)),
                            )
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(13.5))
                                    .text_color(rgba(t.text_primary))
                                    .child("No saved speakers yet"),
                            )
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .text_size(rem(12.5))
                                    .text_color(rgba(t.text_muted))
                                    .text_center()
                                    .child("Add a speaker and record a 3–5 second voice note from your mic or desktop audio. Even without saved profiles, diarization still separates speakers automatically per meeting."),
                            ),
                    )
                })
                // Saved speakers list
                .when(!speakers.is_empty(), |el| {
                    let count = speakers.len();
                    el.child(
                        div()
                            .w_full()
                            .rounded(rem(12.))
                            .bg(rgba(t.bg_elevated))
                            .border_1()
                            .border_color(rgba(t.border_color))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .children(speakers.iter().enumerate().map(|(i, sp)| {
                                let sp_id = sp.id;
                                let is_last = i + 1 == count;
                                let acc = t_copy.speaker_accent(sp.color_idx);
                                let initial = sp
                                    .name
                                    .chars()
                                    .next()
                                    .unwrap_or('S')
                                    .to_uppercase()
                                    .to_string();
                                let is_editing = editing_speaker_id == Some(sp_id);
                                let is_expanded = expanded_speakers.contains(&sp_id);
                                let active_enroll = enroll_ui.filter(|e| e.speaker_id == sp_id);
                                let any_enrolling = enroll_ui.is_some();
                                let wav_samples = if is_expanded {
                                    list_speaker_samples(sp_id)
                                } else {
                                    Vec::new()
                                };

                                let subtitle = if sp.sample_count <= 0 {
                                    "No voiceprint saved yet — record 3–5s of speech".to_string()
                                } else if sp.sample_count == 1 {
                                    "1 voiceprint saved".to_string()
                                } else {
                                    format!(
                                        "{} samples · {} voiceprints",
                                        sp.sample_count,
                                        sp.embeddings.len()
                                    )
                                };

                                let root_name = root.clone();
                                let root_expand = root.clone();
                                let root_del = root.clone();
                                let root_mic = root.clone();
                                let root_desk = root.clone();
                                let root_done = root.clone();
                                let root_cancel = root.clone();

                                div()
                                    .id(format!("speaker-row-{sp_id}"))
                                    .px(rem(14.))
                                    .py(rem(12.))
                                    .when(!is_last, |r| {
                                        r.border_b_1().border_color(rgba(t_copy.border_color))
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(rem(10.))
                                    // Top row: avatar + name + color swatches + delete
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(10.))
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
                                                            .w(rem(32.))
                                                            .h(rem(32.))
                                                            .rounded(rem(9.))
                                                            .bg(rgba(acc.bg))
                                                            .border_1()
                                                            .border_color(rgba(acc.border))
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .font_family(FONT_SERIF)
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_size(rem(13.))
                                                            .text_color(rgba(acc.text))
                                                            .child(initial),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.))
                                                            .flex()
                                                            .flex_col()
                                                            .gap(rem(1.))
                                                            .child(if is_editing {
                                                                div()
                                                                    .h(rem(24.))
                                                                    .px(rem(7.))
                                                                    .rounded(rem(6.))
                                                                    .bg(rgba(t_copy.bg_canvas))
                                                                    .border_1()
                                                                    .border_color(rgba(acc.border))
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(13.))
                                                                    .text_color(rgba(
                                                                        t_copy.text_primary,
                                                                    ))
                                                                    .child(
                                                                        editing_name_buf
                                                                            .to_string(),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .ml(px(1.))
                                                                            .w(px(1.2))
                                                                            .h(rem(13.))
                                                                            .bg(rgba(
                                                                                t_copy.text_primary,
                                                                            ))
                                                                            .opacity(
                                                                                if caret_visible {
                                                                                    1.0
                                                                                } else {
                                                                                    0.0
                                                                                },
                                                                            ),
                                                                    )
                                                                    .into_any_element()
                                                            } else {
                                                                div()
                                                                    .id(format!(
                                                                        "speaker-name-{sp_id}"
                                                                    ))
                                                                    .cursor_text()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(13.5))
                                                                    .text_color(rgba(
                                                                        t_copy.text_primary,
                                                                    ))
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        move |_, _, cx| {
                                                                            let _ = root_name
                                                                                .update(cx, |r, cx| {
                                                                                    r.begin_rename_speaker(sp_id, cx);
                                                                                });
                                                                            cx.stop_propagation();
                                                                        },
                                                                    )
                                                                    .child(sp.name.clone())
                                                                    .into_any_element()
                                                            })
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(11.5))
                                                                    .text_color(rgba(
                                                                        t_copy.text_muted,
                                                                    ))
                                                                    .child(subtitle),
                                                            ),
                                                    ),
                                            )
                                            // Color palette swatches (11 botanical speaker accents) + dropdown + delete
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(4.))
                                                    .flex_shrink_0()
                                                    .children((0..SPEAKER_ACCENT_COUNT).map(
                                                        |c_idx| {
                                                            let c_acc =
                                                                t_copy.speaker_accent(c_idx as u32);
                                                            let is_cur =
                                                                (sp.color_idx as usize
                                                                    % SPEAKER_ACCENT_COUNT)
                                                                    == c_idx;
                                                            let root_c = root.clone();
                                                            div()
                                                                .id(format!(
                                                                    "sp-clr-{sp_id}-{c_idx}"
                                                                ))
                                                                .w(rem(14.))
                                                                .h(rem(14.))
                                                                .rounded(rem(99.))
                                                                .bg(rgba(c_acc.bg))
                                                                .border_1()
                                                                .border_color(rgba(if is_cur {
                                                                    c_acc.text
                                                                } else {
                                                                    c_acc.border
                                                                }))
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    move |_, _, cx| {
                                                                        let _ = root_c.update(
                                                                            cx,
                                                                            |r, cx| {
                                                                                r.set_speaker_color(
                                                                                    sp_id,
                                                                                    c_idx as u32,
                                                                                    cx,
                                                                                );
                                                                            },
                                                                        );
                                                                        cx.stop_propagation();
                                                                    },
                                                                )
                                                                .when(is_cur, |d| {
                                                                    d.child(
                                                                        div()
                                                                            .w(rem(5.))
                                                                            .h(rem(5.))
                                                                            .rounded(rem(99.))
                                                                            .bg(rgba(c_acc.text)),
                                                                    )
                                                                })
                                                        },
                                                    ))
                                                    .child(
                                                        div()
                                                            .id(format!("sp-exp-{sp_id}"))
                                                            .ml(rem(4.))
                                                            .w(rem(24.))
                                                            .h(rem(24.))
                                                            .rounded(rem(7.))
                                                            .bg(rgba(if is_expanded {
                                                                t_copy.bg_hover
                                                            } else {
                                                                t_copy.bg_elevated
                                                            }))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_expand.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.toggle_speaker_expanded(
                                                                                sp_id, cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(
                                                                svg()
                                                                    .data(ICON_CHEVRON_DOWN)
                                                                    .w(rem(13.))
                                                                    .h(rem(13.))
                                                                    .text_color(rgba(
                                                                        if is_expanded {
                                                                            t_copy.text_primary
                                                                        } else {
                                                                            t_copy.text_muted
                                                                        },
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(format!("sp-del-{sp_id}"))
                                                            .w(rem(24.))
                                                            .h(rem(24.))
                                                            .rounded(rem(7.))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .cursor_pointer()
                                                            .hover(|s| {
                                                                s.bg(rgba(t_copy.bg_hover))
                                                            })
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_del.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.delete_speaker_profile(
                                                                                sp_id, cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(
                                                                svg()
                                                                    .data(ICON_TRASH)
                                                                    .w(rem(13.))
                                                                    .h(rem(13.))
                                                                    .text_color(rgba(
                                                                        t_copy.text_muted,
                                                                    )),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    // Bottom action bar: voiceprint recording controls
                                    .child(if let Some(en) = active_enroll {
                                        div()
                                            .pl(rem(42.))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(rem(10.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(8.))
                                                    .child(
                                                        div()
                                                            .w(rem(8.))
                                                            .h(rem(8.))
                                                            .rounded(rem(99.))
                                                            .bg(rgba(if en.processing {
                                                                t_copy.accent
                                                            } else {
                                                                t_copy.error
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .text_size(rem(12.))
                                                            .text_color(rgba(t_copy.text_primary))
                                                            .child(if en.processing {
                                                                "Extracting voiceprint…".to_string()
                                                            } else {
                                                                let src = match en.source {
                                                                    SpeakerChannel::Mic => "Mic",
                                                                    SpeakerChannel::Desktop => {
                                                                        "Desktop Audio"
                                                                    }
                                                                };
                                                                format!(
                                                                    "Listening ({src}) · {:.1}s",
                                                                    en.elapsed_secs
                                                                )
                                                            }),
                                                    )
                                                    .when(!en.processing, |el_lv| {
                                                        let bar_w =
                                                            (en.level * 64.0).clamp(4.0, 64.0);
                                                        el_lv.child(
                                                            div()
                                                                .w(rem(64.))
                                                                .h(rem(5.))
                                                                .rounded(rem(99.))
                                                                .bg(rgba(t_copy.bg_sunken))
                                                                .overflow_hidden()
                                                                .child(
                                                                    div()
                                                                        .h_full()
                                                                        .w(rem(bar_w))
                                                                        .rounded(rem(99.))
                                                                        .bg(rgba(acc.text)),
                                                                ),
                                                        )
                                                    }),
                                            )
                                            .when(!en.processing, |el_btns| {
                                                el_btns.child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(rem(6.))
                                                        .child(
                                                            div()
                                                                .id(format!(
                                                                    "sp-en-cancel-{sp_id}"
                                                                ))
                                                                .h(rem(24.))
                                                                .px(rem(9.))
                                                                .rounded(rem(6.))
                                                                .bg(rgba(t_copy.bg_sunken))
                                                                .border_1()
                                                                .border_color(rgba(
                                                                    t_copy.border_color,
                                                                ))
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .font_family(FONT_UI)
                                                                .text_size(rem(11.5))
                                                                .text_color(rgba(
                                                                    t_copy.text_secondary,
                                                                ))
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    move |_, _, cx| {
                                                                        let _ = root_cancel.update(
                                                                            cx,
                                                                            |r, cx| {
                                                                                r.cancel_speaker_enroll(cx);
                                                                            },
                                                                        );
                                                                        cx.stop_propagation();
                                                                    },
                                                                )
                                                                .child("Cancel"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id(format!("sp-en-done-{sp_id}"))
                                                                .h(rem(24.))
                                                                .px(rem(9.))
                                                                .rounded(rem(6.))
                                                                .bg(rgba(acc.bg))
                                                                .border_1()
                                                                .border_color(rgba(acc.border))
                                                                .cursor_pointer()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(rem(4.))
                                                                .font_family(FONT_UI)
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_size(rem(11.5))
                                                                .text_color(rgba(acc.text))
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    move |_, _, cx| {
                                                                        let _ = root_done.update(
                                                                            cx,
                                                                            |r, cx| {
                                                                                r.finish_speaker_enroll(cx);
                                                                            },
                                                                        );
                                                                        cx.stop_propagation();
                                                                    },
                                                                )
                                                                .child(
                                                                    svg()
                                                                        .data(ICON_STOP)
                                                                        .w(rem(9.))
                                                                        .h(rem(9.))
                                                                        .text_color(rgba(acc.text)),
                                                                )
                                                                .child("Save Sample"),
                                                        ),
                                                )
                                            })
                                            .into_any_element()
                                    } else {
                                        div()
                                            .pl(rem(42.))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(6.))
                                            .child(
                                                div()
                                                    .id(format!("sp-rec-mic-{sp_id}"))
                                                    .h(rem(24.))
                                                    .px(rem(9.))
                                                    .rounded(rem(6.))
                                                    .bg(rgba(t_copy.bg_sunken))
                                                    .border_1()
                                                    .border_color(rgba(t_copy.border_subtle))
                                                    .when(!any_enrolling, |b| {
                                                        b.cursor_pointer()
                                                            .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_mic.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.start_speaker_enroll(
                                                                                sp_id,
                                                                                SpeakerChannel::Mic,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                    })
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(5.))
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(11.5))
                                                    .text_color(rgba(t_copy.text_secondary))
                                                    .child(
                                                        svg()
                                                            .data(ICON_PLAY)
                                                            .w(rem(9.))
                                                            .h(rem(9.))
                                                            .text_color(rgba(acc.text)),
                                                    )
                                                    .child("Record Voice Note"),
                                            )
                                            .child(
                                                div()
                                                    .id(format!("sp-rec-desk-{sp_id}"))
                                                    .h(rem(24.))
                                                    .px(rem(9.))
                                                    .rounded(rem(6.))
                                                    .bg(rgba(t_copy.bg_sunken))
                                                    .border_1()
                                                    .border_color(rgba(t_copy.border_subtle))
                                                    .when(!any_enrolling, |b| {
                                                        b.cursor_pointer()
                                                            .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_desk.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.start_speaker_enroll(
                                                                                sp_id,
                                                                                SpeakerChannel::Desktop,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                    })
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(5.))
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(11.5))
                                                    .text_color(rgba(t_copy.text_secondary))
                                                    .child(
                                                        svg()
                                                            .data(ICON_PLAY)
                                                            .w(rem(9.))
                                                            .h(rem(9.))
                                                            .text_color(rgba(t_copy.text_muted)),
                                                    )
                                                    .child("Sample from Audio"),
                                            )
                                            .into_any_element()
                                    })
                                    // Expandable voice-sample playback dropdown
                                    .when(is_expanded, |row_el| {
                                        row_el.child(
                                            div()
                                                .ml(rem(42.))
                                                .mt(rem(2.))
                                                .p(rem(8.))
                                                .rounded(rem(8.))
                                                .bg(rgba(t_copy.bg_sunken))
                                                .border_1()
                                                .border_color(rgba(t_copy.border_subtle))
                                                .flex()
                                                .flex_col()
                                                .gap(rem(5.))
                                                .when(wav_samples.is_empty(), |el_empty| {
                                                    el_empty.child(
                                                        div()
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(11.5))
                                                            .text_color(rgba(t_copy.text_muted))
                                                            .child("No playable audio clips saved yet — record a voice note or sample from audio."),
                                                    )
                                                })
                                                .children(wav_samples.into_iter().enumerate().map(
                                                    |(idx, sample)| {
                                                        let is_playing = playing_sample_path
                                                            .is_some_and(|p| p == sample.path);
                                                        let play_path = sample.path.clone();
                                                        let del_path = sample.path.clone();
                                                        let root_play = root.clone();
                                                        let root_sdel = root.clone();
                                                        div()
                                                            .id(format!("sp-wav-{sp_id}-{idx}"))
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_between()
                                                            .gap(rem(8.))
                                                            .px(rem(6.))
                                                            .py(rem(4.))
                                                            .rounded(rem(6.))
                                                            .bg(rgba(if is_playing {
                                                                acc.bg
                                                            } else {
                                                                t_copy.bg_elevated
                                                            }))
                                                            .border_1()
                                                            .border_color(rgba(if is_playing {
                                                                acc.border
                                                            } else {
                                                                t_copy.border_subtle
                                                            }))
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(rem(7.))
                                                                    .cursor_pointer()
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        move |_, _, cx| {
                                                                            let p = play_path.clone();
                                                                            let _ = root_play.update(
                                                                                cx,
                                                                                |r, cx| {
                                                                                    r.toggle_play_speaker_sample(
                                                                                        p, cx,
                                                                                    );
                                                                                },
                                                                            );
                                                                            cx.stop_propagation();
                                                                        },
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .w(rem(20.))
                                                                            .h(rem(20.))
                                                                            .rounded(rem(99.))
                                                                            .bg(rgba(acc.bg))
                                                                            .border_1()
                                                                            .border_color(rgba(
                                                                                acc.border,
                                                                            ))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .child(
                                                                                svg()
                                                                                    .data(
                                                                                        if is_playing
                                                                                        {
                                                                                            ICON_STOP
                                                                                        } else {
                                                                                            ICON_PLAY
                                                                                        },
                                                                                    )
                                                                                    .w(rem(8.5))
                                                                                    .h(rem(8.5))
                                                                                    .text_color(
                                                                                        rgba(
                                                                                            acc.text,
                                                                                        ),
                                                                                    ),
                                                                            ),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .font_family(FONT_UI)
                                                                            .font_weight(
                                                                                FontWeight::MEDIUM,
                                                                            )
                                                                            .text_size(rem(12.))
                                                                            .text_color(rgba(
                                                                                if is_playing {
                                                                                    acc.text
                                                                                } else {
                                                                                    t_copy.text_primary
                                                                                },
                                                                            ))
                                                                            .child(format!(
                                                                                "Voice Sample {}",
                                                                                idx + 1
                                                                            )),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .font_family(FONT_MONO)
                                                                            .text_size(rem(11.))
                                                                            .text_color(rgba(
                                                                                if is_playing {
                                                                                    acc.text_muted
                                                                                } else {
                                                                                    t_copy.text_muted
                                                                                },
                                                                            ))
                                                                            .child(format!(
                                                                                "{:.1}s",
                                                                                sample.duration_secs
                                                                            )),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id(format!(
                                                                        "sp-wav-del-{sp_id}-{idx}"
                                                                    ))
                                                                    .w(rem(20.))
                                                                    .h(rem(20.))
                                                                    .rounded(rem(5.))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .cursor_pointer()
                                                                    .hover(|s| {
                                                                        s.bg(rgba(t_copy.bg_hover))
                                                                    })
                                                                    .on_mouse_down(
                                                                        MouseButton::Left,
                                                                        move |_, _, cx| {
                                                                            let p = del_path.clone();
                                                                            let _ = root_sdel.update(
                                                                                cx,
                                                                                |r, cx| {
                                                                                    r.delete_speaker_sample(
                                                                                        p, cx,
                                                                                    );
                                                                                },
                                                                            );
                                                                            cx.stop_propagation();
                                                                        },
                                                                    )
                                                                    .child(
                                                                        svg()
                                                                            .data(ICON_TRASH)
                                                                            .w(rem(11.))
                                                                            .h(rem(11.))
                                                                            .text_color(rgba(
                                                                                t_copy.text_muted,
                                                                            )),
                                                                    ),
                                                            )
                                                    },
                                                )),
                                        )
                                    })
                            })),
                    )
                }),
        )
        .into_any_element()
}
