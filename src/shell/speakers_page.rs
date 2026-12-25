//! Speakers management page:
//! - Matches komma's note-list layout (separated 12px-rounded rows, 30x30 icon badge,
//!   13.5/12 typography, 26x26 7px-rounded action buttons with 17px SVG icons & smooth hover fades).
//! - Clicking a speaker's Voice Clips button smoothly fades in an anchored `bg_canvas` popup modal
//!   with two 50%-width Record Mic / Record Desktop buttons (custom icons, `bg_canvas`/`border_subtle`
//!   -> `bg_hover`/`border_color` fade), `text_primary` hover overlay on Save, and a scrollable
//!   (`max_h(220)`) list of `bg_elevated` minimal waveform voice clips below.

use std::collections::HashMap;
use std::path::Path;

use gpui::{
    AnyElement, FontWeight, MouseButton, ScrollHandle, WeakEntity, deferred, div, prelude::*, px,
    rgba, svg,
};

use super::root::RootView;
use super::smooth_scroll::{SmoothScrollId, smooth_scroll_wrapper};
use crate::diarize::SpeakerSampleFile;
use crate::icons::{
    ICON_PLAY, ICON_PLUS, ICON_RECORD_DESKTOP, ICON_RECORD_MIC, ICON_RENAME, ICON_SPEAKERS,
    ICON_STOP, ICON_TRASH, ICON_VOICE_CLIPS, speaker_icon_by_name,
};
use crate::models::{DownloadProgress, WESPEAKER_RESNET34_ID};
use crate::persist::{SpeakerChannel, SpeakerProfileRecord};
use crate::theme::{FONT_MONO, FONT_SERIF, FONT_UI, Theme, lerp_rgb, rem, with_alpha};

