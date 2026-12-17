//! Home, Space, Folder, and Models pages.
//! - Home: clean, header-less compact list of notes grouped by Today / Yesterday / Weekly ranges.
//! - Folder: Granola-style left-aligned icon + serif title, description, [Notes] + [+ Add notes] bar, compact note list.
//! - Space: centered icon + serif title + subtitle, [Notes] + [+ Add notes] bar, compact note list.

use std::collections::HashMap;

use chrono::{Datelike, Duration, Local, TimeZone};
use gpui::{
    AnyElement, FontWeight, MouseButton, WeakEntity, deferred, div, prelude::*, px, rgba, svg,
};

use super::root::RootView;
use crate::icons::{
    FILLED_ICONS, ICON_CHECK, ICON_MODEL_FOLDER, ICON_NOTE, ICON_PLUS, ICON_TRASH, icon_by_name,
};
use crate::models::{
    BLURB_BRIEF_1_7B_ID, BLURB_JOT_0_6B_ID, DownloadProgress, PARAKEET_V3_ID, QWEN3_0_6B_ID,
    QWEN3_1_7B_ID, QWEN3_4B_ID, files_for_model,
    is_model_downloaded, open_models_folder,
};
use crate::persist::{FolderRecord, MeetingRecord, SpaceRecord, TabTarget};
use crate::theme::{
    FONT_SERIF, FONT_UI, TAG_COLOR_COUNT, Theme, color_index_from_stored, lerp_rgb, rem,
    with_alpha,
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
                .bg(rgba(t.accent_bg))
                .border_1()
                .border_color(rgba(t.accent_border))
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
                .when(add_fade > 0.005, |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(rem(8.))
                            .bg(rgba(with_alpha(t.text_primary, 0.08 * add_fade))),
                    )
                })
                .child(
                    svg()
                        .data(ICON_PLUS)
                        .w(rem(18.))
                        .h(rem(18.))
                        .text_color(rgba(t.accent_text)),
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