/// Active voice-clip recording state passed into `render_speakers_page`.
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
    scroll_handle: &ScrollHandle,
    clips_scroll: &ScrollHandle,
    speakers: &[SpeakerProfileRecord],
    popover_speaker_id: Option<i64>,
    popover_progress: f32,
    playing_clip: Option<(&Path, f32)>,
    enroll_ui: Option<&SpeakerEnrollUi>,
    enroll_status: Option<&str>,
    download: Option<&DownloadProgress>,
    model_readiness: &HashMap<String, bool>,
    speaker_clips: &HashMap<i64, Vec<SpeakerSampleFile>>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let model_ready = model_readiness
        .get(WESPEAKER_RESNET34_ID)
        .copied()
        .unwrap_or(false);
    let dl_state = download.filter(|d| d.model_id == WESPEAKER_RESNET34_ID);
    let is_downloading = dl_state.is_some_and(|d| !d.done);
    let dl_frac = dl_state.map(|d| d.fraction()).unwrap_or(0.0);
    let dl_label = dl_state.map(|d| {
        let mb_done = d.bytes_downloaded as f64 / (1024.0 * 1024.0);
        let mb_tot = d.total_bytes as f64 / (1024.0 * 1024.0);
        format!("{:.0}% · {:.0} / {:.0} MB", d.fraction() * 100.0, mb_done, mb_tot)
    });
    let add_fade = fades.get("speakers-add-btn").copied().unwrap_or(0.0);
    let dl_fade = fades.get("speakers-dl-btn").copied().unwrap_or(0.0);
    let root_bg_close = root.clone();
    let root_as = root.clone();
    let scroll_as = scroll_handle.clone();

    div()
        .id("speakers-page")
        .track_scroll(scroll_handle)
        .on_mouse_down(MouseButton::Middle, move |ev, _, cx| {
            let _ = root_as.update(cx, |r, cx| {
                r.start_autoscroll(scroll_as.clone(), ev.position, cx);
            });
            cx.stop_propagation();
        })
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .bg(rgba(t.bg_canvas))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root_bg_close.update(cx, |r, cx| {
                r.close_speaker_clips_popover(cx);
            });
        })
        .child(
            smooth_scroll_wrapper(SmoothScrollId::Page, scroll_handle.clone(), root.clone())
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
                        .gap(rem(18.))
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
                                    let bg = lerp_rgb(t.bg_canvas, t.bg_hover, add_fade);
                                    let bd = lerp_rgb(t.border_subtle, t.border_color, add_fade);
                                    div()
                                        .id("add-speaker-btn")
                                        .h(rem(30.))
                                        .px(rem(10.))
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
                                                r.open_create_speaker_modal(cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_PLUS)
                                                .w(rem(15.))
                                                .h(rem(15.))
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
                                .child("Save short voice clips so Komma recognizes speakers in your transcripts."),
                        ),
                )
                // Model download callout if diarization models aren't downloaded yet
                .when(!model_ready, |el| {
                    let root_dl = root.clone();
                    let root_dl_h = root.clone();
                    let dl_bg = lerp_rgb(t.bg_canvas, t.bg_hover, dl_fade);
                    let dl_bd = lerp_rgb(t.border_subtle, t.border_color, dl_fade);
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
                                                    .child("Speaker Diarization model required"),
                                            )
                                            .child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(12.))
                                                    .text_color(rgba(t.text_muted))
                                                    .child("~32 MB · Runs locally · Unloads when idle"),
                                            ),
                                    )
                                    .when(!is_downloading, |b| {
                                        b.child(
                                            div()
                                                .id("speakers-dl-model-btn")
                                                .h(rem(28.))
                                                .px(rem(11.))
                                                .rounded(rem(7.))
                                                .bg(rgba(dl_bg))
                                                .border_1()
                                                .border_color(rgba(dl_bd))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .font_family(FONT_UI)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(rem(12.))
                                                .text_color(rgba(t.text_primary))
                                                .on_hover(move |hovered, _, cx| {
                                                    let _ = root_dl_h.update(cx, |r, cx| {
                                                        r.animate_fade(
                                                            "speakers-dl-btn",
                                                            if *hovered { 1.0 } else { 0.0 },
                                                            cx,
                                                        );
                                                    });
                                                })
                                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                    let _ = root_dl.update(cx, |r, cx| {
                                                        r.start_model_download(
                                                            WESPEAKER_RESNET34_ID,
                                                            cx,
                                                        );
                                                    });
                                                    cx.stop_propagation();
                                                })
                                                .child("Download"),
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
                                                .rounded(rem(4.))
                                                .bg(rgba(t.bg_active))
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(gpui::relative(dl_frac))
                                                        .rounded(rem(4.))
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
                // Optional status notice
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
                                    .child("No speakers yet"),
                            )
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .text_size(rem(12.5))
                                    .text_color(rgba(t.text_muted))
                                    .text_center()
                                    .child("Add a speaker and record a short 3–5 second voice clip from your mic or desktop audio."),
                            ),
                    )
                })
                // Separated note-list-style speaker rows (bleed -8px each side so row px(8) aligns flush with header & Add Speaker)
                .when(!speakers.is_empty(), |el| {
                    el.child(
                        div()
                            .mx(rem(-8.))
                            .flex()
                            .flex_col()
                            .gap(rem(2.))
                            .children(speakers.iter().map(|sp| {
                                let show_pop = popover_speaker_id == Some(sp.id)
                                    && popover_progress > 0.005;
                                let cached_clips = speaker_clips
                                    .get(&sp.id)
                                    .map(Vec::as_slice)
                                    .unwrap_or(&[]);
                                render_speaker_row(
                                    &t_copy,
                                    root.clone(),
                                    clips_scroll,
                                    sp,
                                    show_pop,
                                    popover_progress,
                                    cached_clips,
                                    playing_clip,
                                    enroll_ui,
                                    fades,
                                )
                            })),
                    )
                }),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_speaker_row(
    t: &Theme,
    root: WeakEntity<RootView>,
    clips_scroll: &ScrollHandle,
    sp: &SpeakerProfileRecord,
    show_popover: bool,
    popover_progress: f32,
    clips: &[SpeakerSampleFile],
    playing_clip: Option<(&Path, f32)>,
    enroll_ui: Option<&SpeakerEnrollUi>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let sp_id = sp.id;
    let acc = t.speaker_accent(sp.color_idx);
    let initial = sp
        .name
        .chars()
        .next()
        .unwrap_or('S')
        .to_uppercase()
        .to_string();
    let clip_count_label = if sp.sample_count <= 0 {
        "No voice clips".to_string()
    } else if sp.sample_count == 1 {
        "1 voice clip".to_string()
    } else {
        format!("{} voice clips", sp.sample_count)
    };

    let row_key = format!("sp-row-hov-{sp_id}");
    let clips_key = format!("sp-clips-hov-{sp_id}");
    let edit_key = format!("sp-edit-hov-{sp_id}");
    let del_key = format!("sp-del-hov-{sp_id}");

    let row_fade = fades.get(&row_key).copied().unwrap_or(0.0);
    let clips_fade = fades.get(&clips_key).copied().unwrap_or(0.0);
    let edit_fade = fades.get(&edit_key).copied().unwrap_or(0.0);
    let del_fade = fades.get(&del_key).copied().unwrap_or(0.0);

    let pop_k = if show_popover {
        popover_progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let row_bg = with_alpha(t.bg_hover, row_fade.max(pop_k));
    let clips_bg = with_alpha(t.bg_active_hover, clips_fade.max(pop_k));
    let clips_fg = lerp_rgb(t.text_muted, t.text_primary, clips_fade.max(pop_k));
    let edit_bg = with_alpha(t.bg_active_hover, edit_fade);
    let edit_fg = lerp_rgb(t.text_muted, t.text_primary, edit_fade);
    let del_bg = with_alpha(t.bg_active_hover, del_fade);
    let del_fg = lerp_rgb(t.text_muted, t.error, del_fade);

    let root_row_h = root.clone();
    let root_row_click = root.clone();
    let root_clips_h = root.clone();
    let root_clips_c = root.clone();
    let root_edit_h = root.clone();
    let root_edit_c = root.clone();
    let root_del_h = root.clone();
    let root_del_c = root.clone();

    div()
        .id(format!("speaker-row-{sp_id}"))
        .relative()
        .w_full()
        .px(rem(8.))
        .py(rem(5.))
        .rounded(rem(12.))
        .bg(rgba(row_bg))
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(10.))
        .cursor_pointer()
        .on_hover(move |hovered, _, cx| {
            let _ = root_row_h.update(cx, |r, cx| {
                r.animate_fade(&row_key, if *hovered { 1.0 } else { 0.0 }, cx);
            });
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root_row_click.update(cx, |r, cx| {
                r.toggle_speaker_clips_popover(sp_id, cx);
            });
            cx.stop_propagation();
        })
        // 30x30 icon / initial badge (exact match to note list)
        .child(
            div()
                .w(rem(30.))
                .h(rem(30.))
                .rounded(rem(8.))
                .bg(rgba(acc.bg))
                .border_1()
                .border_color(rgba(acc.border))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .when(!sp.icon.is_empty(), |b| {
                    b.child(
                        svg()
                            .data(speaker_icon_by_name(&sp.icon))
                            .w(rem(16.))
                            .h(rem(16.))
                            .text_color(rgba(acc.text)),
                    )
                })
                .when(sp.icon.is_empty(), |b| {
                    b.font_family(FONT_SERIF)
                        .font_weight(FontWeight::BOLD)
                        .text_size(rem(12.))
                        .text_color(rgba(acc.text))
                        .child(initial)
                }),
        )
        // Speaker name + clip count (exact match to note title + "Me" subtitle)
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
                        .text_color(rgba(t.text_primary))
                        .child(sp.name.clone()),
                )
                .child(
                    div()
                        .font_family(FONT_UI)
                        .text_size(rem(12.))
                        .line_height(rem(16.))
                        .text_color(rgba(t.text_muted))
                        .child(clip_count_label),
                ),
        )
        // Right action buttons: Voice Clips popover trigger, Edit modal, Delete (all 26x26 rounded(7), 17px icons)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(3.))
                .flex_shrink_0()
                // Anchored Voice Clips button + animated popup modal
                .child(
                    div()
                        .relative()
                        .child(
                            div()
                                .id(format!("sp-clips-btn-{sp_id}"))
                                .w(rem(26.))
                                .h(rem(26.))
                                .rounded(rem(7.))
                                .bg(rgba(clips_bg))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_hover(move |hovered, _, cx| {
                                    let _ = root_clips_h.update(cx, |r, cx| {
                                        r.animate_fade(
                                            &clips_key,
                                            if *hovered { 1.0 } else { 0.0 },
                                            cx,
                                        );
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    let _ = root_clips_c.update(cx, |r, cx| {
                                        r.toggle_speaker_clips_popover(sp_id, cx);
                                    });
                                    cx.stop_propagation();
                                })
                                .child(
                                    svg()
                                        .data(ICON_VOICE_CLIPS)
                                        .w(rem(17.))
                                        .h(rem(17.))
                                        .text_color(rgba(clips_fg)),
                                ),
                        )
                        .when(show_popover, |el| {
                            el.child(render_voice_clips_popover(
                                t,
                                root.clone(),
                                clips_scroll,
                                sp,
                                popover_progress,
                                clips,
                                playing_clip,
                                enroll_ui,
                                fades,
                            ))
                        }),
                )
                // Edit speaker button (opens Edit Speaker modal)
                .child(
                    div()
                        .id(format!("sp-edit-{sp_id}"))
                        .w(rem(26.))
                        .h(rem(26.))
                        .rounded(rem(7.))
                        .bg(rgba(edit_bg))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_hover(move |hovered, _, cx| {
                            let _ = root_edit_h.update(cx, |r, cx| {
                                r.animate_fade(&edit_key, if *hovered { 1.0 } else { 0.0 }, cx);
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = root_edit_c.update(cx, |r, cx| {
                                r.open_edit_speaker_modal(sp_id, cx);
                            });
                            cx.stop_propagation();
                        })
                        .child(
                            svg()
                                .data(ICON_RENAME)
                                .w(rem(17.))
                                .h(rem(17.))
                                .text_color(rgba(edit_fg)),
                        ),
                )
                // Delete speaker button (exact match to note delete button)
                .child(
                    div()
                        .id(format!("sp-del-{sp_id}"))
                        .w(rem(26.))
                        .h(rem(26.))
                        .rounded(rem(7.))
                        .bg(rgba(del_bg))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_hover(move |hovered, _, cx| {
                            let _ = root_del_h.update(cx, |r, cx| {
                                r.animate_fade(&del_key, if *hovered { 1.0 } else { 0.0 }, cx);
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = root_del_c.update(cx, |r, cx| {
                                r.open_delete_speaker_modal(sp_id, cx);
                            });
                            cx.stop_propagation();
                        })
                        .child(
                            svg()
                                .data(ICON_TRASH)
                                .w(rem(17.))
                                .h(rem(17.))
                                .text_color(rgba(del_fg)),
                        ),
                ),
        )
        .into_any_element()
}

/// Anchored `bg_canvas` popup modal next to the Voice Clips button:
/// - Smooth fade in/out via `popover_progress`.
/// - Top: two 50%-width buttons (Record Mic / Record Desktop) with custom icons and
///   `bg_canvas`/`border_subtle` -> `bg_hover`/`border_color` fade transitions.
/// - Bottom: scrollable (`max_h(220)`) list of `bg_elevated` minimal waveform voice clips.
#[allow(clippy::too_many_arguments)]
fn render_voice_clips_popover(
    t: &Theme,
    root: WeakEntity<RootView>,
    clips_scroll: &ScrollHandle,
    sp: &SpeakerProfileRecord,
    popover_progress: f32,
    clips: &[SpeakerSampleFile],
    playing_clip: Option<(&Path, f32)>,
    enroll_ui: Option<&SpeakerEnrollUi>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let sp_id = sp.id;
    let acc = t.speaker_accent(sp.color_idx);
    let active_enroll = enroll_ui.filter(|e| e.speaker_id == sp_id);
    let any_enrolling = enroll_ui.is_some();

    let p = popover_progress.clamp(0.0, 1.0);
    let eased = p * p * (3.0 - 2.0 * p);

    let mic_key = format!("sp-pop-mic-{sp_id}");
    let desk_key = format!("sp-pop-desk-{sp_id}");
    let cancel_key = format!("sp-pop-cancel-{sp_id}");
    let save_key = format!("sp-pop-save-{sp_id}");
    let mic_fade = fades.get(&mic_key).copied().unwrap_or(0.0);
    let desk_fade = fades.get(&desk_key).copied().unwrap_or(0.0);
    let cancel_fade = fades.get(&cancel_key).copied().unwrap_or(0.0);
    let save_fade = fades.get(&save_key).copied().unwrap_or(0.0);

    let root_mic_h = root.clone();
    let root_mic_c = root.clone();
    let root_desk_h = root.clone();
    let root_desk_c = root.clone();
    let root_cancel_h = root.clone();
    let root_cancel_c = root.clone();
    let root_save_h = root.clone();
    let root_save_c = root.clone();
    let t_copy = *t;

    deferred(
        div()
            .id(format!("sp-clips-popover-{sp_id}"))
            .occlude()
            .absolute()
            .top(rem(32.0 - 4.0 * (1.0 - eased)))
            .right_0()
            .w(rem(316.))
            .p(rem(10.))
            .rounded(rem(12.))
            .bg(rgba(t.bg_canvas))
            .border_1()
            .border_color(rgba(t.border_color))
            .shadow(vec![t.shadow_lg()])
            .opacity(eased)
            .flex()
            .flex_col()
            .gap(rem(8.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            // Top bar: either live recording controls OR 50/50 Mic & Desktop record buttons
            .child(if let Some(en) = active_enroll {
                let bar_w = (en.level * 60.0).clamp(4.0, 60.0);
                let cancel_bg = lerp_rgb(t_copy.bg_canvas, t_copy.bg_hover, cancel_fade);
                let cancel_bd = lerp_rgb(t_copy.border_subtle, t_copy.border_color, cancel_fade);
                div()
                    .w_full()
                    .px(rem(9.))
                    .py(rem(8.))
                    .rounded(rem(9.))
                    .bg(rgba(t_copy.bg_elevated))
                    .border_1()
                    .border_color(rgba(t_copy.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(rem(8.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(rem(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(7.))
                                    .child(
                                        div()
                                            .w(rem(7.))
                                            .h(rem(7.))
                                            .rounded(rem(4.))
                                            .bg(rgba(if en.processing {
                                                t_copy.accent
                                            } else {
                                                t_copy.error
                                            })),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(rem(11.5))
                                            .text_color(rgba(t_copy.text_primary))
                                            .child(if en.processing {
                                                "Saving voice clip…".to_string()
                                            } else {
                                                let src = match en.source {
                                                    SpeakerChannel::Mic => "Mic",
                                                    SpeakerChannel::Desktop => "Desktop",
                                                };
                                                format!("{src} · {:.1}s", en.elapsed_secs)
                                            }),
                                    ),
                            )
                            .when(!en.processing, |el_lv| {
                                el_lv.child(
                                    div()
                                        .w(rem(60.))
                                        .h(rem(4.))
                                        .rounded(rem(2.))
                                        .bg(rgba(t_copy.bg_sunken))
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(rem(bar_w))
                                                .rounded(rem(2.))
                                                .bg(rgba(acc.text)),
                                        ),
                                )
                            }),
                    )
                    .when(!en.processing, |el_btns| {
                        el_btns.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .gap(rem(6.))
                                .child(
                                    div()
                                        .id(format!("sp-en-cancel-{sp_id}"))
                                        .flex_1()
                                        .h(rem(28.))
                                        .rounded(rem(8.))
                                        .bg(rgba(cancel_bg))
                                        .border_1()
                                        .border_color(rgba(cancel_bd))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_family(FONT_UI)
                                        .text_size(rem(12.))
                                        .text_color(rgba(t_copy.text_secondary))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_cancel_h.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    &cancel_key,
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_cancel_c.update(cx, |r, cx| {
                                                r.cancel_speaker_enroll(cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child("Cancel"),
                                )
                                .child(
                                    div()
                                        .id(format!("sp-en-done-{sp_id}"))
                                        .relative()
                                        .flex_1()
                                        .h(rem(28.))
                                        .rounded(rem(8.))
                                        .bg(rgba(acc.bg))
                                        .border_1()
                                        .border_color(rgba(acc.border))
                                        .overflow_hidden()
                                        .cursor_pointer()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_center()
                                        .gap(rem(5.))
                                        .font_family(FONT_UI)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_size(rem(12.))
                                        .text_color(rgba(acc.text))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_save_h.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    &save_key,
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_save_c.update(cx, |r, cx| {
                                                r.finish_speaker_enroll(cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .when(save_fade > 0.005, |b| {
                                            b.child(
                                                div()
                                                    .absolute()
                                                    .inset_0()
                                                    .bg(rgba(with_alpha(
                                                        t_copy.text_primary,
                                                        0.09 * save_fade,
                                                    ))),
                                            )
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_STOP)
                                                .w(rem(10.))
                                                .h(rem(10.))
                                                .text_color(rgba(acc.text)),
                                        )
                                        .child("Save"),
                                ),
                        )
                    })
                    .into_any_element()
            } else {
                let mic_bg = lerp_rgb(t_copy.bg_canvas, t_copy.bg_hover, mic_fade);
                let mic_bd = lerp_rgb(t_copy.border_subtle, t_copy.border_color, mic_fade);
                let desk_bg = lerp_rgb(t_copy.bg_canvas, t_copy.bg_hover, desk_fade);
                let desk_bd = lerp_rgb(t_copy.border_subtle, t_copy.border_color, desk_fade);
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(6.))
                    .child(
                        div()
                            .id(format!("sp-rec-mic-{sp_id}"))
                            .flex_1()
                            .h(rem(32.))
                            .rounded(rem(8.))
                            .bg(rgba(mic_bg))
                            .border_1()
                            .border_color(rgba(mic_bd))
                            .when(!any_enrolling, |b| {
                                b.cursor_pointer()
                                    .on_hover(move |hovered, _, cx| {
                                        let _ = root_mic_h.update(cx, |r, cx| {
                                            r.animate_fade(
                                                &mic_key,
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    })
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = root_mic_c.update(cx, |r, cx| {
                                            r.start_speaker_enroll(
                                                sp_id,
                                                SpeakerChannel::Mic,
                                                cx,
                                            );
                                        });
                                        cx.stop_propagation();
                                    })
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap(rem(6.))
                            .font_family(FONT_UI)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(rem(12.))
                            .text_color(rgba(t_copy.text_primary))
                            .child(
                                svg()
                                    .data(ICON_RECORD_MIC)
                                    .w(rem(16.))
                                    .h(rem(16.))
                                    .text_color(rgba(lerp_rgb(
                                        t_copy.text_secondary,
                                        t_copy.text_primary,
                                        mic_fade,
                                    ))),
                            )
                            .child("Record Mic"),
                    )
                    .child(
                        div()
                            .id(format!("sp-rec-desk-{sp_id}"))
                            .flex_1()
                            .h(rem(32.))
                            .rounded(rem(8.))
                            .bg(rgba(desk_bg))
                            .border_1()
                            .border_color(rgba(desk_bd))
                            .when(!any_enrolling, |b| {
                                b.cursor_pointer()
                                    .on_hover(move |hovered, _, cx| {
                                        let _ = root_desk_h.update(cx, |r, cx| {
                                            r.animate_fade(
                                                &desk_key,
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    })
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = root_desk_c.update(cx, |r, cx| {
                                            r.start_speaker_enroll(
                                                sp_id,
                                                SpeakerChannel::Desktop,
                                                cx,
                                            );
                                        });
                                        cx.stop_propagation();
                                    })
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap(rem(6.))
                            .font_family(FONT_UI)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(rem(12.))
                            .text_color(rgba(t_copy.text_primary))
                            .child(
                                svg()
                                    .data(ICON_RECORD_DESKTOP)
                                    .w(rem(16.))
                                    .h(rem(16.))
                                    .text_color(rgba(lerp_rgb(
                                        t_copy.text_secondary,
                                        t_copy.text_primary,
                                        desk_fade,
                                    ))),
                            )
                            .child("Record Desktop"),
                    )
                    .into_any_element()
            })
            // Scrollable voice clips list (max_h 220px)
            .child(
                div()
                    .id(format!("sp-clips-scroll-{sp_id}"))
                    .track_scroll(clips_scroll)
                    .w_full()
                    .max_h(rem(220.))
                    .overflow_y_scroll()
                    .on_scroll_wheel(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        smooth_scroll_wrapper(
                            SmoothScrollId::SpeakerClipsList,
                            clips_scroll.clone(),
                            root.clone(),
                        )
                        .flex()
                        .flex_col()
                        .gap(rem(6.))
                        .when(clips.is_empty(), |el_empty| {
                            el_empty.child(
                                div()
                                    .py(rem(14.))
                                    .text_center()
                                    .font_family(FONT_UI)
                                    .text_size(rem(12.))
                                    .text_color(rgba(t_copy.text_muted))
                                    .child("No voice clips yet."),
                            )
                        })
                        .children(clips.iter().enumerate().map(|(idx, clip)| {
                            render_voice_clip_row(
                                &t_copy,
                                root.clone(),
                                sp_id,
                                idx,
                                clip,
                                playing_clip,
                                fades,
                            )
                        })),
                    ),
            ),
    )
    .with_priority(900)
    .into_any_element()
}

/// Minimal `bg_elevated` waveform voice clip card with standard komma rounding (9px),
/// smooth button hover fades, play/stop on left, and live left-to-right progress.
fn render_voice_clip_row(
    t: &Theme,
    root: WeakEntity<RootView>,
    sp_id: i64,
    idx: usize,
    clip: &SpeakerSampleFile,
    playing_clip: Option<(&Path, f32)>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let is_playing = playing_clip.is_some_and(|(p, _)| p == clip.path);
    let progress = if is_playing {
        playing_clip.map(|(_, frac)| frac).unwrap_or(0.0)
    } else {
        0.0
    };
    let play_path = clip.path.clone();
    let del_path = clip.path.clone();
    let play_key = format!("sp-wav-play-hov-{sp_id}-{idx}");
    let del_key = format!("sp-wav-del-hov-{sp_id}-{idx}");
    let play_fade = fades.get(&play_key).copied().unwrap_or(0.0);
    let del_fade = fades.get(&del_key).copied().unwrap_or(0.0);

    let root_play_h = root.clone();
    let root_play_c = root.clone();
    let root_del_h = root.clone();
    let root_del_c = root.clone();

    let total_bars = clip.peaks.len().max(1);
    let played_bar_color = t.text_primary;
    let unplayed_bar_color = with_alpha(t.text_muted, 0.34);

    div()
        .id(format!("sp-wav-{sp_id}-{idx}"))
        .w_full()
        .h(rem(38.))
        .px(rem(8.))
        .rounded(rem(9.))
        .bg(rgba(t.bg_elevated))
        .border_1()
        .border_color(rgba(if is_playing {
            t.border_color
        } else {
            t.border_subtle
        }))
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(8.))
        // Play / Stop button on the left
        .child(
            div()
                .id(format!("sp-wav-play-{sp_id}-{idx}"))
                .w(rem(24.))
                .h(rem(24.))
                .rounded(rem(6.))
                .bg(rgba(with_alpha(t.bg_hover, play_fade)))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_hover(move |hovered, _, cx| {
                    let _ = root_play_h.update(cx, |r, cx| {
                        r.animate_fade(&play_key, if *hovered { 1.0 } else { 0.0 }, cx);
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let p = play_path.clone();
                    let _ = root_play_c.update(cx, |r, cx| {
                        r.toggle_play_speaker_sample(p, cx);
                    });
                    cx.stop_propagation();
                })
                .child(
                    svg()
                        .data(if is_playing { ICON_STOP } else { ICON_PLAY })
                        .w(rem(13.))
                        .h(rem(13.))
                        .text_color(rgba(t.text_primary)),
                ),
        )
        // Centered waveform bars with live left-to-right progress
        .child(
            div()
                .flex_1()
                .h(rem(22.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rem(1.5))
                .children(clip.peaks.iter().enumerate().map(|(bi, &amp)| {
                    let bar_frac = (bi as f32 + 0.5) / (total_bars as f32);
                    let filled = is_playing && bar_frac <= progress;
                    let bar_h = (amp * 20.0).clamp(3.0, 20.0);
                    div()
                        .w(rem(2.))
                        .h(rem(bar_h))
                        .rounded(rem(2.))
                        .bg(rgba(if filled {
                            played_bar_color
                        } else {
                            unplayed_bar_color
                        }))
                })),
        )
        // Duration + delete button on the right
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(4.))
                .flex_shrink_0()
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(rem(10.5))
                        .text_color(rgba(t.text_muted))
                        .child(format!("{:.1}s", clip.duration_secs)),
                )
                .child(
                    div()
                        .id(format!("sp-wav-del-{sp_id}-{idx}"))
                        .w(rem(22.))
                        .h(rem(22.))
                        .rounded(rem(6.))
                        .bg(rgba(with_alpha(t.bg_hover, del_fade)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_hover(move |hovered, _, cx| {
                            let _ = root_del_h.update(cx, |r, cx| {
                                r.animate_fade(&del_key, if *hovered { 1.0 } else { 0.0 }, cx);
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let p = del_path.clone();
                            let _ = root_del_c.update(cx, |r, cx| {
                                r.open_delete_speaker_sample_modal(p, cx);
                            });
                            cx.stop_propagation();
                        })
                        .child(
                            svg()
                                .data(ICON_TRASH)
                                .w(rem(13.))
                                .h(rem(13.))
                                .text_color(rgba(lerp_rgb(t.text_muted, t.error, del_fade))),
                        ),
                ),
        )
        .into_any_element()
}
