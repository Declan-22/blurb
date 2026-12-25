//! Right-side collapsible & resizable Transcript Rail (Desktop audio on left, Mic on right).
//!
//! Includes:
//! - Animated two-stage inline search box (border fade -> slide right, X to clear) + match highlighting
//! - Interactive hoverable/draggable scrollbar & top scroll gradient fade-out
//! - Fade-in Audio Device & Transcription Model pickers
//! - Delayed fade-in tooltips on every control button

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, FontWeight, HighlightStyle, MouseButton, ScrollHandle, StyledText, WeakEntity,
    canvas, deferred, div, prelude::*, px, rgba, svg,
};

use super::dropdown::{ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::root::RootView;
use super::smooth_scroll::{SmoothScrollId, smooth_scroll_wrapper};
use super::tooltip::{render_anchored_tooltip, render_anchored_tooltip_with_badge};
use crate::icons::{
    ICON_CHECK, ICON_COPY, ICON_COPY_CHECK, ICON_COPY_CHEVRON, ICON_DIARIZE, ICON_MIC,
    ICON_MINIMIZE, ICON_SEARCH, ICON_SLIDERS, ICON_SPEAKERS, ICON_STAR_FILLED, ICON_STAR_OUTLINE,
    ICON_TRASH, speaker_icon_by_name,
};
use crate::models::{
    COHERE_NANO_Q4_ID, COHERE_NANO_Q8_ID, PARAKEET_V3_ID, asr_short_name,
};
use crate::persist::{SpeakerChannel, SpeakerProfileRecord, TranscriptSegment};
use crate::theme::{FONT_MONO, FONT_UI, Theme, WEIGHT_MEDIUM, lerp_rgb, rem, with_alpha};

const EXPERIMENTAL_FLASK_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<g fill="none">
		<path fill="currentColor" d="m3.88 16.5l1.58-2.08a2 2 0 0 1 1.72-.78l1.78.11a2 2 0 0 1 .43.08l4.64 1.36a2 2 0 0 0 1.26-.04l1.37-.51a2 2 0 0 1 2.46.92l1.17 2.15a2 2 0 0 1-.06 2.02l-1 1.6a2 2 0 0 1-1.7.93H6.64a2 2 0 0 1-1.81-1.16l-1.18-2.55a2 2 0 0 1 .23-2.05" opacity=".2" />
		<path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M8.66 2.2v5.03c0 1.24 0 1.86-.18 2.45a8 8 0 0 1-1.24 2.1l-3.11 4.5a3.82 3.82 0 0 0 3.14 6h9.46a3.82 3.82 0 0 0 3.14-6l-3.12-4.49a8 8 0 0 1-1.25-2.12c-.18-.58-.18-1.2-.18-2.45V2.21" />
		<path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M5.36 14.65a6.5 6.5 0 0 1 3.76-1.08c1.87 0 4.12 1.39 5.95 1.39s2.68-.75 3.03-1.16M6.2 1.8h11.6" />
	</g>
</svg>"#;

const JUMP_ARROW_UP_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 5.5V19m6-8s-4.419-6-6-6s-6 6-6 6" />
</svg>"#;

const JUMP_ARROW_DOWN_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 18.5V5m6 8s-4.419 6-6 6s-6-6-6-6" />
</svg>"#;

pub const DEFAULT_TRANSCRIPT_RAIL_WIDTH: f32 = 360.0;
pub const MIN_TRANSCRIPT_RAIL_WIDTH: f32 = 260.0;
pub const MAX_TRANSCRIPT_RAIL_WIDTH: f32 = 580.0;

const CHEVRON_UP_DOWN_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.6" d="m6 9l6 6l6-6" />
</svg>"#;

const ICON_CLOSE_SM: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.6" d="m18 6l-6 6m0 0l-6 6m6-6l6 6m-6-6L6 6" />
</svg>"#;

const TR_CHECK_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="6 6.5 12 12"><path fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" d="M8 13.75s1.6.912 2.4 2.25c0 0 2.4-5.25 5.6-7"/></svg>"#;

#[allow(clippy::too_many_arguments)]
pub fn render_transcript_rail(
    t: &Theme,
    root: WeakEntity<RootView>,
    segments: &[TranscriptSegment],
    rail_width: f32,
    is_recording: bool,
    active_channel: Option<SpeakerChannel>,
    partial_live: Option<(SpeakerChannel, &str)>,
    anim_secs: f32,
    status_text: Option<&str>,
    scroll_handle: &ScrollHandle,
    audio_settings_scroll: &ScrollHandle,
    scrollbar_dragging: bool,
    audio_settings_open: bool,
    model_picker_open: bool,
    audio_focused_idx: Option<usize>,
    model_focused_idx: Option<usize>,
    popover_progress: f32,
    selected_asr: &str,
    model_readiness: &HashMap<String, bool>,
    audio_inputs: &[String],
    audio_outputs: &[String],
    selected_input: Option<&str>,
    selected_output: Option<&str>,
    fades: &HashMap<String, f32>,
    tooltip_display: Option<&str>,
    tooltip_progress: f32,
    search_query: &str,
    search_open: bool,
    search_progress: f32,
    search_caret_visible: bool,
    reduced_motion: bool,
) -> AnyElement {
    let show_tt = |id: &str| tooltip_display == Some(id) && tooltip_progress > 0.005;

    let t_copy = *t;
    let query_lower = search_query.to_ascii_lowercase();
    let filtered: Vec<&TranscriptSegment> = segments
        .iter()
        .filter(|s| {
            query_lower.is_empty() || s.text.to_ascii_lowercase().contains(&query_lower)
        })
        .collect();

    let mic_bubble_bg = t.accent_bg;

    // Two-stage search box animation:
    // Stage 1 (0.0 -> 0.25): border fades in
    // Stage 2 (0.18 -> 1.0): box slides smoothly right with bg_elevated
    let sp = search_progress.clamp(0.0, 1.0);
    let border_alpha = (sp / 0.25).clamp(0.0, 1.0);
    let slide_raw = ((sp - 0.18) / 0.82).clamp(0.0, 1.0);
    let slide = slide_raw * slide_raw * (3.0 - 2.0 * slide_raw);
    let max_search_extra = (rail_width - 108.0).clamp(100.0, 200.0);
    let search_box_w = 26.0 + max_search_extra * slide;
    let show_close_icon = search_open || sp > 0.18;
    let bubble_max_w = (rail_width - 60.0).max(160.0);

    div()
        .id("transcript-rail")
        .occlude()
        .relative()
        .w(rem(rail_width))
        .h_full()
        .rounded(rem(16.))
        .bg(rgba(t.bg_elevated))
        .border_1()
        .border_color(rgba(t.border_color))
        .shadow(vec![t.shadow_md()])
        .overflow_hidden()
        .flex()
        .flex_col()
        .on_scroll_wheel(|_, _, cx| {
            cx.stop_propagation();
        })
        .on_mouse_move({
            let root = root.clone();
            move |ev, window, cx| {
                let _ = root.update(cx, |r, cx| {
                    r.handle_transcript_mouse_move(ev, window, cx);
                });
            }
        })
        .on_mouse_up(MouseButton::Left, {
            let root = root.clone();
            move |_, _, cx| {
                let _ = root.update(cx, |r, cx| {
                    r.handle_transcript_mouse_up(cx);
                });
            }
        })
        .on_mouse_down(MouseButton::Left, {
            let root = root.clone();
            move |_, _, cx| {
                let _ = root.update(cx, |r, cx| {
                    r.close_transcript_popovers(cx);
                });
                cx.stop_propagation();
            }
        })
        // Rail header: animated expanding Search box + Copy & Minimize buttons (no bottom divider)
        .child(
            div()
                .px(rem(8.))
                .py(rem(6.))
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                // Animated Search container (icon pinned on left, box slides right)
                .child(
                    div()
                        .id("transcript-search-box")
                        .w(rem(search_box_w))
                        .h(rem(26.))
                        .rounded(rem(8.))
                        .bg(rgba(t.bg_elevated))
                        .border_1()
                        .border_color(rgba(with_alpha(t.border_color, border_alpha)))
                        .flex()
                        .flex_row()
                        .items_center()
                        .when(slide > 0.01, |box_el| {
                            box_el.cursor_text().on_mouse_down(MouseButton::Left, {
                                let root = root.clone();
                                move |_, _, cx| {
                                    let _ = root.update(cx, |r, cx| {
                                        r.focus_transcript_search(cx)
                                    });
                                    cx.stop_propagation();
                                }
                            })
                        })
                        // Pinned left icon button (Search -> X when open)
                        .child(
                            div()
                                .id("transcript-search-btn")
                                .relative()
                                .w(rem(24.))
                                .h(rem(24.))
                                .rounded(rem(7.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                .on_hover({
                                    let root = root.clone();
                                    move |hovered, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            if *hovered {
                                                r.set_toolbar_tooltip_hover(
                                                    Some("tr-search"),
                                                    cx,
                                                );
                                            } else {
                                                r.clear_toolbar_tooltip_hover("tr-search", cx);
                                            }
                                        });
                                    }
                                })
                                .on_mouse_down(MouseButton::Left, {
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.dismiss_toolbar_tooltip("tr-search", cx);
                                            r.toggle_transcript_search(cx);
                                        });
                                        cx.stop_propagation();
                                    }
                                })
                                .child(
                                    svg()
                                        .data(if show_close_icon {
                                            ICON_CLOSE_SM
                                        } else {
                                            ICON_SEARCH
                                        })
                                        .w(rem(14.))
                                        .h(rem(14.))
                                        .text_color(rgba(t.text_muted)),
                                                    )
                                                    .when(show_tt("tr-search"), |tt_el| {
                                                        tt_el.child(render_anchored_tooltip(
                                                            if show_close_icon {
                                                                "Clear Search"
                                                            } else {
                                                                "Find in Transcript"
                                                            },
                                                            None,
                                                            tooltip_progress,
                                                            t,
                                                        ))
                                                    }),
                                            )
                                            // Sliding text input area ("Find" placeholder + blinking cursor)
                                            .when(slide > 0.05, |box_el| {
                                                box_el.child(
                                                    div()
                                                        .flex_1()
                                                        .min_w(px(0.))
                                                        .pr(rem(8.))
                                                        .pl(rem(2.))
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .opacity(slide)
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .font_family(FONT_UI)
                                                        .text_size(rem(12.))
                                                        .text_color(rgba(
                                                            if search_query.is_empty() {
                                                                t.text_faint
                                                            } else {
                                                                t.text_primary
                                                            },
                                                        ))
                                                        .when(search_query.is_empty(), |t_el| {
                                                            t_el.child(
                                                                div()
                                                                    .w(px(1.))
                                                                    .h(rem(13.))
                                                                    .bg(rgba(t.text_primary))
                                                                    .opacity(
                                                                        if search_caret_visible {
                                                                            1.0
                                                                        } else {
                                                                            0.0
                                                                        },
                                                                    ),
                                                            )
                                                        })
                                                        .child(if search_query.is_empty() {
                                                            "Find".to_string()
                                                        } else {
                                                            search_query.to_string()
                                                        })
                                                        .when(!search_query.is_empty(), |t_el| {
                                                            t_el.child(
                                                                div()
                                                                    .ml(px(1.))
                                                                    .w(px(1.))
                                                                    .h(rem(13.))
                                                                    .bg(rgba(t.text_primary))
                                                                    .opacity(
                                                                        if search_caret_visible {
                                                                            1.0
                                                                        } else {
                                                                            0.0
                                                                        },
                                                                    ),
                                                            )
                                                        }),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(2.))
                                            .child(
                                                div()
                                                    .id("transcript-copy-btn")
                                                    .relative()
                                                    .w(rem(26.))
                                                    .h(rem(26.))
                                                    .rounded(rem(8.))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgba(t.bg_hover)))
                                                    .on_hover({
                                                        let root = root.clone();
                                                        move |hovered, _, cx| {
                                                            let _ = root.update(cx, |r, cx| {
                                                                if *hovered {
                                                                    r.set_toolbar_tooltip_hover(
                                                                        Some("tr-copy"),
                                                                        cx,
                                                                    );
                                                                } else {
                                                                    r.clear_toolbar_tooltip_hover(
                                                                        "tr-copy",
                                                                        cx,
                                                                    );
                                                                }
                                                            });
                                                        }
                                                    })
                                                    .on_mouse_down(MouseButton::Left, {
                                                        let root = root.clone();
                                                        move |_, _, cx| {
                                                            let _ = root.update(cx, |r, cx| {
                                                                r.dismiss_toolbar_tooltip(
                                                                    "tr-copy",
                                                                    cx,
                                                                );
                                                                r.copy_transcript(cx);
                                                            });
                                                            cx.stop_propagation();
                                                        }
                                                    })
                                                    .child(
                                                        svg()
                                                            .data(ICON_COPY)
                                                            .w(rem(14.))
                                                            .h(rem(14.))
                                                            .text_color(rgba(t.text_muted)),
                                                    )
                                                    .when(show_tt("tr-copy"), |tt_el| {
                                                        tt_el.child(render_anchored_tooltip(
                                                            "Copy Transcript",
                                                            None,
                                                            tooltip_progress,
                                                            t,
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id("transcript-minimize-btn")
                                                    .relative()
                                                    .w(rem(26.))
                                                    .h(rem(26.))
                                                    .rounded(rem(8.))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgba(t.bg_hover)))
                                                    .on_hover({
                                                        let root = root.clone();
                                                        move |hovered, _, cx| {
                                                            let _ = root.update(cx, |r, cx| {
                                                                if *hovered {
                                                                    r.set_toolbar_tooltip_hover(
                                                                        Some("tr-minimize"),
                                                                        cx,
                                                                    );
                                                                } else {
                                                                    r.clear_toolbar_tooltip_hover(
                                                                        "tr-minimize",
                                                                        cx,
                                                                    );
                                                                }
                                                            });
                                                        }
                                                    })
                                                    .on_mouse_down(MouseButton::Left, {
                                                        let root = root.clone();
                                                        move |_, _, cx| {
                                                            let _ = root.update(cx, |r, cx| {
                                                                r.dismiss_toolbar_tooltip(
                                                                    "tr-minimize",
                                                                    cx,
                                                                );
                                                                r.toggle_transcript(cx);
                                                            });
                                                            cx.stop_propagation();
                                                        }
                                                    })
                                                    .child(
                                                        svg()
                                                            .data(ICON_MINIMIZE)
                                                            .w(rem(14.))
                                                            .h(rem(14.))
                                                            .text_color(rgba(t.text_muted)),
                                                    )
                                                    .when(show_tt("tr-minimize"), |tt_el| {
                                                        tt_el.child(render_anchored_tooltip(
                                                            "Minimize Transcript",
                                                            None,
                                                            tooltip_progress,
                                                            t,
                                                        ))
                                                    }),
                                            ),
                                    ),
                            )
                            // Scrollable chat bubbles with top gradient fade-out & draggable scrollbar
                            .child({
                                let scroll_y = (-scroll_handle.offset().y.as_f32()).max(0.0);
                                let max_y = scroll_handle.max_offset().y.as_f32().max(0.0);
                                let vp_h = scroll_handle.bounds().size.height.as_f32().max(1.0);
                                let top_fade_opacity = (scroll_y / 18.0).clamp(0.0, 1.0);
                                let bottom_fade_opacity =
                                    ((max_y - scroll_y) / 18.0).clamp(0.0, 1.0);
                                let show_scrollbar = max_y > 1.0 && vp_h > 24.0;
                                let track_h = (vp_h - 8.0).max(16.0);
                                let min_thumb = 22.0_f32.min(track_h);
                                let thumb_h =
                                    (track_h * (vp_h / (vp_h + max_y))).clamp(min_thumb, track_h);
                                let thumb_top = 4.0
                                    + (track_h - thumb_h)
                                        * if max_y > 0.0 {
                                            (scroll_y / max_y).clamp(0.0, 1.0)
                                        } else {
                                            0.0
                                        };

                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id("transcript-scroll")
                                            .track_scroll(scroll_handle)
                                            .on_mouse_down(MouseButton::Middle, {
                                                let root_as = root.clone();
                                                let scroll_as = scroll_handle.clone();
                                                move |ev, _, cx| {
                                                    let _ = root_as.update(cx, |r, cx| {
                                                        r.start_autoscroll(
                                                            scroll_as.clone(),
                                                            ev.position,
                                                            cx,
                                                        );
                                                    });
                                                    cx.stop_propagation();
                                                }
                                            })
                                            .flex_1()
                                            .min_h(px(0.))
                                            .overflow_y_scroll()
                                            .child(
                                                smooth_scroll_wrapper(
                                                    SmoothScrollId::Transcript,
                                                    scroll_handle.clone(),
                                                    root.clone(),
                                                )
                                                .pl(rem(14.))
                                                .pr(rem(14.))
                                                .py(rem(4.))
                                                .flex()
                                                .flex_col()
                                                .gap(rem(7.))
                                                .when(
                                                    filtered.is_empty()
                                                    && !(is_recording
                                                        && (active_channel.is_some()
                                                            || partial_live.is_some())),
                                                |el| {
                                                    el.child(
                                                        div()
                                                            .py(rem(40.))
                                                            .text_center()
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(12.5))
                                                            .text_color(rgba(t.text_muted))
                                                            .child(if let Some(st) = status_text {
                                                                st.to_string()
                                                            } else if segments.is_empty() {
                                                                "Press Play to start local Parakeet transcription.".to_string()
                                                            } else {
                                                                "No transcript lines match your search.".to_string()
                                                            }),
                                                    )
                                                },
                                            )
                                            .children(filtered.into_iter().map(|seg| {
                                                let is_mic = seg.channel == SpeakerChannel::Mic;
                                                let sp_acc = if !is_mic {
                                                    seg.speaker_color
                                                        .map(|c| t_copy.speaker_accent(c))
                                                } else {
                                                    None
                                                };
                                                let bubble_content: AnyElement =
                                                    if !search_query.is_empty() {
                                                        let ranges = find_case_insensitive_ranges(
                                                            &seg.text,
                                                            search_query,
                                                        );
                                                        if ranges.is_empty() {
                                                            div()
                                                                .child(seg.text.clone())
                                                                .into_any_element()
                                                        } else {
                                                            let style = HighlightStyle {
                                                                background_color: Some(
                                                                    rgba(t_copy.selection).into(),
                                                                ),
                                                                ..Default::default()
                                                            };
                                                            let hl: Vec<(
                                                                Range<usize>,
                                                                HighlightStyle,
                                                            )> = ranges
                                                                .into_iter()
                                                                .map(|r| (r, style))
                                                                .collect();
                                                            StyledText::new(seg.text.clone())
                                                                .with_highlights(hl)
                                                                .into_any_element()
                                                        }
                                                    } else {
                                                        div()
                                                            .child(seg.text.clone())
                                                            .into_any_element()
                                                    };

                                                let rail_bg = if is_mic {
                                                    mic_bubble_bg
                                                } else if let Some(acc) = sp_acc {
                                                    acc.bg
                                                } else {
                                                    t_copy.unknown_speaker.bg
                                                };
                                                let rail_fg = if is_mic {
                                                    t_copy.accent_text
                                                } else if let Some(acc) = sp_acc {
                                                    acc.text
                                                } else {
                                                    t_copy.unknown_speaker.text
                                                };

                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .flex_row()
                                                    .when(is_mic, |el| el.justify_end())
                                                    .when(!is_mic, |el| el.justify_start())
                                                    .child(
                                                        div()
                                                            .max_w(rem(bubble_max_w))
                                                            .px(rem(11.))
                                                            .py(rem(7.))
                                                            .rounded(rem(9.))
                                                            .bg(rgba(rail_bg))
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(12.5))
                                                            .line_height(rem(17.5))
                                                            .text_color(rgba(rail_fg))
                                                            .child(bubble_content),
                                                    )
                                            }))
                                            // Live in-progress speech bubble: muted streaming text + trailing blinking ellipsis
                                            // (or pure 3-dot loader before first words arrive)
                                            .when(is_recording && search_query.is_empty(), |el| {
                                                let live_state = partial_live
                                                    .map(|(ch, txt)| (ch, Some(txt)))
                                                    .or_else(|| active_channel.map(|ch| (ch, None)));
                                                el.when_some(live_state, |el, (ch, partial_opt)| {
                                                    let is_mic = ch == SpeakerChannel::Mic;
                                                    let dots = [0.0_f32, 0.33, 0.66];
                                                    let animated_dots = div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(rem(3.5))
                                                        .children(dots.into_iter().map(
                                                            |offset| {
                                                                let pulse = if reduced_motion {
                                                                    0.65
                                                                } else {
                                                                    let phase = (anim_secs * 1.25
                                                                        - offset)
                                                                        * std::f32::consts::TAU;
                                                                    let wave = (0.5
                                                                        + 0.5 * phase.sin())
                                                                    .powf(2.0);
                                                                    0.14 + 0.86 * wave
                                                                };
                                                                div()
                                                                    .w(rem(4.5))
                                                                    .h(rem(4.5))
                                                                    .rounded(rem(99.))
                                                                    .bg(rgba(with_alpha(
                                                                        t_copy.text_primary,
                                                                        pulse,
                                                                    )))
                                                            },
                                                        ));

                                                    let bubble_body: AnyElement =
                                                        if let Some(txt) = partial_opt
                                                            .filter(|s| !s.is_empty())
                                                        {
                                                            div()
                                                                .w_full()
                                                                .flex()
                                                                .flex_row()
                                                                .flex_wrap()
                                                                .items_center()
                                                                .gap_x(rem(3.5))
                                                                .children(
                                                                    txt.split_whitespace().map(
                                                                        |w| div().child(w.to_string()),
                                                                    ),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .pl(rem(2.))
                                                                        .h(rem(17.5))
                                                                        .flex()
                                                                        .items_center()
                                                                        .child(animated_dots),
                                                                )
                                                                .into_any_element()
                                                        } else {
                                                            div()
                                                                .py(rem(3.))
                                                                .flex()
                                                                .items_center()
                                                                .child(animated_dots)
                                                                .into_any_element()
                                                        };

                                                    el.child(
                                                        div()
                                                            .w_full()
                                                            .flex()
                                                            .flex_row()
                                                            .when(is_mic, |r| r.justify_end())
                                                            .when(!is_mic, |r| r.justify_start())
                                                            .child(
                                                                div()
                                                                    .max_w(rem(bubble_max_w))
                                                                    .px(rem(11.))
                                                                    .py(rem(7.))
                                                                    .rounded(rem(9.))
                                                                    .bg(rgba(if is_mic {
                                                                        mic_bubble_bg
                                                                    } else {
                                                                        t_copy.bg_sunken
                                                                    }))
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(12.5))
                                                                    .line_height(rem(17.5))
                                                                    .text_color(rgba(
                                                                        t_copy.text_muted,
                                                                    ))
                                                                    .child(bubble_body),
                                                            ),
                                                    )
                                                })
                                            }),
                                            ),
                                    )
                                    // Top horizontal gradient fade-out when scrolled down
                                    .when(top_fade_opacity > 0.01, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .left_0()
                                                .right_0()
                                                .h(rem(28.))
                                                .opacity(top_fade_opacity)
                                                .bg(gpui::linear_gradient(
                                                    180.0,
                                                    gpui::linear_color_stop(
                                                        rgba(t.bg_elevated),
                                                        0.0,
                                                    ),
                                                    gpui::linear_color_stop(
                                                        rgba(t.bg_elevated & 0xffffff00),
                                                        1.0,
                                                    ),
                                                )),
                                        )
                                    })
                                    // Bottom horizontal gradient fade-out above the select buttons
                                    .when(bottom_fade_opacity > 0.01, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .bottom_0()
                                                .left_0()
                                                .right_0()
                                                .h(rem(28.))
                                                .opacity(bottom_fade_opacity)
                                                .bg(gpui::linear_gradient(
                                                    0.0,
                                                    gpui::linear_color_stop(
                                                        rgba(t.bg_elevated),
                                                        0.0,
                                                    ),
                                                    gpui::linear_color_stop(
                                                        rgba(t.bg_elevated & 0xffffff00),
                                                        1.0,
                                                    ),
                                                )),
                                        )
                                    })
                                    // Subtle hoverable & draggable scrollbar on the right edge
                                    .when(show_scrollbar, |el| {
                                        let sb_fade = if scrollbar_dragging {
                                            1.0
                                        } else {
                                            fades.get("tr-scrollbar").copied().unwrap_or(0.0)
                                        };
                                        let thumb_w = 4.0 + 0.8 * sb_fade;
                                        let thumb_alpha = 0.34 + 0.28 * sb_fade;
                                        let track_top_screen =
                                            scroll_handle.bounds().origin.y.as_f32();
                                        let root_sb_h = root.clone();
                                        let root_sb_d = root.clone();
                                        el.child(
                                            div()
                                                .id("transcript-scrollbar-track")
                                                .absolute()
                                                .top_0()
                                                .bottom_0()
                                                .right(rem(1.))
                                                .w(rem(12.))
                                                .cursor_pointer()
                                                .on_hover(move |hovered, _, cx| {
                                                    let _ = root_sb_h.update(cx, |r, cx| {
                                                        r.animate_fade(
                                                            "tr-scrollbar",
                                                            if *hovered { 1.0 } else { 0.0 },
                                                            cx,
                                                        );
                                                    });
                                                })
                                                .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                                                    let click_y = ev.position.y.as_f32();
                                                    let local_y = click_y - track_top_screen;
                                                    let on_thumb = local_y >= thumb_top
                                                        && local_y <= thumb_top + thumb_h;
                                                    let _ = root_sb_d.update(cx, |r, cx| {
                                                        r.begin_transcript_scrollbar_drag(
                                                            click_y,
                                                            local_y,
                                                            on_thumb,
                                                            thumb_h,
                                                            track_h,
                                                            max_y,
                                                            cx,
                                                        );
                                                    });
                                                    cx.stop_propagation();
                                                })
                                                .child(
                                                    div()
                                                        .absolute()
                                                        .top(px(thumb_top))
                                                        .right(rem(2.))
                                                        .w(rem(thumb_w))
                                                        .h(px(thumb_h))
                                                        .rounded(rem(99.))
                                                        .bg(rgba(with_alpha(
                                                            t.text_muted,
                                                            thumb_alpha,
                                                        ))),
                                                ),
                                        )
                                    })
                            })
                            // Rail footer: audio device & model pickers only (no text, no top divider)
                            // Concentric rounded(10) buttons with equal 6px bottom & right spacing
                            .child(
                                div()
                                    .p(rem(6.))
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_end()
                                    .child({
                                        let sliders_fade = if audio_settings_open {
                                            1.0
                                        } else {
                                            fades.get("tr-audio-settings").copied().unwrap_or(0.0)
                                        };
                                        let model_fade = if model_picker_open {
                                            1.0
                                        } else {
                                            fades.get("tr-model-picker").copied().unwrap_or(0.0)
                                        };
                                        let model_short_label = asr_short_name(selected_asr);
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(4.))
                                            .child(
                                                div()
                                                    .relative()
                                                    .child(
                                                        div()
                                                            .id("transcript-audio-settings-btn")
                                                            .relative()
                                                            .w(rem(26.))
                                                            .h(rem(26.))
                                                            .rounded(rem(10.))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .cursor_pointer()
                                                            .bg(rgba(with_alpha(
                                                                t.bg_active,
                                                                sliders_fade,
                                                            )))
                                                            .on_hover({
                                                                let root = root.clone();
                                                                move |hovered, _, cx| {
                                                                    let _ = root.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.animate_fade(
                                                                                "tr-audio-settings",
                                                                                if *hovered {
                                                                                    1.0
                                                                                } else {
                                                                                    0.0
                                                                                },
                                                                                cx,
                                                                            );
                                                                            if *hovered {
                                                                                r.set_toolbar_tooltip_hover(
                                                                                    Some("tr-audio"),
                                                                                    cx,
                                                                                );
                                                                            } else {
                                                                                r.clear_toolbar_tooltip_hover(
                                                                                    "tr-audio",
                                                                                    cx,
                                                                                );
                                                                            }
                                                                        },
                                                                    );
                                                                }
                                                            })
                                                            .on_mouse_down(MouseButton::Left, {
                                                                let root = root.clone();
                                                                move |_, _, cx| {
                                                                    let _ = root.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.dismiss_toolbar_tooltip(
                                                                                "tr-audio",
                                                                                cx,
                                                                            );
                                                                            r.toggle_audio_settings(
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                }
                                                            })
                                                            .child(
                                                                svg()
                                                                    .data(ICON_SLIDERS)
                                                                    .w(rem(14.))
                                                                    .h(rem(14.))
                                                                    .text_color(rgba(lerp_rgb(
                                                                        t.text_muted,
                                                                        t.text_primary,
                                                                        sliders_fade,
                                                                    ))),
                                                            )
                                                            .when(
                                                                !audio_settings_open
                                                                    && show_tt("tr-audio"),
                                                                |tt_el| {
                                                                    tt_el.child(
                                                                        render_anchored_tooltip(
                                                                            "Audio Devices",
                                                                            None,
                                                                            tooltip_progress,
                                                                            t,
                                                                        ),
                                                                    )
                                                                },
                                                            ),
                                                    )
                                                    .when(audio_settings_open, |el| {
                                                        el.child(render_audio_settings_popover(
                                                            &t_copy,
                                                            root.clone(),
                                                            audio_settings_scroll,
                                                            popover_progress,
                                                            audio_inputs,
                                                            audio_outputs,
                                                            selected_input,
                                                            selected_output,
                                                            audio_focused_idx,
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .child(
                                                        div()
                                                            .id("transcript-model-picker-btn")
                                                            .relative()
                                                            .h(rem(26.))
                                                            .px(rem(8.))
                                                            .rounded(rem(10.))
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(rem(4.))
                                                            .cursor_pointer()
                                                            .bg(rgba(with_alpha(
                                                                t.bg_active,
                                                                model_fade,
                                                            )))
                                                            .on_hover({
                                                                let root = root.clone();
                                                                move |hovered, _, cx| {
                                                                    let _ = root.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.animate_fade(
                                                                                "tr-model-picker",
                                                                                if *hovered {
                                                                                    1.0
                                                                                } else {
                                                                                    0.0
                                                                                },
                                                                                cx,
                                                                            );
                                                                            if *hovered {
                                                                                r.set_toolbar_tooltip_hover(
                                                                                    Some("tr-model"),
                                                                                    cx,
                                                                                );
                                                                            } else {
                                                                                r.clear_toolbar_tooltip_hover(
                                                                                    "tr-model",
                                                                                    cx,
                                                                                );
                                                                            }
                                                                        },
                                                                    );
                                                                }
                                                            })
                                                            .on_mouse_down(MouseButton::Left, {
                                                                let root = root.clone();
                                                                move |_, _, cx| {
                                                                    let _ = root.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.dismiss_toolbar_tooltip(
                                                                                "tr-model",
                                                                                cx,
                                                                            );
                                                                            r.toggle_model_picker(
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                }
                                                            })
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(12.))
                                                                    .text_color(rgba(lerp_rgb(
                                                                        t.text_secondary,
                                                                        t.text_primary,
                                                                        model_fade,
                                                                    )))
                                                                    .child(model_short_label),
                                                            )
                                                            .child(
                                                                svg()
                                                                    .data(CHEVRON_UP_DOWN_ICON)
                                                                    .w(rem(12.))
                                                                    .h(rem(12.))
                                                                    .text_color(rgba(lerp_rgb(
                                                                        t.text_muted,
                                                                        t.text_primary,
                                                                        model_fade,
                                                                    ))),
                                                            )
                                                            .when(
                                                                !model_picker_open
                                                                    && show_tt("tr-model"),
                                                                |tt_el| {
                                                                    tt_el.child(
                                                                        render_anchored_tooltip(
                                                                            "Transcription Model",
                                                                            None,
                                                                            tooltip_progress,
                                                                            t,
                                                                        ),
                                                                    )
                                                                },
                                                            ),
                                                    )
                                                    .when(model_picker_open, |el| {
                                                        el.child(render_model_picker_popover(
                                                            &t_copy,
                                                            root.clone(),
                                                            popover_progress,
                                                            selected_asr,
                                                            model_readiness,
                                                            model_focused_idx,
                                                        ))
                                                    }),
                                            )
                                    }),
                            )
        // Invisible left-edge resize handle (hover left edge of card to drag width)
        .child({
            let root_rs = root.clone();
            div()
                .id("transcript-left-resize-handle")
                .absolute()
                .top(rem(12.))
                .bottom(rem(12.))
                .left_0()
                .w(px(7.))
                .cursor_ew_resize()
                .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                    let _ = root_rs.update(cx, |r, cx| {
                        r.begin_transcript_resize_drag(ev.position.x.as_f32(), cx);
                    });
                    cx.stop_propagation();
                })
        })
        .into_any_element()
}

/// Case-insensitive UTF-8 safe byte-range finder for highlighting search matches in bubbles.
fn find_case_insensitive_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let q_chars: Vec<char> = query.chars().flat_map(|c| c.to_lowercase()).collect();
    if q_chars.is_empty() {
        return Vec::new();
    }
    let t_indexed: Vec<(usize, usize, char)> = text
        .char_indices()
        .flat_map(|(bi, c)| {
            let end = bi + c.len_utf8();
            c.to_lowercase().map(move |lc| (bi, end, lc))
        })
        .collect();
    let q_len = q_chars.len();
    if t_indexed.len() < q_len {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut i = 0;
    while i + q_len <= t_indexed.len() {
        let mut matched = true;
        for j in 0..q_len {
            if t_indexed[i + j].2 != q_chars[j] {
                matched = false;
                break;
            }
        }
        if matched {
            let start_b = t_indexed[i].0;
            let end_b = t_indexed[i + q_len - 1].1;
            ranges.push(start_b..end_b);
            i += q_len;
        } else {
            i += 1;
        }
    }
    ranges
}

/// 3-bar thick high-amplitude live audio level indicator used while recording is active.
/// When audio is minimal/flat, smoothly shifts to `flat_color` (pastel red `t.error`).
pub fn render_live_waveform(
    level: f32,
    active_color: u32,
    flat_color: u32,
    anim_secs: f32,
    reduced_motion: bool,
) -> AnyElement {
    if reduced_motion {
        // Static 3-bar recording indicator without sine-wave or amplitude motion.
        let static_heights: [f32; 3] = [7.0, 12.5, 8.5];
        return div()
            .w(rem(18.))
            .h(rem(19.))
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(rem(2.5))
            .children(static_heights.into_iter().map(|h| {
                div()
                    .w(rem(3.2))
                    .h(rem(h))
                    .rounded(rem(99.))
                    .bg(rgba(active_color))
            }))
            .into_any_element();
    }
    let lvl = level.clamp(0.0, 1.0);
    let voice_t = ((lvl - 0.03) / 0.09).clamp(0.0, 1.0);
    let color = lerp_rgb(flat_color, active_color, voice_t);
    // 3 thick bars with distinct per-bar modulation so voice amplitude is unmistakably visible
    let bars: [(f32, f32); 3] = [(0.74, 0.0), (1.0, 1.9), (0.80, 3.7)];
    div()
        .w(rem(18.))
        .h(rem(19.))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(rem(2.5))
        .children(bars.into_iter().map(|(weight, phase_off)| {
            let h = if lvl < 0.03 {
                3.5
            } else {
                let wave = 0.78 + 0.22 * (anim_secs * 14.0 + phase_off).sin();
                let amp = (lvl * weight * wave).clamp(0.0, 1.0);
                3.5 + 15.0 * amp
            };
            div()
                .w(rem(3.2))
                .h(rem(h))
                .rounded(rem(99.))
                .bg(rgba(color))
        }))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_audio_settings_popover(
    t: &Theme,
    root: WeakEntity<RootView>,
    scroll_handle: &ScrollHandle,
    progress: f32,
    inputs: &[String],
    outputs: &[String],
    selected_input: Option<&str>,
    selected_output: Option<&str>,
    focused_index: Option<usize>,
) -> AnyElement {
    let t_copy = *t;
    let opacity = progress.clamp(0.0, 1.0);
    let out_base = 1 + inputs.len();

    let mut content = smooth_scroll_wrapper(
        SmoothScrollId::AudioSettingsPopover,
        scroll_handle.clone(),
        root.clone(),
    )
    .px(rem(PANEL_PADDING_X))
    .py(rem(PANEL_PADDING_Y))
    .flex()
    .flex_col()
    .gap(rem(2.))
    .child(
            div()
                .px(rem(6.))
                .pt(rem(4.))
                .pb(rem(2.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_size(rem(11.))
                .text_color(rgba(t.text_muted))
                .child("Input (Microphone)"),
        )
        .child(render_device_row(
            "audio-in-default",
            "System Default",
            selected_input.is_none(),
            focused_index == Some(0),
            &t_copy,
            {
                let root = root.clone();
                move |cx| {
                    let _ = root.update(cx, |r, cx| r.set_input_device(None, cx));
                }
            },
        ))
        .children(inputs.iter().enumerate().map(|(i, name)| {
            let is_sel = selected_input == Some(name.as_str());
            let name_owned = name.clone();
            let root = root.clone();
            render_device_row(
                &format!("audio-in-{i}"),
                name,
                is_sel,
                focused_index == Some(1 + i),
                &t_copy,
                move |cx| {
                    let _ = root.update(cx, |r, cx| {
                        r.set_input_device(Some(name_owned.clone()), cx)
                    });
                },
            )
        }))
        .child(super::render_dashed_divider(t.border_color, 4.0, 4.0))
        .child(
            div()
                .px(rem(6.))
                .pt(rem(2.))
                .pb(rem(2.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_size(rem(11.))
                .text_color(rgba(t.text_muted))
                .child("Output (Desktop Audio)"),
        )
        .child(render_device_row(
            "audio-out-default",
            "System Default",
            selected_output.is_none(),
            focused_index == Some(out_base),
            &t_copy,
            {
                let root = root.clone();
                move |cx| {
                    let _ = root.update(cx, |r, cx| r.set_output_device(None, cx));
                }
            },
        ))
        .children(outputs.iter().enumerate().map(|(i, name)| {
            let is_sel = selected_output == Some(name.as_str());
            let name_owned = name.clone();
            let root = root.clone();
            render_device_row(
                &format!("audio-out-{i}"),
                name,
                is_sel,
                focused_index == Some(out_base + 1 + i),
                &t_copy,
                move |cx| {
                    let _ = root.update(cx, |r, cx| {
                        r.set_output_device(Some(name_owned.clone()), cx)
                    });
                },
            )
        }));

    if inputs.is_empty() && outputs.is_empty() {
        content = content.child(
            div()
                .px(rem(6.))
                .py(rem(4.))
                .font_family(FONT_UI)
                .text_size(rem(12.))
                .text_color(rgba(t.text_muted))
                .child("No audio devices detected"),
        );
    }

    let panel = div()
        .id("audio-settings-popover")
        .track_scroll(scroll_handle)
        .occlude()
        .absolute()
        .bottom(rem(32.))
        .right_0()
        .w(rem(248.))
        .max_h(rem(280.))
        .overflow_y_scroll()
        .rounded(rem(10.))
        .bg(rgba(t.bg_canvas))
        .border_1()
        .border_color(rgba(t.border_color))
        .shadow(vec![t.shadow_lg()])
        .opacity(opacity)
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(content);

    deferred(panel).with_priority(1070).into_any_element()
}

fn render_model_picker_popover(
    t: &Theme,
    root: WeakEntity<RootView>,
    progress: f32,
    selected_asr: &str,
    model_readiness: &HashMap<String, bool>,
    focused_index: Option<usize>,
) -> AnyElement {
    let t_copy = *t;
    let opacity = progress.clamp(0.0, 1.0);
    let parakeet_ready = model_readiness.get(PARAKEET_V3_ID).copied().unwrap_or(false);
    let cohere_q8_ready = model_readiness
        .get(COHERE_NANO_Q8_ID)
        .copied()
        .unwrap_or(false);
    let cohere_q4_ready = model_readiness
        .get(COHERE_NANO_Q4_ID)
        .copied()
        .unwrap_or(false);
    let options: &[(&str, &str, Option<&str>)] = &[
        (
            PARAKEET_V3_ID,
            "Parakeet TDT 0.6B v3",
            if parakeet_ready {
                Some("Ready")
            } else {
                Some("Download")
            },
        ),
        (
            COHERE_NANO_Q8_ID,
            "Cohere 2.0 Nano (Q8_0)",
            if cohere_q8_ready {
                Some("Ready")
            } else {
                Some("Download")
            },
        ),
        (
            COHERE_NANO_Q4_ID,
            "Cohere 2.0 Nano (Q4)",
            if cohere_q4_ready {
                Some("Ready")
            } else {
                Some("Download")
            },
        ),
        ("moonshine-base", "Moonshine Base", Some("Soon")),
        ("whisper-base-en", "Whisper base.en", Some("Soon")),
    ];

    let panel = div()
        .id("transcript-model-popover")
        .occlude()
        .absolute()
        .bottom(rem(32.))
        .right_0()
        .w(rem(232.))
        .px(rem(PANEL_PADDING_X))
        .py(rem(PANEL_PADDING_Y))
        .gap(rem(2.))
        .rounded(rem(10.))
        .bg(rgba(t.bg_canvas))
        .border_1()
        .border_color(rgba(t.border_color))
        .shadow(vec![t.shadow_lg()])
        .opacity(opacity)
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .px(rem(6.))
                .pt(rem(4.))
                .pb(rem(2.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_size(rem(11.))
                .text_color(rgba(t.text_muted))
                .child("Transcription Model"),
        )
        .children(options.iter().enumerate().map(|(idx, (id, label, badge))| {
            let id_str = *id;
            let is_sel = selected_asr == id_str;
            let is_focused = focused_index == Some(idx);
            let root = root.clone();
            div()
                .id(format!("tr-model-opt-{id_str}"))
                .h(rem(ENTRY_HEIGHT))
                .px(rem(6.))
                .rounded(rem(8.))
                .cursor_pointer()
                .when(is_sel, |el| el.bg(rgba(t_copy.popup_item_active())))
                .when(!is_sel && is_focused, |el| {
                    el.bg(rgba(t_copy.popup_item_hover()))
                })
                .when(is_focused, |el| {
                    el.border_1().border_color(rgba(t_copy.accent))
                })
                .when(!is_sel && !is_focused, |el| {
                    el.hover(|s| s.bg(rgba(t_copy.popup_item_hover())))
                })
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rem(6.))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| {
                        r.set_selected_asr(id_str, cx);
                        r.close_transcript_popovers(cx);
                    });
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_sm()
                        .font_family(FONT_UI)
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(rgba(t_copy.text_primary))
                        .child(*label),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(5.))
                        .flex_shrink_0()
                        .when_some(*badge, |el, b| {
                            el.child(
                                div()
                                    .font_family(FONT_UI)
                                    .text_size(rem(11.))
                                    .text_color(rgba(t_copy.text_muted))
                                    .child(b),
                            )
                        })
                        .when(is_sel, |el| {
                            el.child(
                                svg()
                                    .data(ICON_CHECK)
                                    .w(rem(13.))
                                    .h(rem(13.))
                                    .text_color(rgba(t_copy.text_primary)),
                            )
                        }),
                )
        }))
        .child(super::render_dashed_divider(t.border_color, 4.0, 4.0))
        .child(
            div()
                .id("tr-manage-models")
                .h(rem(ENTRY_HEIGHT))
                .px(rem(6.))
                .rounded(rem(8.))
                .cursor_pointer()
                .when(focused_index == Some(options.len()), |el| {
                    el.bg(rgba(t.bg_hover))
                        .border_1()
                        .border_color(rgba(t.accent))
                })
                .hover(|s| s.bg(rgba(t.bg_hover)))
                .flex()
                .items_center()
                .text_sm()
                .font_family(FONT_UI)
                .font_weight(WEIGHT_MEDIUM)
                .text_color(rgba(t.text_secondary))
                .on_mouse_down(MouseButton::Left, {
                    let root = root.clone();
                    move |_, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.close_transcript_popovers(cx);
                            r.open_or_focus(crate::persist::TabTarget::Models, cx);
                        });
                        cx.stop_propagation();
                    }
                })
                .child("Manage models…"),
        );

    deferred(panel).with_priority(1070).into_any_element()
}

fn render_device_row(
    id: &str,
    label: &str,
    selected: bool,
    focused: bool,
    t: &Theme,
    on_click: impl Fn(&mut gpui::App) + 'static,
) -> AnyElement {
    let t_copy = *t;
    div()
        .id(id.to_string())
        .h(rem(ENTRY_HEIGHT))
        .px(rem(6.))
        .rounded(rem(8.))
        .cursor_pointer()
        .when(selected, |el| el.bg(rgba(t_copy.popup_item_active())))
        .when(!selected && focused, |el| {
            el.bg(rgba(t_copy.popup_item_hover()))
        })
        .when(focused, |el| {
            el.border_1().border_color(rgba(t_copy.accent))
        })
        .when(!selected && !focused, |el| {
            el.hover(|s| s.bg(rgba(t_copy.popup_item_hover())))
        })
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(rem(6.))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            on_click(cx);
            cx.stop_propagation();
        })
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_sm()
                .font_family(FONT_UI)
                .font_weight(WEIGHT_MEDIUM)
                .text_color(rgba(t.text_primary))
                .child(label.to_string()),
        )
        .when(selected, |el| {
            el.child(
                svg()
                    .data(ICON_CHECK)
                    .w(rem(13.))
                    .h(rem(13.))
                    .flex_shrink_0()
                    .text_color(rgba(t.text_primary)),
            )
        })
        .into_any_element()
}

/// Unified recording settings dropdown modal with 3 sections:
/// Microphone, Desktop Audio, and Models — anchored below the expanded recording pill.
#[allow(clippy::too_many_arguments)]
pub fn render_recording_settings_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    scroll_handle: &ScrollHandle,
    inputs: &[String],
    outputs: &[String],
    selected_input: Option<&str>,
    selected_output: Option<&str>,
    selected_asr: &str,
    model_readiness: &HashMap<String, bool>,
    focused_index: Option<usize>,
    progress: f32,
) -> AnyElement {
    let t_copy = *t;
    let p = progress.clamp(0.0, 1.0);
    let out_base = 1 + inputs.len();
    let model_base = out_base + 1 + outputs.len();
    let parakeet_ready = model_readiness.get(PARAKEET_V3_ID).copied().unwrap_or(false);
    let cohere_q8_ready = model_readiness
        .get(COHERE_NANO_Q8_ID)
        .copied()
        .unwrap_or(false);
    let cohere_q4_ready = model_readiness
        .get(COHERE_NANO_Q4_ID)
        .copied()
        .unwrap_or(false);
    let models = [
        (
            PARAKEET_V3_ID,
            "Parakeet TDT 0.6B v3",
            if parakeet_ready { None } else { Some("Not downloaded") },
        ),
        (
            COHERE_NANO_Q8_ID,
            "Cohere 2.0 Nano (Q8_0)",
            if cohere_q8_ready { None } else { Some("Not downloaded") },
        ),
        (
            COHERE_NANO_Q4_ID,
            "Cohere 2.0 Nano (Q4)",
            if cohere_q4_ready { None } else { Some("Not downloaded") },
        ),
        ("moonshine-base", "Moonshine Base", Some("Soon")),
        ("whisper-base-en", "Whisper base.en", Some("Soon")),
    ];

    let panel = div()
        .id("recording-settings-modal")
        .track_scroll(scroll_handle)
        .occlude()
        .absolute()
        .top(rem(34.))
        .right_0()
        .w(rem(252.))
        .max_h(rem(380.))
        .overflow_y_scroll()
        .rounded(rem(12.))
        .bg(rgba(t.bg_canvas))
        .border_1()
        .border_color(rgba(t.border_color))
        .shadow(vec![t.shadow_lg()])
        .opacity(p)
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            smooth_scroll_wrapper(
                SmoothScrollId::RecordingSettingsModal,
                scroll_handle.clone(),
                root.clone(),
            )
            .px(rem(PANEL_PADDING_X))
            .py(rem(PANEL_PADDING_Y))
            .flex()
            .flex_col()
            .gap(rem(2.))
            // Section 1: Microphone
            .child(
            div()
                .px(rem(6.))
                .pt(rem(4.))
                .pb(rem(3.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(rem(11.))
                .text_color(rgba(t.text_muted))
                .child("Microphone"),
        )
        .child(render_device_row(
            "rec-in-default",
            "System Default",
            selected_input.is_none(),
            focused_index == Some(0),
            t,
            {
                let root = root.clone();
                move |cx| {
                    let _ = root.update(cx, |r, cx| r.set_input_device(None, cx));
                }
            },
        ))
        .children(inputs.iter().enumerate().map(|(i, name)| {
            let name_owned = name.clone();
            let sel = selected_input == Some(name.as_str());
            let root = root.clone();
            render_device_row(
                &format!("rec-in-{i}"),
                name,
                sel,
                focused_index == Some(1 + i),
                &t_copy,
                move |cx| {
                    let _ = root.update(cx, |r, cx| {
                        r.set_input_device(Some(name_owned.clone()), cx);
                    });
                },
            )
        }))
        .child(super::render_dashed_divider(t.border_color, 4.0, 4.0))
        // Section 2: Desktop Audio
        .child(
            div()
                .px(rem(6.))
                .pt(rem(2.))
                .pb(rem(3.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(rem(11.))
                .text_color(rgba(t.text_muted))
                .child("Desktop Audio"),
        )
        .child(render_device_row(
            "rec-out-default",
            "System Default",
            selected_output.is_none(),
            focused_index == Some(out_base),
            t,
            {
                let root = root.clone();
                move |cx| {
                    let _ = root.update(cx, |r, cx| r.set_output_device(None, cx));
                }
            },
        ))
        .children(outputs.iter().enumerate().map(|(i, name)| {
            let name_owned = name.clone();
            let sel = selected_output == Some(name.as_str());
            let root = root.clone();
            render_device_row(
                &format!("rec-out-{i}"),
                name,
                sel,
                focused_index == Some(out_base + 1 + i),
                &t_copy,
                move |cx| {
                    let _ = root.update(cx, |r, cx| {
                        r.set_output_device(Some(name_owned.clone()), cx);
                    });
                },
            )
        }))
        .child(super::render_dashed_divider(t.border_color, 4.0, 4.0))
        // Section 3: Models
        .child(
            div()
                .px(rem(6.))
                .pt(rem(2.))
                .pb(rem(3.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(rem(11.))
                .text_color(rgba(t.text_muted))
                .child("Models"),
        )
        .children(models.iter().enumerate().map(|(mi, (id, label, badge))| {
            let id_str = *id;
            let is_sel = selected_asr == id_str;
            let is_focused = focused_index == Some(model_base + mi);
            let root = root.clone();
            div()
                .id(format!("rec-model-opt-{id_str}"))
                .h(rem(ENTRY_HEIGHT))
                .px(rem(6.))
                .rounded(rem(8.))
                .cursor_pointer()
                .when(is_sel, |el| el.bg(rgba(t_copy.popup_item_active())))
                .when(!is_sel && is_focused, |el| {
                    el.bg(rgba(t_copy.popup_item_hover()))
                })
                .when(is_focused, |el| {
                    el.border_1().border_color(rgba(t_copy.accent))
                })
                .when(!is_sel && !is_focused, |el| {
                    el.hover(|s| s.bg(rgba(t_copy.popup_item_hover())))
                })
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rem(6.))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| {
                        r.set_selected_asr(id_str, cx);
                        r.close_transcript_popovers(cx);
                    });
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_sm()
                        .font_family(FONT_UI)
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(rgba(t_copy.text_primary))
                        .child(*label),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(5.))
                        .flex_shrink_0()
                        .when_some(*badge, |el, b| {
                            el.child(
                                div()
                                    .font_family(FONT_UI)
                                    .text_size(rem(11.))
                                    .text_color(rgba(t_copy.text_muted))
                                    .child(b),
                            )
                        })
                        .when(is_sel, |el| {
                            el.child(
                                svg()
                                    .data(ICON_CHECK)
                                    .w(rem(13.))
                                    .h(rem(13.))
                                    .text_color(rgba(t_copy.text_primary)),
                            )
                        }),
                )
        })),
        );

    deferred(panel).with_priority(1070).into_any_element()
}

/// Inline actions rendered on the far right of the note's 3-tab row across Notes, Enhanced & Transcript:
/// animated expanding Find box + Copy button (copies Markdown for Notes/Enhanced, formatted lines for Transcript).
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
pub fn render_transcript_header_actions(
    t: &Theme,
    root: WeakEntity<RootView>,
    search_query: &str,
    search_open: bool,
    search_progress: f32,
    search_caret_visible: bool,
    copy_done_fade: f32,
    is_transcript_view: bool,
    copy_raw_is_default: bool,
    copy_menu_open: bool,
    fades: &HashMap<String, f32>,
    find_tooltip: &'static str,
    copy_tooltip: &'static str,
    diarize_vis_fade: f32,
    diarize_enabled: bool,
    diarize_active_fade: f32,
    diarize_model_ready: bool,
    diarize_hover_fade: f32,
    diarize_menu_open: bool,
    restricted_speaker_ids: &[i64],
    expected_speakers: Option<u8>,
    diarize_count_editor_open: bool,
    diarize_count_draft: &str,
    diarize_count_caret_visible: bool,
    speakers: &[SpeakerProfileRecord],
    diarize_speakers_scroll: &ScrollHandle,
    tooltip_display: Option<&str>,
    tooltip_progress: f32,
) -> AnyElement {
    let show_tt = |id: &str| tooltip_display == Some(id) && tooltip_progress > 0.005;

    let sp = search_progress.clamp(0.0, 1.0);
    let border_alpha = (sp / 0.25).clamp(0.0, 1.0);
    let slide_raw = ((sp - 0.18) / 0.82).clamp(0.0, 1.0);
    let slide = slide_raw * slide_raw * (3.0 - 2.0 * slide_raw);
    let search_box_w = 28.0 + 160.0 * slide;
    let show_close_icon = search_open || sp > 0.18;

    let dv = diarize_vis_fade.clamp(0.0, 1.0);
    let dv_eased = dv * dv * (3.0 - 2.0 * dv);
    let da = diarize_active_fade.clamp(0.0, 1.0);
    let dh = diarize_hover_fade.clamp(0.0, 1.0);

    div()
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        // Speaker Diarization toggle capsule (smoothly slides & fades in/out on Transcript tab;
        // hovering slides a compact chevron-down sub-button out to the left to restrict speakers).
        .when(dv_eased > 0.005, |el| {
            let t_copy = *t;
            let root_h = root.clone();
            let root_c = root.clone();
            let active = diarize_enabled;
            let inactive_bg = lerp_rgb(t.bg_canvas, t.bg_hover, dh);
            let inner_bg = lerp_rgb(inactive_bg, t.bg_elevated, da);
            let outer_bg = lerp_rgb(t.bg_canvas, t.bg_elevated, da);
            let border_c = lerp_rgb(t.border_subtle, t.border_color, dh * da);
            let icon_c = lerp_rgb(t.text_muted, t.accent, da);

            let smooth = |v: f32| {
                let c = v.clamp(0.0, 1.0);
                c * c * (3.0 - 2.0 * c)
            };
            let dz_exp_raw = if diarize_menu_open {
                1.0
            } else {
                fades.get("tr-diarize-exp").copied().unwrap_or(0.0)
            };
            let dz_exp = smooth(dz_exp_raw);
            let op_dz_chev = ((dz_exp - 0.15) / 0.85).clamp(0.0, 1.0);
            let dz_chev_hov = fades.get("tr-diarize-chev-hov").copied().unwrap_or(0.0);
            let dz_menu_fade = fades.get("tr-diarize-menu-fade").copied().unwrap_or(0.0);
            let dz_menu_eased = smooth(dz_menu_fade);
            let dz_chev_slot_w = 15.0_f32;
            let locked_count = restricted_speaker_ids
                .iter()
                .filter(|id| speakers.iter().any(|s| s.id == **id))
                .count();
            let tt_label = if active {
                if !diarize_model_ready {
                    "Speaker Diarization: On (Model Missing)".to_string()
                } else if locked_count > 0 {
                    format!(
                        "Speaker Diarization: On ({} locked)",
                        locked_count
                    )
                } else if let Some(k) = expected_speakers {
                    format!(
                        "Speaker Diarization: On ({} {})",
                        k,
                        if k == 1 { "speaker" } else { "speakers" }
                    )
                } else {
                    "Speaker Diarization: On".to_string()
                }
            } else if locked_count > 0 {
                format!("Enable Speaker Diarization ({} locked)", locked_count)
            } else if let Some(k) = expected_speakers {
                format!(
                    "Enable Speaker Diarization ({} {})",
                    k,
                    if k == 1 { "speaker" } else { "speakers" }
                )
            } else {
                "Enable Speaker Diarization".to_string()
            };
            let any_active = locked_count == 0;
            let any_hov = fades.get("tr-dz-any-hov").copied().unwrap_or(0.0);
            let count_btn_hov = fades.get("tr-dz-cnt-hov").copied().unwrap_or(0.0);
            let count_dec_hov = fades.get("tr-dz-dec-hov").copied().unwrap_or(0.0);
            let count_inc_hov = fades.get("tr-dz-inc-hov").copied().unwrap_or(0.0);
            let count_draft_owned = diarize_count_draft.to_string();

            el.child(
                div()
                    .relative()
                    .when(dv_eased < 0.995, |w| {
                        w.w(rem(28.0 * dv_eased))
                            .overflow_hidden()
                            .opacity(dv_eased)
                    })
                    .h(rem(28.))
                    .mr(rem(4.0 * dv_eased))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(
                        div()
                            .id("transcript-page-diarize-wrap")
                            .relative()
                            .h(rem(28.))
                            .flex_shrink_0()
                            .rounded(rem(9.))
                            .bg(rgba(outer_bg))
                            .border_1()
                            .border_color(rgba(border_c))
                            .flex()
                            .flex_row()
                            .items_center()
                            .on_hover({
                                let root = root.clone();
                                move |hovered, _, cx| {
                                    let _ = root.update(cx, |r, cx| {
                                        r.set_diarize_wrap_hovered(*hovered, cx);
                                    });
                                }
                            })
                            // Left sub-button: compact chevron-down that slides in flush on the left
                            .when(dz_exp > 0.01 && dv_eased > 0.9, |wrap| {
                                let chev_bg_k = if diarize_menu_open { 1.0 } else { dz_chev_hov };
                                wrap.child(
                                    div()
                                        .id("tr-diarize-chevron-btn")
                                        .w(rem(dz_chev_slot_w * dz_exp))
                                        .h_full()
                                        .rounded(rem(7.))
                                        .overflow_hidden()
                                        .opacity(op_dz_chev)
                                        .bg(rgba(with_alpha(t_copy.bg_hover, chev_bg_k)))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_hover({
                                            let root = root.clone();
                                            move |hovered, _, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.animate_fade(
                                                        "tr-diarize-chev-hov",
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
                                                    r.dismiss_toolbar_tooltip("tr-diarize", cx);
                                                    r.toggle_diarize_menu(cx);
                                                });
                                                cx.stop_propagation();
                                            }
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_COPY_CHEVRON)
                                                .w(rem(11.))
                                                .h(rem(11.))
                                                .flex_shrink_0()
                                                .text_color(rgba(lerp_rgb(
                                                    t_copy.text_muted,
                                                    t_copy.text_primary,
                                                    chev_bg_k,
                                                ))),
                                        ),
                                )
                            })
                            // Right sub-button: fixed 26px diarize toggle (never shifts as chevron expands left)
                            .child(
                                div()
                                    .id("transcript-page-diarize-btn")
                                    .relative()
                                    .w(rem(26.))
                                    .h_full()
                                    .flex_shrink_0()
                                    .rounded(rem(8.))
                                    .bg(rgba(inner_bg))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_hover(move |hovered, _, cx| {
                                        let _ = root_h.update(cx, |r, cx| {
                                            r.animate_fade(
                                                "tr-diarize-hov",
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                            if *hovered {
                                                r.set_toolbar_tooltip_hover(Some("tr-diarize"), cx);
                                            } else {
                                                r.clear_toolbar_tooltip_hover("tr-diarize", cx);
                                            }
                                        });
                                    })
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = root_c.update(cx, |r, cx| {
                                            r.dismiss_toolbar_tooltip("tr-diarize", cx);
                                            r.close_diarize_menu(cx);
                                            r.toggle_diarization_enabled(cx);
                                        });
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        svg()
                                            .data(ICON_DIARIZE)
                                            .w(rem(18.))
                                            .h(rem(18.))
                                            .text_color(rgba(icon_c)),
                                    )
                                    .when(
                                        show_tt("tr-diarize")
                                            && dv_eased > 0.9
                                            && !diarize_menu_open,
                                        |tt_el| {
                                            tt_el.child(render_anchored_tooltip_with_badge(
                                                &tt_label,
                                                EXPERIMENTAL_FLASK_SVG,
                                                "Experimental",
                                                t.accent,
                                                tooltip_progress,
                                                t,
                                            ))
                                        },
                                    ),
                            ),
                    )
                    // Speaker restriction checklist dropdown (mounted as sibling of the stateful wrap
                    // inside a plain `div().relative()`, matching `render_recording_settings_modal`)
                    .when(dz_menu_fade > 0.005, |wrap| {
                        wrap.child(
                            deferred(super::paint_in_layer(
                                div()
                                    .id("tr-diarize-speakers-menu")
                                    .occlude()
                                    .absolute()
                                    .top(rem(32.0 - 4.0 * (1.0 - dz_menu_eased)))
                                    .right_0()
                                            .w(rem(208.))
                                            .px(rem(PANEL_PADDING_X))
                                            .py(rem(PANEL_PADDING_Y))
                                            .gap(rem(2.))
                                            .rounded(rem(10.))
                                            .overflow_hidden()
                                            .bg(rgba(t_copy.bg_canvas))
                                            .border_1()
                                            .border_color(rgba(t_copy.border_color))
                                            .shadow(vec![t_copy.shadow_lg()])
                                            .opacity(dz_menu_eased)
                                            .flex()
                                            .flex_col()
                                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            // Top option: Any speaker (unrestricted / open-set)
                                            .child(
                                                div()
                                                    .id("tr-dz-opt-any")
                                                    .h(rem(ENTRY_HEIGHT))
                                                    .pl(rem(7.))
                                                    .pr(rem(6.))
                                                    .rounded(rem(8.))
                                                    .bg(rgba(if any_active {
                                                        t_copy.popup_item_active()
                                                    } else {
                                                        with_alpha(
                                                            t_copy.popup_item_hover(),
                                                            any_hov,
                                                        )
                                                    }))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(rem(6.))
                                                    .on_hover({
                                                        let root = root.clone();
                                                        move |hovered, _, cx| {
                                                            let _ = root.update(cx, |r, cx| {
                                                                r.animate_fade(
                                                                    "tr-dz-any-hov",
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
                                                                r.clear_meeting_restricted_speakers(
                                                                    cx,
                                                                );
                                                            });
                                                            cx.stop_propagation();
                                                        }
                                                    })
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(rem(7.))
                                                            .child(
                                                                svg()
                                                                    .data(ICON_SPEAKERS)
                                                                    .w(rem(13.))
                                                                    .h(rem(13.))
                                                                    .flex_shrink_0()
                                                                    .text_color(rgba(
                                                                        if any_active {
                                                                            t_copy.text_primary
                                                                        } else {
                                                                            t_copy.text_muted
                                                                        },
                                                                    )),
                                                            )
                                                            .child(
                                                                div()
                                                                    .whitespace_nowrap()
                                                                    .text_sm()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(WEIGHT_MEDIUM)
                                                                    .text_color(rgba(
                                                                        t_copy.text_primary,
                                                                    ))
                                                                    .child("Any speaker"),
                                                            ),
                                                    )
                                                    .when(any_active, |row| {
                                                        let cnt_bg_k = if diarize_count_editor_open {
                                                            1.0
                                                        } else {
                                                            count_btn_hov
                                                        };
                                                        let cnt_label = expected_speakers
                                                            .map(|k| k.to_string())
                                                            .unwrap_or_else(|| "#".to_string());
                                                        row.child(
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(rem(4.))
                                                                .child(
                                                                    div()
                                                                        .id("tr-dz-count-btn")
                                                                        .h(rem(18.))
                                                                        .min_w(rem(20.))
                                                                        .px(rem(5.))
                                                                        .rounded(rem(5.))
                                                                        .bg(rgba(if expected_speakers.is_some()
                                                                            || diarize_count_editor_open
                                                                        {
                                                                            lerp_rgb(
                                                                                t_copy.popup_item_active_btn_hover(),
                                                                                t_copy.bg_hover,
                                                                                count_btn_hov * 0.4,
                                                                            )
                                                                        } else {
                                                                            with_alpha(
                                                                                t_copy.popup_item_active_btn_hover(),
                                                                                cnt_bg_k,
                                                                            )
                                                                        }))
                                                                        .cursor_pointer()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .font_family(FONT_UI)
                                                                        .text_size(rem(11.))
                                                                        .font_weight(WEIGHT_MEDIUM)
                                                                        .text_color(rgba(
                                                                            if expected_speakers.is_some()
                                                                                || diarize_count_editor_open
                                                                            {
                                                                                t_copy.text_primary
                                                                            } else {
                                                                                lerp_rgb(
                                                                                    t_copy.text_muted,
                                                                                    t_copy.text_primary,
                                                                                    cnt_bg_k,
                                                                                )
                                                                            },
                                                                        ))
                                                                        .on_hover({
                                                                            let root = root.clone();
                                                                            move |hovered, _, cx| {
                                                                                let _ = root.update(
                                                                                    cx,
                                                                                    |r, cx| {
                                                                                        r.animate_fade(
                                                                                            "tr-dz-cnt-hov",
                                                                                            if *hovered { 1.0 } else { 0.0 },
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                );
                                                                            }
                                                                        })
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            {
                                                                                let root = root.clone();
                                                                                move |_, _, cx| {
                                                                                    let _ = root.update(
                                                                                        cx,
                                                                                        |r, cx| {
                                                                                            r.toggle_diarize_count_editor(cx);
                                                                                        },
                                                                                    );
                                                                                    cx.stop_propagation();
                                                                                }
                                                                            },
                                                                        )
                                                                        .child(cnt_label),
                                                                )
                                                                .child(
                                                                    svg()
                                                                        .data(ICON_CHECK)
                                                                        .w(rem(12.))
                                                                        .h(rem(12.))
                                                                        .flex_shrink_0()
                                                                        .text_color(rgba(
                                                                            t_copy.text_secondary,
                                                                        )),
                                                                ),
                                                        )
                                                    }),
                                            )
                                            // Inline speaker count input & stepper (when opened from Any speaker)
                                            .when(any_active && diarize_count_editor_open, |menu| {
                                                let is_empty_draft = count_draft_owned.is_empty();
                                                menu.child(
                                                    div()
                                                        .id("tr-dz-count-row")
                                                        .h(rem(28.))
                                                        .pl(rem(7.))
                                                        .pr(rem(6.))
                                                        .rounded(rem(7.))
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(rem(6.))
                                                        .child(
                                                            div()
                                                                .font_family(FONT_UI)
                                                                .text_size(rem(12.))
                                                                .text_color(rgba(
                                                                    t_copy.text_secondary,
                                                                ))
                                                                .child("Speakers"),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(rem(3.))
                                                                // Decrement (-)
                                                                .child(
                                                                    div()
                                                                        .id("tr-dz-count-dec")
                                                                        .w(rem(20.))
                                                                        .h(rem(20.))
                                                                        .rounded(rem(5.))
                                                                        .bg(rgba(with_alpha(
                                                                            t_copy.popup_item_hover(),
                                                                            count_dec_hov,
                                                                        )))
                                                                        .cursor_pointer()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .font_family(FONT_UI)
                                                                        .text_size(rem(13.))
                                                                        .text_color(rgba(
                                                                            lerp_rgb(
                                                                                t_copy.text_muted,
                                                                                t_copy.text_primary,
                                                                                count_dec_hov,
                                                                            ),
                                                                        ))
                                                                        .on_hover({
                                                                            let root = root.clone();
                                                                            move |hovered, _, cx| {
                                                                                let _ = root.update(
                                                                                    cx,
                                                                                    |r, cx| {
                                                                                        r.animate_fade(
                                                                                            "tr-dz-dec-hov",
                                                                                            if *hovered { 1.0 } else { 0.0 },
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                );
                                                                            }
                                                                        })
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            {
                                                                                let root = root.clone();
                                                                                move |_, _, cx| {
                                                                                    let _ = root.update(
                                                                                        cx,
                                                                                        |r, cx| {
                                                                                            r.step_meeting_expected_speakers(
                                                                                                -1,
                                                                                                cx,
                                                                                            );
                                                                                        },
                                                                                    );
                                                                                    cx.stop_propagation();
                                                                                }
                                                                            },
                                                                        )
                                                                        .child("−"),
                                                                )
                                                                // Editable number box
                                                                .child(
                                                                    div()
                                                                        .id("tr-dz-count-input")
                                                                        .w(rem(42.))
                                                                        .h(rem(20.))
                                                                        .px(rem(4.))
                                                                        .rounded(rem(5.))
                                                                        .bg(rgba(t_copy.bg_elevated))
                                                                        .border_1()
                                                                        .border_color(rgba(
                                                                            t_copy.border_color,
                                                                        ))
                                                                        .cursor_text()
                                                                        .flex()
                                                                        .flex_row()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .font_family(FONT_UI)
                                                                        .text_size(rem(11.5))
                                                                        .font_weight(WEIGHT_MEDIUM)
                                                                        .text_color(rgba(
                                                                            if is_empty_draft {
                                                                                t_copy.text_muted
                                                                            } else {
                                                                                t_copy.text_primary
                                                                            },
                                                                        ))
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            {
                                                                                let root = root.clone();
                                                                                move |_, _, cx| {
                                                                                    let _ = root.update(
                                                                                        cx,
                                                                                        |r, cx| {
                                                                                            r.focus_diarize_count_input(cx);
                                                                                        },
                                                                                    );
                                                                                    cx.stop_propagation();
                                                                                }
                                                                            },
                                                                        )
                                                                        .child(if is_empty_draft {
                                                                            "Auto".to_string()
                                                                        } else {
                                                                            count_draft_owned.clone()
                                                                        })
                                                                        .when(
                                                                            diarize_count_caret_visible
                                                                                && !is_empty_draft,
                                                                            |inp| {
                                                                                inp.child(
                                                                                    div()
                                                                                        .w(px(1.))
                                                                                        .h(rem(11.))
                                                                                        .ml(px(1.))
                                                                                        .bg(rgba(
                                                                                            t_copy.text_primary,
                                                                                        )),
                                                                                )
                                                                            },
                                                                        ),
                                                                )
                                                                // Increment (+)
                                                                .child(
                                                                    div()
                                                                        .id("tr-dz-count-inc")
                                                                        .w(rem(20.))
                                                                        .h(rem(20.))
                                                                        .rounded(rem(5.))
                                                                        .bg(rgba(with_alpha(
                                                                            t_copy.popup_item_hover(),
                                                                            count_inc_hov,
                                                                        )))
                                                                        .cursor_pointer()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .font_family(FONT_UI)
                                                                        .text_size(rem(13.))
                                                                        .text_color(rgba(
                                                                            lerp_rgb(
                                                                                t_copy.text_muted,
                                                                                t_copy.text_primary,
                                                                                count_inc_hov,
                                                                            ),
                                                                        ))
                                                                        .on_hover({
                                                                            let root = root.clone();
                                                                            move |hovered, _, cx| {
                                                                                let _ = root.update(
                                                                                    cx,
                                                                                    |r, cx| {
                                                                                        r.animate_fade(
                                                                                            "tr-dz-inc-hov",
                                                                                            if *hovered { 1.0 } else { 0.0 },
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                );
                                                                            }
                                                                        })
                                                                        .on_mouse_down(
                                                                            MouseButton::Left,
                                                                            {
                                                                                let root = root.clone();
                                                                                move |_, _, cx| {
                                                                                    let _ = root.update(
                                                                                        cx,
                                                                                        |r, cx| {
                                                                                            r.step_meeting_expected_speakers(
                                                                                                1,
                                                                                                cx,
                                                                                            );
                                                                                        },
                                                                                    );
                                                                                    cx.stop_propagation();
                                                                                }
                                                                            },
                                                                        )
                                                                        .child("+"),
                                                                ),
                                                        ),
                                                )
                                            })
                                            .child(super::render_dashed_divider(
                                                t_copy.border_color,
                                                4.0,
                                                4.0,
                                            ))
                                            // Saved speakers checklist
                                            .child(if speakers.is_empty() {
                                                div()
                                                    .px(rem(8.))
                                                    .py(rem(6.))
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(12.))
                                                    .text_color(rgba(t_copy.text_muted))
                                                    .child("No saved speakers yet")
                                                    .into_any_element()
                                            } else {
                                                div()
                                                    .id("tr-dz-speakers-list")
                                                    .track_scroll(diarize_speakers_scroll)
                                                    .max_h(rem(216.))
                                                    .overflow_y_scroll()
                                                    .on_scroll_wheel(|_, _, cx| {
                                                        cx.stop_propagation();
                                                    })
                                                    .child(
                                                        smooth_scroll_wrapper(
                                                            SmoothScrollId::DiarizeSpeakersList,
                                                            diarize_speakers_scroll.clone(),
                                                            root.clone(),
                                                        )
                                                        .flex()
                                                        .flex_col()
                                                        .gap(rem(2.))
                                                        .children(speakers.iter().map(|sp| {
                                                        let sid = sp.id;
                                                        let is_locked = restricted_speaker_ids
                                                            .contains(&sid);
                                                        let acc =
                                                            t_copy.speaker_accent(sp.color_idx);
                                                        let sp_icon =
                                                            speaker_icon_by_name(&sp.icon);
                                                        let hov_key = format!("tr-dz-sp-{sid}");
                                                        let sp_hov = fades
                                                            .get(&hov_key)
                                                            .copied()
                                                            .unwrap_or(0.0);
                                                        let root_h = root.clone();
                                                        let root_c = root.clone();
                                                        div()
                                                            .id(format!("tr-dz-sp-row-{sid}"))
                                                            .h(rem(ENTRY_HEIGHT))
                                                            .pl(rem(6.))
                                                            .pr(rem(6.))
                                                            .rounded(rem(8.))
                                                            .bg(rgba(if is_locked {
                                                                t_copy.popup_item_active()
                                                            } else {
                                                                with_alpha(
                                                                    t_copy.popup_item_hover(),
                                                                    sp_hov,
                                                                )
                                                            }))
                                                            .cursor_pointer()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_between()
                                                            .gap(rem(6.))
                                                            .on_hover(move |hovered, _, cx| {
                                                                let _ =
                                                                    root_h.update(cx, |r, cx| {
                                                                        r.animate_fade(
                                                                            &hov_key,
                                                                            if *hovered {
                                                                                1.0
                                                                            } else {
                                                                                0.0
                                                                            },
                                                                            cx,
                                                                        );
                                                                    });
                                                            })
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = root_c.update(
                                                                        cx,
                                                                        |r, cx| {
                                                                            r.toggle_meeting_restricted_speaker(
                                                                                sid, cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w(px(0.))
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(rem(7.))
                                                                    .child(
                                                                        div()
                                                                            .w(rem(16.))
                                                                            .h(rem(16.))
                                                                            .rounded(rem(5.))
                                                                            .bg(rgba(acc.bg))
                                                                            .border_1()
                                                                            .border_color(rgba(
                                                                                acc.border,
                                                                            ))
                                                                            .flex_shrink_0()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .child(
                                                                                svg()
                                                                                    .data(sp_icon)
                                                                                    .w(rem(10.))
                                                                                    .h(rem(10.))
                                                                                    .text_color(
                                                                                        rgba(
                                                                                            acc.text,
                                                                                        ),
                                                                                    ),
                                                                            ),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex_1()
                                                                            .min_w(px(0.))
                                                                            .overflow_hidden()
                                                                            .whitespace_nowrap()
                                                                            .text_ellipsis()
                                                                            .text_sm()
                                                                            .font_family(FONT_UI)
                                                                            .font_weight(
                                                                                WEIGHT_MEDIUM,
                                                                            )
                                                                            .text_color(rgba(
                                                                                t_copy.text_primary,
                                                                            ))
                                                                            .child(
                                                                                sp.name.clone(),
                                                                            ),
                                                                    ),
                                                            )
                                                            .when(is_locked, |row| {
                                                                row.child(
                                                                    svg()
                                                                        .data(ICON_CHECK)
                                                                        .w(rem(12.))
                                                                        .h(rem(12.))
                                                                        .flex_shrink_0()
                                                                        .text_color(rgba(
                                                                            t_copy.text_secondary,
                                                                        )),
                                                                )
                                                            })
                                                    })),
                                                    )
                                                    .into_any_element()
                                            }),
                                    ))
                                    .with_priority(1070),
                                )
                            }),
            )
        })
        // Animated expanding Search container (exact 28x28 closed, bg_canvas, border always visible)
        .child(
            div()
                .id("transcript-page-search-box")
                .mr(rem(4.))
                .w(rem(search_box_w))
                .h(rem(28.))
                .rounded(rem(9.))
                .bg(rgba(t.bg_canvas))
                .border_1()
                .border_color(rgba(lerp_rgb(t.border_subtle, t.border_color, border_alpha)))
                .flex()
                .flex_row()
                .items_center()
                .when(slide > 0.01, |box_el| {
                    box_el.cursor_text().on_mouse_down(MouseButton::Left, {
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.focus_transcript_search(cx));
                            cx.stop_propagation();
                        }
                    })
                })
                .child(
                    div()
                        .id("transcript-page-search-btn")
                        .relative()
                        .when(slide <= 0.01, |el| el.w_full())
                        .when(slide > 0.01, |el| el.w(rem(26.)))
                        .h_full()
                        .rounded(rem(8.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(t.bg_hover)))
                        .on_hover({
                            let root = root.clone();
                            move |hovered, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    if *hovered {
                                        r.set_toolbar_tooltip_hover(Some("tr-search"), cx);
                                    } else {
                                        r.clear_toolbar_tooltip_hover("tr-search", cx);
                                    }
                                });
                            }
                        })
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.dismiss_toolbar_tooltip("tr-search", cx);
                                    r.toggle_transcript_search(cx);
                                });
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            svg()
                                .data(if show_close_icon {
                                    ICON_CLOSE_SM
                                } else {
                                    ICON_SEARCH
                                })
                                .w(rem(18.))
                                .h(rem(18.))
                                .text_color(rgba(t.text_muted)),
                        )
                        .when(show_tt("tr-search"), |tt_el| {
                            tt_el.child(render_anchored_tooltip(
                                if show_close_icon {
                                    "Clear Search"
                                } else {
                                    find_tooltip
                                },
                                None,
                                tooltip_progress,
                                t,
                            ))
                        }),
                )
                .when(slide > 0.05, |box_el| {
                    box_el.child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .pr(rem(8.))
                            .pl(rem(2.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .opacity(slide)
                            .flex()
                            .flex_row()
                            .items_center()
                            .font_family(FONT_UI)
                            .text_size(rem(12.))
                            .text_color(rgba(if search_query.is_empty() {
                                t.text_faint
                            } else {
                                t.text_primary
                            }))
                            .when(search_query.is_empty(), |t_el| {
                                t_el.child(
                                    div()
                                        .w(px(1.))
                                        .h(rem(13.))
                                        .bg(rgba(t.text_primary))
                                        .opacity(if search_caret_visible { 1.0 } else { 0.0 }),
                                )
                            })
                            .child(if search_query.is_empty() {
                                "Find".to_string()
                            } else {
                                search_query.to_string()
                            })
                            .when(!search_query.is_empty(), |t_el| {
                                t_el.child(
                                    div()
                                        .ml(px(1.))
                                        .w(px(1.))
                                        .h(rem(13.))
                                        .bg(rgba(t.text_primary))
                                        .opacity(if search_caret_visible { 1.0 } else { 0.0 }),
                                )
                            }),
                    )
                }),
        )
        // Copy button capsule: right-anchored 28x28 resting; hovering smoothly slides a chevron-down
        // sub-button out to the LEFT of the copy icon with zero shift of the copy button itself.
        .child({
            let t_copy = *t;
            let smooth = |v: f32| {
                let c = v.clamp(0.0, 1.0);
                c * c * (3.0 - 2.0 * c)
            };
            let exp_raw = if copy_menu_open {
                1.0
            } else {
                fades.get("tr-copy-exp").copied().unwrap_or(0.0)
            };
            let copy_exp = smooth(exp_raw);
            let op_chev = ((copy_exp - 0.15) / 0.85).clamp(0.0, 1.0);
            let chev_hov = fades.get("tr-copy-chev-hov").copied().unwrap_or(0.0);
            let copy_btn_hov = fades.get("tr-copy-btn-hov").copied().unwrap_or(0.0);
            let menu_fade = fades.get("tr-copy-menu-fade").copied().unwrap_or(0.0);
            let menu_eased = smooth(menu_fade);
            let chev_slot_w = 15.0_f32;
            let opt_labels: [&str; 2] = if is_transcript_view {
                ["Copy as transcript", "Copy as raw"]
            } else {
                ["Copy as markdown", "Copy as raw"]
            };

            div()
                .relative()
                .flex_shrink_0()
                .child(
                    div()
                        .id("transcript-page-copy-wrap")
                        .relative()
                        .flex_shrink_0()
                        .h(rem(28.))
                        .rounded(rem(9.))
                        .border_1()
                        .border_color(rgba(t.border_subtle))
                        .flex()
                        .flex_row()
                        .items_center()
                .on_hover({
                    let root = root.clone();
                    move |hovered, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.set_copy_wrap_hovered(*hovered, cx);
                        });
                    }
                })
                // Left sub-button: compact chevron-down that slides in flush on the left
                .when(copy_exp > 0.01, |el| {
                    let chev_bg_k = if copy_menu_open { 1.0 } else { chev_hov };
                    el.child(
                        div()
                            .id("tr-copy-chevron-btn")
                            .w(rem(chev_slot_w * copy_exp))
                            .h_full()
                            .rounded(rem(7.))
                            .overflow_hidden()
                            .opacity(op_chev)
                            .bg(rgba(with_alpha(t_copy.bg_hover, chev_bg_k)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_hover({
                                let root = root.clone();
                                move |hovered, _, cx| {
                                    let _ = root.update(cx, |r, cx| {
                                        r.animate_fade(
                                            "tr-copy-chev-hov",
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
                                        r.dismiss_toolbar_tooltip("tr-copy", cx);
                                        r.toggle_copy_menu(cx);
                                    });
                                    cx.stop_propagation();
                                }
                            })
                            .child(
                                svg()
                                    .data(ICON_COPY_CHEVRON)
                                    .w(rem(11.))
                                    .h(rem(11.))
                                    .flex_shrink_0()
                                    .text_color(rgba(lerp_rgb(
                                        t_copy.text_muted,
                                        t_copy.text_primary,
                                        chev_bg_k,
                                    ))),
                            ),
                    )
                })
                // Right sub-button: fixed 26x26 copy button (never moves as chevron expands left)
                .child(
                    div()
                        .id("transcript-page-copy-btn")
                        .relative()
                        .w(rem(26.))
                        .h_full()
                        .flex_shrink_0()
                        .rounded(rem(8.))
                        .bg(rgba(with_alpha(t.bg_hover, copy_btn_hov)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_hover({
                            let root = root.clone();
                            move |hovered, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.animate_fade(
                                        "tr-copy-btn-hov",
                                        if *hovered { 1.0 } else { 0.0 },
                                        cx,
                                    );
                                    if *hovered {
                                        r.set_toolbar_tooltip_hover(Some("tr-copy"), cx);
                                    } else {
                                        r.clear_toolbar_tooltip_hover("tr-copy", cx);
                                    }
                                });
                            }
                        })
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.dismiss_toolbar_tooltip("tr-copy", cx);
                                    r.close_copy_menu(cx);
                                    r.copy_active_view(cx);
                                });
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            div()
                                .relative()
                                .w(rem(18.))
                                .h(rem(18.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(copy_done_fade < 0.99, |el| {
                                    el.child(
                                        svg()
                                            .data(ICON_COPY)
                                            .w(rem(18.))
                                            .h(rem(18.))
                                            .opacity((1.0 - copy_done_fade).clamp(0.0, 1.0))
                                            .text_color(rgba(t.text_muted)),
                                    )
                                })
                                .when(copy_done_fade > 0.01, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                svg()
                                                    .data(ICON_COPY_CHECK)
                                                    .w(rem(18.))
                                                    .h(rem(18.))
                                                    .opacity(copy_done_fade.clamp(0.0, 1.0))
                                                    .text_color(rgba(t.text_secondary)),
                                            ),
                                    )
                                }),
                        )
                        .when(show_tt("tr-copy") && !copy_menu_open, |tt_el| {
                            tt_el.child(render_anchored_tooltip(
                                copy_tooltip,
                                None,
                                tooltip_progress,
                                t,
                            ))
                        }),
                ),
                )
                // Copy format dropdown menu (mounted as sibling of the stateful wrap inside plain `div().relative()`)
                .when(menu_fade > 0.005, |el| {
                    el.child(
                        deferred(super::paint_in_layer(
                            div()
                                .id("tr-copy-format-menu")
                                .occlude()
                                .absolute()
                                .top(rem(32.0 - 4.0 * (1.0 - menu_eased)))
                                .right_0()
                                .w(rem(188.))
                                .px(rem(PANEL_PADDING_X))
                                .py(rem(PANEL_PADDING_Y))
                                .gap(rem(2.))
                                .rounded(rem(10.))
                                .overflow_hidden()
                                .bg(rgba(t_copy.bg_canvas))
                                .border_1()
                                .border_color(rgba(t_copy.border_color))
                                .shadow(vec![t_copy.shadow_lg()])
                                .opacity(menu_eased)
                                .flex()
                                .flex_col()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation()
                                })
                                .children(opt_labels.into_iter().enumerate().map(|(i, label)| {
                                    let is_raw_opt = i == 1;
                                    let is_default = is_raw_opt == copy_raw_is_default;
                                    let hov_key = format!("tr-copy-opt-{i}");
                                    let opt_hov =
                                        fades.get(&hov_key).copied().unwrap_or(0.0);
                                    let star_hov_key = format!("tr-copy-star-{i}");
                                    let star_hov =
                                        fades.get(&star_hov_key).copied().unwrap_or(0.0);
                                    let show_star_tt =
                                        tooltip_display == Some("tr-copy-make-default")
                                            && tooltip_progress > 0.005
                                            && !is_default;
                                    let root_h = root.clone();
                                    let root_c = root.clone();
                                    let root_sh = root.clone();
                                    let root_sc = root.clone();
                                    div()
                                        .id(format!("tr-copy-opt-{i}"))
                                        .h(rem(ENTRY_HEIGHT))
                                        .pl(rem(8.))
                                        .pr(rem(3.))
                                        .rounded(rem(8.))
                                        .bg(rgba(with_alpha(
                                            t_copy.popup_item_hover(),
                                            opt_hov,
                                        )))
                                        .cursor_pointer()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(rem(6.))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_h.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    &hov_key,
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_c.update(cx, |r, cx| {
                                                r.close_copy_menu(cx);
                                                if is_raw_opt {
                                                    r.copy_active_view_raw(cx);
                                                } else {
                                                    r.copy_active_view_formatted(cx);
                                                }
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            div()
                                                .whitespace_nowrap()
                                                .text_sm()
                                                .font_family(FONT_UI)
                                                .font_weight(WEIGHT_MEDIUM)
                                                .text_color(rgba(t_copy.text_primary))
                                                .child(label),
                                        )
                                        .child(if is_default {
                                            div()
                                                .w(rem(18.))
                                                .h(rem(18.))
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    svg()
                                                        .data(ICON_STAR_FILLED)
                                                        .w(rem(12.))
                                                        .h(rem(12.))
                                                        .text_color(rgba(t_copy.text_secondary)),
                                                )
                                                .into_any_element()
                                        } else {
                                            div()
                                                .id(format!("tr-copy-star-btn-{i}"))
                                                .relative()
                                                .w(rem(18.))
                                                .h(rem(18.))
                                                .rounded(rem(5.))
                                                .flex_shrink_0()
                                                .bg(rgba(with_alpha(
                                                    t_copy.popup_item_active(),
                                                    star_hov,
                                                )))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_hover(move |hovered, _, cx| {
                                                    let _ = root_sh.update(cx, |r, cx| {
                                                        r.animate_fade(
                                                            &star_hov_key,
                                                            if *hovered { 1.0 } else { 0.0 },
                                                            cx,
                                                        );
                                                        if *hovered {
                                                            r.set_toolbar_tooltip_hover(
                                                                Some("tr-copy-make-default"),
                                                                cx,
                                                            );
                                                        } else {
                                                            r.clear_toolbar_tooltip_hover(
                                                                "tr-copy-make-default",
                                                                cx,
                                                            );
                                                        }
                                                    });
                                                })
                                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                    let _ = root_sc.update(cx, |r, cx| {
                                                        r.dismiss_toolbar_tooltip(
                                                            "tr-copy-make-default",
                                                            cx,
                                                        );
                                                        r.set_copy_default_raw(is_raw_opt, cx);
                                                    });
                                                    cx.stop_propagation();
                                                })
                                                .child(
                                                    svg()
                                                        .data(ICON_STAR_OUTLINE)
                                                        .w(rem(12.))
                                                        .h(rem(12.))
                                                        .text_color(rgba(lerp_rgb(
                                                            t_copy.text_muted,
                                                            t_copy.text_primary,
                                                            star_hov,
                                                        ))),
                                                )
                                                .when(show_star_tt, |tt_el| {
                                                    tt_el.child(render_anchored_tooltip(
                                                        "Make default",
                                                        None,
                                                        tooltip_progress,
                                                        &t_copy,
                                                    ))
                                                })
                                                .into_any_element()
                                        })
                                })),
                        ))
                        .with_priority(1070),
                    )
                })
        })
        .into_any_element()
}

/// Fast pure-Rust word-wrap height estimator (in rem) for virtualizing transcript bubbles.
fn estimate_bubble_height_rem(text: &str, col_w_rem: f32) -> f32 {
    let inner_w = (col_w_rem - 24.0).max(120.0);
    let char_unit = 7.35_f32;
    let mut lines = 1usize;
    let mut line_w = 0.0_f32;
    let space_w = 0.45 * char_unit;

    for (wi, word) in text.split_whitespace().enumerate() {
        let mut word_w = 0.0_f32;
        for ch in word.chars() {
            let factor = match ch {
                'i' | 'l' | 't' | 'f' | 'r' | 'j' | 'I' | '1' | '.' | ',' | ':' | ';' | '\''
                | '!' | '|' => 0.48,
                'm' | 'w' | 'M' | 'W' | '@' | '%' => 1.42,
                c if c.is_uppercase() => 1.15,
                _ => 1.0,
            };
            word_w += factor * char_unit;
        }
        if wi == 0 {
            if word_w > inner_w {
                lines += (word_w / inner_w).floor() as usize;
                line_w = word_w % inner_w;
            } else {
                line_w = word_w;
            }
        } else if line_w + space_w + word_w <= inner_w {
            line_w += space_w + word_w;
        } else {
            lines += 1;
            if word_w > inner_w {
                lines += (word_w / inner_w).floor() as usize;
                line_w = word_w % inner_w;
            } else {
                line_w = word_w;
            }
        }
    }
    lines.max(1) as f32 * 19.5 + 16.0
}

const TRANSCRIPT_ROW_GAP_REM: f32 = 5.0;

#[inline]
fn col_w_bucket_key(col_w_rem: f32) -> i32 {
    (col_w_rem * 2.0).round() as i32
}

/// Measured painted heights for transcript bubbles, paired with a monotonic version counter
/// bumped whenever a height is inserted/updated or cleared.
#[derive(Default, Debug)]
pub struct TranscriptRowHeights {
    pub heights: HashMap<i64, f32>,
    version: u64,
}

impl TranscriptRowHeights {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn insert(&mut self, seg_id: i64, actual_h: f32) -> bool {
        if let Some(&prev) = self.heights.get(&seg_id) {
            if (prev - actual_h).abs() <= 0.5 {
                return false;
            }
        }
        self.heights.insert(seg_id, actual_h);
        self.version = self.version.wrapping_add(1);
        true
    }

    pub fn clear(&mut self) {
        if !self.heights.is_empty() {
            self.heights.clear();
            self.version = self.version.wrapping_add(1);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TranscriptRowLayout {
    pub seg_idx: usize,
    pub top_rem: f32,
    pub height_rem: f32,
    pub ts_label: Option<String>,
}

/// Pre-sorted timestamp mark stored in scale-independent rem units.
#[derive(Clone, Debug, PartialEq)]
pub struct TranscriptTsMark {
    pub seg_idx: usize,
    pub content_y_rem: f32,
    pub label: String,
    pub is_mic: bool,
}

/// Two-tier layout/search/timestamp cache for `render_transcript_page` and `render_meeting_view`.
///
/// - **Segment tier** (keyed by `segments_gen` + `col_w_bucket`): stores `estimated_heights_rem`
///   and lazily-allocated `lowered_texts` (only built when a non-empty search query is active).
/// - **View tier** (keyed by `search_query` + `row_heights_gen` + segment tier): stores filtered
///   `rows`, `total_list_h`, and pre-sorted `ts_marks` in rem.
#[derive(Default, Debug)]
pub struct TranscriptLayoutCache {
    // Tier 1: segment-tier state
    segments_gen: Option<u64>,
    col_w_bucket: Option<i32>,
    pub estimated_heights_rem: Vec<f32>,
    lowered_texts_gen: Option<u64>,
    pub lowered_texts: Vec<String>,

    // Tier 2: view-tier state
    cached_search_query: String,
    cached_row_heights_gen: Option<u64>,
    tier2_valid: bool,
    pub rows: Vec<TranscriptRowLayout>,
    pub total_list_h: f32,
    pub ts_marks: Vec<TranscriptTsMark>,

    #[cfg(test)]
    pub tier1_rebuilds: usize,
    #[cfg(test)]
    pub lowered_rebuilds: usize,
    #[cfg(test)]
    pub tier2_rebuilds: usize,
}

impl TranscriptLayoutCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ensures both segment-tier and view-tier caches are fresh for the current frame.
    pub fn ensure_fresh(
        &mut self,
        segments: &[TranscriptSegment],
        segments_gen: u64,
        search_query: &str,
        col_w_rem: f32,
        row_heights: &mut TranscriptRowHeights,
    ) {
        let bucket = col_w_bucket_key(col_w_rem);
        let segments_changed =
            self.segments_gen != Some(segments_gen) || self.estimated_heights_rem.len() != segments.len();
        let width_changed = self.col_w_bucket != Some(bucket);

        if width_changed && self.col_w_bucket.is_some() {
            // Measured bubble heights belong to the previous column width.
            row_heights.clear();
        }

        if segments_changed || width_changed {
            self.estimated_heights_rem.clear();
            self.estimated_heights_rem.reserve(segments.len());
            for seg in segments {
                self.estimated_heights_rem
                    .push(estimate_bubble_height_rem(&seg.text, col_w_rem));
            }
            #[cfg(test)]
            {
                self.tier1_rebuilds += 1;
            }
        }

        if segments_changed {
            self.lowered_texts.clear();
            self.lowered_texts_gen = None;
        }

        let has_query = !search_query.is_empty();
        if has_query && self.lowered_texts_gen != Some(segments_gen) {
            self.lowered_texts.clear();
            self.lowered_texts.reserve(segments.len());
            for seg in segments {
                self.lowered_texts.push(seg.text.to_ascii_lowercase());
            }
            self.lowered_texts_gen = Some(segments_gen);
            #[cfg(test)]
            {
                self.lowered_rebuilds += 1;
            }
        }

        self.segments_gen = Some(segments_gen);
        self.col_w_bucket = Some(bucket);

        let heights_gen = row_heights.version();
        let query_changed = self.cached_search_query != search_query;
        let heights_changed = self.cached_row_heights_gen != Some(heights_gen);

        if !segments_changed && !width_changed && !query_changed && !heights_changed && self.tier2_valid {
            return;
        }

        self.rows.clear();
        self.ts_marks.clear();
        let query_lower = if has_query {
            search_query.to_ascii_lowercase()
        } else {
            String::new()
        };

        let mut last_shown_ts_ms: Option<i64> = None;
        let mut cum_y_rem = 0.0_f32;

        for (idx, seg) in segments.iter().enumerate() {
            if has_query && !self.lowered_texts[idx].contains(&query_lower) {
                continue;
            }
            let h = row_heights
                .heights
                .get(&seg.id)
                .copied()
                .unwrap_or(self.estimated_heights_rem[idx]);
            let show = match last_shown_ts_ms {
                None => true,
                Some(prev) => seg.start_ms - prev >= 30_000,
            };
            let ts_label = if show {
                last_shown_ts_ms = Some(seg.start_ms);
                let ts_str = crate::enhance::format_timestamp_ms(seg.start_ms);
                // Scroll container has pt(rem(12.)); store scale-independent content-space Y in rem.
                self.ts_marks.push(TranscriptTsMark {
                    seg_idx: idx,
                    content_y_rem: 12.0 + cum_y_rem,
                    label: ts_str.clone(),
                    is_mic: seg.channel == SpeakerChannel::Mic,
                });
                Some(ts_str)
            } else {
                None
            };
            self.rows.push(TranscriptRowLayout {
                seg_idx: idx,
                top_rem: cum_y_rem,
                height_rem: h,
                ts_label,
            });
            cum_y_rem += h + TRANSCRIPT_ROW_GAP_REM;
        }

        self.total_list_h = (cum_y_rem - TRANSCRIPT_ROW_GAP_REM).max(0.0);
        self.cached_search_query.clear();
        self.cached_search_query.push_str(search_query);
        self.cached_row_heights_gen = Some(heights_gen);
        self.tier2_valid = true;
        #[cfg(test)]
        {
            self.tier2_rebuilds += 1;
        }
    }
}

/// Binary-searches pre-sorted `marks` (stored in rem) for the active sticky transcript timestamp
/// and its vertical pin offset in O(log M) with zero heap allocations.
pub fn compute_sticky_timestamp_from_marks(
    marks: &[TranscriptTsMark],
    scroll_y: f32,
    scale: f32,
) -> Option<(usize, String, bool, f32)> {
    const PIN_REST_REM: f32 = 11.0;
    const TS_PUSH_DIST: f32 = 30.0;

    if marks.is_empty() {
        return None;
    }
    let scroll_y_rem = scroll_y / scale;
    let passed = marks.partition_point(|m| {
        let ts_rel_y = (m.content_y_rem - scroll_y_rem) + PIN_REST_REM;
        ts_rel_y <= PIN_REST_REM
    });
    if passed == 0 {
        return None;
    }
    let active = &marks[passed - 1];
    let pin_y = if let Some(next) = marks.get(passed) {
        let next_ts_y = (next.content_y_rem - scroll_y_rem) + PIN_REST_REM;
        (next_ts_y - TS_PUSH_DIST).min(PIN_REST_REM)
    } else {
        PIN_REST_REM
    };
    Some((active.seg_idx, active.label.clone(), active.is_mic, pin_y))
}

/// Compute the effective transcript column width in `rem` from the scroll container width
/// (falling back to viewport width on the first layout frame), accounting for horizontal
/// column padding (`56rem * 2 = 112rem`) and clamping to `[160.0, max_col_w_rem]`.
pub(crate) fn effective_transcript_col_w_rem(
    scroll_w_px: f32,
    viewport_w_px: f32,
    scale: f32,
    max_col_w_rem: f32,
) -> f32 {
    let safe_scale = scale.max(0.5);
    let container_w_px = if scroll_w_px > 1.0 {
        scroll_w_px
    } else {
        viewport_w_px
    };
    let avail_rem = (container_w_px / safe_scale) - 112.0;
    let upper = max_col_w_rem.max(160.0);
    avail_rem.clamp(160.0, upper)
}

/// Full-page Transcript tab body rendered directly inside the centered note column.
/// Virtualized: only builds GPUI elements for bubbles overlapping the visible viewport (+overscan).
#[allow(clippy::too_many_arguments)]
pub fn render_transcript_page(
    t: &Theme,
    root: WeakEntity<RootView>,
    segments: &[TranscriptSegment],
    speakers: &[SpeakerProfileRecord],
    selected_segments: &HashSet<i64>,
    fades: &HashMap<String, f32>,
    is_recording: bool,
    active_channel: Option<SpeakerChannel>,
    partial_live: Option<(SpeakerChannel, &str)>,
    anim_secs: f32,
    status_text: Option<&str>,
    search_query: &str,
    live_bubble_size: (f32, f32),
    live_bubble_target: &std::cell::Cell<(f32, f32)>,
    scroll_handle: &ScrollHandle,
    col_w_rem: f32,
    layout_cache: &TranscriptLayoutCache,
    row_heights: Rc<RefCell<TranscriptRowHeights>>,
    pinned_ts_idx: Option<usize>,
    hidden_for_scroll: bool,
    diarize_enabled: bool,
    reduced_motion: bool,
    window: &mut gpui::Window,
) -> AnyElement {
    let t_copy = *t;
    let has_query = !search_query.is_empty();

    let mic_bubble_bg = t.accent_bg;
    let line_h_rem = 19.5_f32;
    let min_bubble_w = 48.0_f32;
    let min_bubble_h = line_h_rem + 16.0; // 1 line (19.5) + py(8) * 2 = 35.5
    let col_w = col_w_rem.max(min_bubble_w + 24.0);

    // Compute exact target (width, height) for the live streaming bubble (hugs text up to 560px)
    let live_ch = if is_recording {
        partial_live.map(|(ch, _)| ch).or(active_channel)
    } else {
        None
    };
    let partial_opt = partial_live.map(|(_, s)| s.trim()).filter(|s| !s.is_empty());
    let (display_w, display_h, target_inner_w) = if live_ch.is_some() {
        let (target_w, target_h) = if let Some(txt) = partial_opt {
            let scale = (window.rem_size().as_f32() / 16.0).max(0.5);
            let font = gpui::Font {
                family: FONT_UI.into(),
                features: gpui::FontFeatures::default(),
                fallbacks: None,
                weight: FontWeight::NORMAL,
                style: gpui::FontStyle::Normal,
            };
            let run = gpui::TextRun {
                len: txt.len(),
                font,
                color: rgba(0xffffffff).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let max_inner_w = (col_w - 24.0) * scale;
            let line_h_px = line_h_rem * scale;
            let (inner_w_rem, lines_count) = match window.text_system().shape_text(
                txt.to_string().into(),
                px(13.5 * scale),
                &[run],
                Some(px(max_inner_w)),
                None,
            ) {
                Ok(lines) => lines
                    .first()
                    .and_then(|wl| wl.position_for_index(txt.len(), px(line_h_px)))
                    .map(|end_pos| {
                        let lc = ((end_pos.y.as_f32() / line_h_px).round() as usize) + 1;
                        let w = if lc > 1 {
                            col_w - 24.0
                        } else {
                            (end_pos.x.as_f32() / scale).ceil() + 30.0
                        };
                        (w, lc)
                    })
                    .unwrap_or((col_w - 24.0, 1)),
                Err(_) => (col_w - 24.0, 1),
            };
            let tw = (inner_w_rem + 24.0).clamp(min_bubble_w, col_w);
            let th = (lines_count as f32 * line_h_rem + 16.0).max(min_bubble_h);
            (tw, th)
        } else {
            (min_bubble_w, min_bubble_h)
        };
        live_bubble_target.set((target_w, target_h));
        let dw = if live_bubble_size.0 > 1.0 {
            live_bubble_size.0
        } else {
            target_w
        };
        let dh = if live_bubble_size.1 > 1.0 {
            live_bubble_size.1
        } else {
            target_h
        };
        (
            dw.clamp(min_bubble_w, col_w),
            dh.max(min_bubble_h),
            (target_w - 24.0).max(24.0),
        )
    } else {
        live_bubble_target.set((min_bubble_w, min_bubble_h));
        (min_bubble_w, min_bubble_h, 24.0)
    };

    let scale = (window.rem_size().as_f32() / 16.0).max(0.5);
    let rows = &layout_cache.rows;
    let total_list_h = layout_cache.total_list_h;
    let vp_h_rem = (scroll_handle.bounds().size.height.as_f32() / scale).max(700.0);
    let scroll_y_rem = (-scroll_handle.offset().y.as_f32() / scale).max(0.0);
    // When opening the Transcript tab (about to jump to bottom), virtualize around the bottom immediately.
    let eff_scroll_y = if hidden_for_scroll {
        (total_list_h - vp_h_rem).max(0.0)
    } else {
        scroll_y_rem
    };
    let overscan_rem = 450.0_f32;
    let min_vis_y = (eff_scroll_y - overscan_rem).max(0.0);
    let max_vis_y = eff_scroll_y + vp_h_rem + overscan_rem;

    let vis_start = rows
        .partition_point(|r| r.top_rem + r.height_rem < min_vis_y)
        .min(rows.len());
    let vis_end = rows
        .partition_point(|r| r.top_rem <= max_vis_y)
        .max(vis_start)
        .min(rows.len());

    let top_spacer_rem = if vis_start == 0 {
        0.0
    } else if vis_start < rows.len() {
        (rows[vis_start].top_rem - TRANSCRIPT_ROW_GAP_REM).max(0.0)
    } else {
        total_list_h
    };
    let bottom_spacer_rem = if vis_end < rows.len() {
        let rendered_end_y = if vis_end > 0 {
            rows[vis_end - 1].top_rem + rows[vis_end - 1].height_rem
        } else {
            0.0
        };
        (total_list_h - rendered_end_y - TRANSCRIPT_ROW_GAP_REM).max(0.0)
    } else {
        0.0
    };

    div()
        .id("transcript-page-body")
        .w_full()
        .min_w(px(0.))
        .when(hidden_for_scroll, |el| el.opacity(0.0))
        .flex()
        .flex_col()
        .gap(rem(TRANSCRIPT_ROW_GAP_REM))
        .when(rows.is_empty() && live_ch.is_none(), |el| {
            el.child(
                div()
                    .py(rem(40.))
                    .text_center()
                    .font_family(FONT_UI)
                    .text_size(rem(13.))
                    .text_color(rgba(t.text_muted))
                    .child(if let Some(st) = status_text {
                        st.to_string()
                    } else if segments.is_empty() {
                        "Press Play above to start local transcription.".to_string()
                    } else {
                        "No transcript lines match your search.".to_string()
                    }),
            )
        })
        .when(top_spacer_rem > 0.5, |el| {
            el.child(div().w_full().h(rem(top_spacer_rem)).flex_shrink_0())
        })
        .children(
            rows[vis_start..vis_end]
                .iter()
                .enumerate()
                .map(|(local_i, row)| {
            let seg_idx = row.seg_idx;
            let seg = &segments[seg_idx];
            let ts_opt = &row.ts_label;
            let est_h = row.height_rem;
            let is_mic = seg.channel == SpeakerChannel::Mic;
            let sp_acc = if !is_mic && diarize_enabled {
                seg.speaker_color.map(|c| t_copy.speaker_accent(c))
            } else {
                None
            };
            // Show speaker header whenever the speaker changes (Me, recognized speaker, or Unknown speaker).
            let prev_seg = if vis_start + local_i > 0 {
                Some(&segments[rows[vis_start + local_i - 1].seg_idx])
            } else {
                None
            };
            let is_unknown = !is_mic && sp_acc.is_none();
            let show_mic_header = is_mic && prev_seg.is_none_or(|p| p.channel != SpeakerChannel::Mic);
            let show_unknown_header = is_unknown
                && prev_seg.is_none_or(|p| {
                    p.channel != SpeakerChannel::Desktop
                        || (diarize_enabled && p.speaker_color.is_some())
                });
            let show_named_header = sp_acc.is_some()
                && !seg.speaker_label.is_empty()
                && prev_seg.is_none_or(|p| {
                    p.channel != seg.channel
                        || p.speaker_label != seg.speaker_label
                        || p.speaker_color != seg.speaker_color
                });
            let show_speaker_header = show_mic_header || show_named_header || show_unknown_header;
            let speaker_header_icon: Option<&'static [u8]> = if show_mic_header {
                Some(ICON_MIC)
            } else if show_named_header {
                let icon_name = seg
                    .speaker_id
                    .and_then(|sid| speakers.iter().find(|s| s.id == sid))
                    .or_else(|| {
                        speakers
                            .iter()
                            .find(|s| s.name.eq_ignore_ascii_case(&seg.speaker_label))
                    })
                    .map(|s| s.icon.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("user");
                Some(speaker_icon_by_name(icon_name))
            } else {
                None
            };
            let bubble_content: AnyElement = if has_query {
                let ranges = find_case_insensitive_ranges(&seg.text, search_query);
                if ranges.is_empty() {
                    div().child(seg.text.clone()).into_any_element()
                } else {
                    let style = HighlightStyle {
                        background_color: Some(rgba(t_copy.selection).into()),
                        ..Default::default()
                    };
                    let hl: Vec<(Range<usize>, HighlightStyle)> =
                        ranges.into_iter().map(|r| (r, style)).collect();
                    StyledText::new(seg.text.clone())
                        .with_highlights(hl)
                        .into_any_element()
                }
            } else {
                div().child(seg.text.clone()).into_any_element()
            };

            let seg_id = seg.id;
            let _is_sel = selected_segments.contains(&seg_id);
            let hov_key = format!("tr-bub-hov-{seg_id}");
            let gutter_hov_key = format!("tr-gut-hov-{seg_id}");
            let chk_hov_key = format!("tr-chk-hov-{seg_id}");
            let chk_val_key = format!("tr-chk-val-{seg_id}");
            let row_hov = fades.get(&hov_key).copied().unwrap_or(0.0);
            let gutter_hov = fades.get(&gutter_hov_key).copied().unwrap_or(0.0);
            let chk_hov = fades.get(&chk_hov_key).copied().unwrap_or(0.0);
            // Always read live tween value (no instant 1.0 fallback) so border & check fade smoothly with zero flash
            let chk_val = fades.get(&chk_val_key).copied().unwrap_or(0.0);
            let show_chk = row_hov.max(gutter_hov).max(chk_hov).max(chk_val).clamp(0.0, 1.0);

            let heights_ref = row_heights.clone();
            let is_pinned = pinned_ts_idx == Some(seg_idx);
            let ts_color = if is_mic {
                t_copy.accent_text_muted
            } else if let Some(acc) = sp_acc {
                acc.text_muted
            } else {
                t_copy.unknown_speaker.text_muted
            };
            let bubble_bg = if is_mic {
                mic_bubble_bg
            } else if let Some(acc) = sp_acc {
                acc.bg
            } else {
                t_copy.unknown_speaker.bg
            };
            // Every bubble has a 2px border matching its own fill when unselected,
            // transitioning to accent_border (Me), speaker accent border, or unknown_speaker.border when selected.
            let selected_border = if is_mic {
                t_copy.accent_border
            } else if let Some(acc) = sp_acc {
                acc.border
            } else {
                t_copy.unknown_speaker.border
            };
            let bubble_fg = if is_mic {
                t_copy.accent_text
            } else if let Some(acc) = sp_acc {
                acc.text
            } else {
                t_copy.unknown_speaker.text
            };
            let bubble_border = lerp_rgb(bubble_bg, selected_border, chk_val);

            let unchecked_bg = lerp_rgb(t_copy.bg_sunken, t_copy.bg_active, chk_hov);
            let chk_bg = lerp_rgb(unchecked_bg, selected_border, chk_val);
            let chk_border = lerp_rgb(t_copy.border_strong, selected_border, chk_val);

            let root_bub_click = root.clone();

            div()
                .id(format!("tr-row-{seg_id}"))
                .relative()
                .w_full()
                .flex()
                .flex_col()
                .items_start()
                .on_hover({
                    let root = root.clone();
                    let key = hov_key.clone();
                    move |hovered, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.animate_fade(&key, if *hovered { 1.0 } else { 0.0 }, cx);
                        });
                    }
                })
                // Lightweight painted-height cache for visible rows only (keeps virtualization pixel-exact)
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let s = (window.rem_size().as_f32() / 16.0).max(0.5);
                            let actual_h = bounds.size.height.as_f32() / s;
                            if actual_h > 10.0 && (actual_h - est_h).abs() > 0.5 {
                                heights_ref.borrow_mut().insert(seg_id, actual_h);
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .when(show_speaker_header, |el| {
                    let lbl_color = if show_mic_header {
                        t_copy.accent_text_muted
                    } else if show_unknown_header {
                        t_copy.unknown_speaker.text_muted
                    } else {
                        sp_acc.map(|a| a.text_muted).unwrap_or(t_copy.unknown_speaker.text_muted)
                    };
                    let header_text = if show_mic_header {
                        "Me".to_string()
                    } else if show_unknown_header {
                        "Unknown speaker".to_string()
                    } else {
                        seg.speaker_label.clone()
                    };
                    let header_pt = if prev_seg.is_some() { 10.0 } else { 0.0 };
                    el.child(
                        div()
                            .pl(rem(4.))
                            .pt(rem(header_pt))
                            .pb(rem(3.5))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rem(5.))
                            .when_some(speaker_header_icon, |h, icon_bytes| {
                                h.child(
                                    svg()
                                        .data(icon_bytes)
                                        .w(rem(13.))
                                        .h(rem(13.))
                                        .flex_shrink_0()
                                        .text_color(rgba(lbl_color)),
                                )
                            })
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight(450.0))
                                    .text_size(rem(12.5))
                                    .line_height(rem(15.))
                                    .text_color(rgba(lbl_color))
                                    .child(header_text),
                            ),
                    )
                })
                .when_some(ts_opt.clone(), |el, ts_str| {
                    let header_extra = if show_speaker_header {
                        18.5 + if prev_seg.is_some() { 10.0 } else { 0.0 }
                    } else {
                        0.0
                    };
                    let ts_top = 11.0 + header_extra;
                    el.when(!is_pinned && show_chk < 0.99, |el| {
                        el.child(
                            div()
                                .absolute()
                                .left(rem(-48.))
                                .top(rem(ts_top))
                                .w(rem(40.))
                                .text_right()
                                .opacity((1.0 - show_chk).clamp(0.0, 1.0))
                                .font_family(FONT_MONO)
                                .text_size(rem(11.5))
                                .line_height(rem(14.))
                                .text_color(rgba(ts_color))
                                .child(ts_str),
                        )
                    })
                })
                // Hover bridge + checklist-styled checkbox in the left timestamp gutter (zero gap from bubble edge)
                .child({
                    let root_g = root.clone();
                    let g_key = gutter_hov_key.clone();
                    let root_h = root.clone();
                    let root_c = root.clone();
                    let key = chk_hov_key.clone();
                    let chk_extra = if show_speaker_header {
                        18.5 + if prev_seg.is_some() { 10.0 } else { 0.0 }
                    } else {
                        0.0
                    };
                    let chk_top = 8.5 + chk_extra;
                    div()
                        .id(format!("tr-gut-{seg_id}"))
                        .absolute()
                        .left(rem(-32.))
                        .top_0()
                        .bottom_0()
                        .w(rem(32.))
                        .on_hover(move |hovered, _, cx| {
                            let _ = root_g.update(cx, |r, cx| {
                                r.animate_fade(&g_key, if *hovered { 1.0 } else { 0.0 }, cx);
                            });
                        })
                        .when(show_chk > 0.01, |el| {
                            el.child(
                                div()
                                    .id(format!("tr-chk-{seg_id}"))
                                    .absolute()
                                    .left(rem(5.))
                                    .top(rem(chk_top))
                                    .w(rem(18.))
                                    .h(rem(18.))
                                    .rounded(rem(6.))
                                    .bg(rgba(chk_bg))
                                    .border_1()
                                    .border_color(rgba(chk_border))
                                    .opacity(show_chk)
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
                                            r.toggle_segment_selected(seg_id, cx);
                                        });
                                        cx.stop_propagation();
                                    })
                                    .when(chk_val > 0.01, |el| {
                                        el.child(
                                            svg()
                                                .data(TR_CHECK_SVG)
                                                .w(rem(13.))
                                                .h(rem(13.))
                                                .opacity(chk_val)
                                                .text_color(rgba(bubble_fg)),
                                        )
                                    }),
                            )
                        })
                })
                // Bubble hugs its text width up to full manuscript width, permanent 2px border, click to select
                .child(
                    div()
                        .id(format!("tr-bub-{seg_id}"))
                        .max_w_full()
                        .px(rem(10.))
                        .py(rem(6.))
                        .rounded(rem(11.))
                        .bg(rgba(bubble_bg))
                        .border_2()
                        .border_color(rgba(bubble_border))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = root_bub_click.update(cx, |r, cx| {
                                r.toggle_segment_selected(seg_id, cx);
                            });
                            cx.stop_propagation();
                        })
                        .font_family(FONT_UI)
                        .text_size(rem(13.5))
                        .line_height(rem(line_h_rem))
                        .text_color(rgba(bubble_fg))
                        .child(bubble_content),
                )
        }),
        )
        .when(bottom_spacer_rem > 0.5, |el| {
            el.child(div().w_full().h(rem(bottom_spacer_rem)).flex_shrink_0())
        })
        // Live streaming bubble: hugs text up to 560px, smooth animated width/height, same 1-line ellipsis height
        .when_some(live_ch, |el, ch| {
            let is_mic = ch == SpeakerChannel::Mic;
            let dots = [0.0_f32, 0.18, 0.36];
            let animated_dots = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(3.5))
                .children(dots.into_iter().map(|offset| {
                    let pulse = if reduced_motion {
                        0.65
                    } else {
                        let phase = (anim_secs * 1.25 - offset) * std::f32::consts::TAU;
                        let wave = (0.5 + 0.5 * phase.sin()).powf(2.0);
                        0.14 + 0.86 * wave
                    };
                    div()
                        .w(rem(4.5))
                        .h(rem(4.5))
                        .rounded(rem(99.))
                        .bg(rgba(with_alpha(t_copy.text_primary, pulse)))
                }));

            let bubble_body: AnyElement = if let Some(txt) = partial_opt {
                div()
                    .w_full()
                    .max_w(rem(target_inner_w))
                    .min_w(px(0.))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_x(rem(3.5))
                    .children(txt.split_whitespace().map(|w| div().child(w.to_string())))
                    .child(
                        div()
                            .pl(rem(2.))
                            .h(rem(line_h_rem))
                            .flex()
                            .items_center()
                            .child(animated_dots),
                    )
                    .into_any_element()
            } else {
                div()
                    .h(rem(line_h_rem))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(animated_dots)
                    .into_any_element()
            };

            el.child(
                div()
                    .w_full()
                    .min_w(px(0.))
                    .flex()
                    .flex_row()
                    .justify_start()
                    .child(
                        div()
                            .w(rem(display_w))
                            .max_w_full()
                            .h(rem(display_h))
                            .overflow_hidden()
                            .px(rem(10.))
                            .py(rem(6.))
                            .rounded(rem(11.))
                            .bg(rgba(if is_mic {
                                mic_bubble_bg
                            } else {
                                t_copy.unknown_speaker.bg
                            }))
                            .border_2()
                            .border_color(rgba(if is_mic {
                                mic_bubble_bg
                            } else {
                                t_copy.unknown_speaker.bg
                            }))
                            .font_family(FONT_UI)
                            .text_size(rem(13.5))
                            .line_height(rem(line_h_rem))
                            .text_color(rgba(if is_mic {
                                t_copy.accent_text
                            } else {
                                t_copy.unknown_speaker.text_muted
                            }))
                            .child(bubble_body),
                    ),
            )
        })
        .into_any_element()
}

/// Bottom floating action pill centered with the note column when 1+ transcript bubbles are selected.
/// Contains square SVG buttons with proportional concentric rounding: Assign/Merge Speakers (when desktop bubbles selected), Copy, Delete, Clear selection.
pub fn render_transcript_selection_pill(
    t: &Theme,
    root: WeakEntity<RootView>,
    progress: f32,
    has_desktop_selected: bool,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let p = progress.clamp(0.0, 1.0);
    let eased = p * p * (3.0 - 2.0 * p);
    let slide_bottom = 20.0 - 12.0 * (1.0 - eased);
    let merge_hov = fades.get("tr-sel-merge").copied().unwrap_or(0.0);
    let copy_hov = fades.get("tr-sel-copy").copied().unwrap_or(0.0);
    let del_hov = fades.get("tr-sel-del").copied().unwrap_or(0.0);
    let clr_hov = fades.get("tr-sel-clear").copied().unwrap_or(0.0);

    div()
        .absolute()
        .bottom(rem(slide_bottom))
        .left_0()
        .right_0()
        .opacity(eased)
        .flex()
        .flex_row()
        .justify_center()
        .child(
            div()
                .id("transcript-selection-pill")
                .occlude()
                .h(rem(40.))
                .p(rem(3.))
                .rounded(rem(12.))
                .bg(rgba(t.bg_elevated))
                .border_1()
                .border_color(rgba(t.border_color))
                .shadow(vec![gpui::BoxShadow {
                    color: rgba(with_alpha(
                        0x000000ff,
                        if t.is_dark() { 0.10 } else { 0.035 },
                    ))
                    .into(),
                    offset: gpui::Point {
                        x: px(0.),
                        y: px(1.),
                    },
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                }])
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(3.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // 0. Assign / Merge Speakers (shown when 1+ desktop bubbles are selected)
                .when(has_desktop_selected, |pill| {
                    pill.child(
                        div()
                            .id("tr-sel-merge-btn")
                            .w(rem(32.))
                            .h(rem(32.))
                            .rounded(rem(9.))
                            .bg(rgba(with_alpha(t.bg_hover, merge_hov)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_hover({
                                let root = root.clone();
                                move |hovered, _, cx| {
                                    let _ = root.update(cx, |r, cx| {
                                        r.animate_fade(
                                            "tr-sel-merge",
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
                                        r.open_speaker_merge_modal(cx);
                                    });
                                    cx.stop_propagation();
                                }
                            })
                            .child(
                                svg()
                                    .data(ICON_SPEAKERS)
                                    .w(rem(18.))
                                    .h(rem(18.))
                                    .text_color(rgba(lerp_rgb(
                                        t.text_muted,
                                        t.text_primary,
                                        merge_hov,
                                    ))),
                            ),
                    )
                })
                // 1. Copy (square SVG button)
                .child(
                    div()
                        .id("tr-sel-copy-btn")
                        .w(rem(32.))
                        .h(rem(32.))
                        .rounded(rem(9.))
                        .bg(rgba(with_alpha(t.bg_hover, copy_hov)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_hover({
                            let root = root.clone();
                            move |hovered, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.animate_fade(
                                        "tr-sel-copy",
                                        if *hovered { 1.0 } else { 0.0 },
                                        cx,
                                    );
                                });
                            }
                        })
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| r.copy_selected_segments(cx));
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            svg()
                                .data(ICON_COPY)
                                .w(rem(17.))
                                .h(rem(17.))
                                .text_color(rgba(lerp_rgb(
                                    t.text_muted,
                                    t.text_primary,
                                    copy_hov,
                                ))),
                        ),
                )
                // 2. Delete (square SVG button, identical hover bg to other buttons)
                .child(
                    div()
                        .id("tr-sel-del-btn")
                        .w(rem(32.))
                        .h(rem(32.))
                        .rounded(rem(9.))
                        .bg(rgba(with_alpha(t.bg_hover, del_hov)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_hover({
                            let root = root.clone();
                            move |hovered, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.animate_fade(
                                        "tr-sel-del",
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
                                    r.open_delete_selected_segments_modal(cx)
                                });
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            svg()
                                .data(ICON_TRASH)
                                .w(rem(17.))
                                .h(rem(17.))
                                .text_color(rgba(lerp_rgb(t.text_muted, t.error, del_hov))),
                        ),
                )
                // 3. Clear selection (square SVG button)
                .child(
                    div()
                        .id("tr-sel-clear-btn")
                        .w(rem(32.))
                        .h(rem(32.))
                        .rounded(rem(9.))
                        .bg(rgba(with_alpha(t.bg_hover, clr_hov)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_hover({
                            let root = root.clone();
                            move |hovered, _, cx| {
                                let _ = root.update(cx, |r, cx| {
                                    r.animate_fade(
                                        "tr-sel-clear",
                                        if *hovered { 1.0 } else { 0.0 },
                                        cx,
                                    );
                                });
                            }
                        })
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| r.clear_selected_segments(cx));
                                cx.stop_propagation();
                            }
                        })
                        .child(
                            svg()
                                .data(ICON_CLOSE_SM)
                                .w(rem(17.))
                                .h(rem(17.))
                                .text_color(rgba(lerp_rgb(
                                    t.text_muted,
                                    t.text_primary,
                                    clr_hov,
                                ))),
                        ),
                ),
        )
        .into_any_element()
}

/// Floating "Jump to top" / "Jump to bottom" pill that fades in when scrolling up or down
/// inside a long transcript.
pub fn render_transcript_jump_pill(
    t: &Theme,
    root: WeakEntity<RootView>,
    to_top: bool,
    progress: f32,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let p = progress.clamp(0.0, 1.0);
    let hov = fades.get("tr-jump-hov").copied().unwrap_or(0.0);
    let bg = lerp_rgb(t.bg_elevated, t.bg_canvas, hov);
    let root_h = root.clone();
    let root_c = root.clone();

    div()
        .absolute()
        .left_0()
        .right_0()
        .when(to_top, |el| el.top(rem(14.0 - 8.0 * (1.0 - p))))
        .when(!to_top, |el| el.bottom(rem(18.0 - 8.0 * (1.0 - p))))
        .flex()
        .flex_row()
        .justify_center()
        .opacity(p)
        .child(
            div()
                .id("transcript-jump-pill")
                .h(rem(28.))
                .px(rem(9.))
                .rounded(rem(10.))
                .bg(rgba(bg))
                .border_1()
                .border_color(rgba(t.border_color))
                .shadow(vec![gpui::BoxShadow {
                    color: rgba(with_alpha(
                        0x000000ff,
                        if t.is_dark() { 0.10 } else { 0.035 },
                    ))
                    .into(),
                    offset: gpui::Point {
                        x: px(0.),
                        y: px(1.),
                    },
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                }])
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(5.))
                .on_hover(move |hovered, _, cx| {
                    let _ = root_h.update(cx, |r, cx| {
                        r.animate_fade("tr-jump-hov", if *hovered { 1.0 } else { 0.0 }, cx);
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    let _ = root_c.update(cx, |r, cx| {
                        if to_top {
                            r.jump_transcript_to_top(cx);
                        } else {
                            r.jump_transcript_to_bottom(cx);
                        }
                    });
                    cx.stop_propagation();
                })
                .child(
                    svg()
                        .data(if to_top {
                            JUMP_ARROW_UP_SVG
                        } else {
                            JUMP_ARROW_DOWN_SVG
                        })
                        .w(rem(14.))
                        .h(rem(14.))
                        .flex_shrink_0()
                        .text_color(rgba(t.text_primary)),
                )
                .child(
                    div()
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::NORMAL)
                        .text_size(rem(12.))
                        .whitespace_nowrap()
                        .text_color(rgba(t.text_primary))
                        .child(if to_top {
                            "Jump to top"
                        } else {
                            "Jump to bottom"
                        }),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_segment(id: i64, start_ms: i64, channel: SpeakerChannel, text: &str) -> TranscriptSegment {
        TranscriptSegment {
            id,
            meeting_id: 1,
            channel,
            speaker_id: None,
            speaker_label: String::new(),
            speaker_color: None,
            start_ms,
            text: text.to_string(),
        }
    }

    #[test]
    fn transcript_layout_cache_warm_hits_and_invalidation_tiers() {
        let mut segments = vec![
            sample_segment(1, 0, SpeakerChannel::Mic, "Hello team, let's discuss the roadmap."),
            sample_segment(2, 15_000, SpeakerChannel::Desktop, "Sounds good! Shipping virtualized lists."),
            sample_segment(3, 35_000, SpeakerChannel::Mic, "Let's benchmark 5000 segments next."),
            sample_segment(4, 70_000, SpeakerChannel::Desktop, "Roadmap looks solid."),
        ];
        let mut cache = TranscriptLayoutCache::new();
        let mut heights = TranscriptRowHeights::new();

        // 1) Cold build with empty search query: tier1 + tier2 build, lowered_texts stays lazy (empty).
        cache.ensure_fresh(&segments, 1, "", 610.0, &mut heights);
        assert_eq!(cache.tier1_rebuilds, 1);
        assert_eq!(cache.lowered_rebuilds, 0);
        assert_eq!(cache.tier2_rebuilds, 1);
        assert!(cache.lowered_texts.is_empty());
        assert_eq!(cache.rows.len(), 4);
        // Timestamps at 0ms, 35_000ms, 70_000ms (15_000ms is < 30s after 0ms).
        assert_eq!(cache.ts_marks.len(), 3);
        assert_eq!(cache.ts_marks[0].seg_idx, 0);
        assert_eq!(cache.ts_marks[1].seg_idx, 2);
        assert_eq!(cache.ts_marks[2].seg_idx, 3);

        // 2) Warm hit on repeated frames (hover/scroll): zero rebuilds in either tier.
        cache.ensure_fresh(&segments, 1, "", 610.0, &mut heights);
        cache.ensure_fresh(&segments, 1, "", 610.1, &mut heights); // same 0.5-rem bucket
        assert_eq!(cache.tier1_rebuilds, 1);
        assert_eq!(cache.lowered_rebuilds, 0);
        assert_eq!(cache.tier2_rebuilds, 1);

        // 3) Search query activates lazy lowered_texts ONCE and rebuilds tier2 only.
        cache.ensure_fresh(&segments, 1, "ROADMAP", 610.0, &mut heights);
        assert_eq!(cache.tier1_rebuilds, 1);
        assert_eq!(cache.lowered_rebuilds, 1);
        assert_eq!(cache.tier2_rebuilds, 2);
        assert_eq!(cache.rows.len(), 2);
        assert_eq!(cache.rows[0].seg_idx, 0);
        assert_eq!(cache.rows[1].seg_idx, 3);

        // Refining search query reuses lowered_texts and only rebuilds tier2.
        cache.ensure_fresh(&segments, 1, "benchmark", 610.0, &mut heights);
        assert_eq!(cache.tier1_rebuilds, 1);
        assert_eq!(cache.lowered_rebuilds, 1);
        assert_eq!(cache.tier2_rebuilds, 3);
        assert_eq!(cache.rows.len(), 1);
        assert_eq!(cache.rows[0].seg_idx, 2);

        // Clearing search returns to all rows without rebuilding tier1 or lowered_texts.
        cache.ensure_fresh(&segments, 1, "", 610.0, &mut heights);
        assert_eq!(cache.tier1_rebuilds, 1);
        assert_eq!(cache.lowered_rebuilds, 1);
        assert_eq!(cache.tier2_rebuilds, 4);
        assert_eq!(cache.rows.len(), 4);

        // 4) Paint-canvas measured height insertion bumps heights gen -> tier2 rebuild only.
        let before_total = cache.total_list_h;
        assert!(heights.insert(2, 95.0));
        cache.ensure_fresh(&segments, 1, "", 610.0, &mut heights);
        assert_eq!(cache.tier1_rebuilds, 1);
        assert_eq!(cache.tier2_rebuilds, 5);
        assert!((cache.total_list_h - before_total).abs() > 1.0);
        assert!((cache.rows[1].height_rem - 95.0).abs() < 1e-3);

        // Inserting nearly identical height (<= 0.5 rem diff) does NOT invalidate tier2.
        assert!(!heights.insert(2, 95.2));
        cache.ensure_fresh(&segments, 1, "", 610.0, &mut heights);
        assert_eq!(cache.tier2_rebuilds, 5);

        // 5) Resize (col_w_rem bucket change) clears measured heights, rebuilds tier1 + tier2,
        //    and preserves lowered_texts.
        cache.ensure_fresh(&segments, 1, "", 420.0, &mut heights);
        assert!(heights.heights.is_empty());
        assert_eq!(cache.tier1_rebuilds, 2);
        assert_eq!(cache.lowered_rebuilds, 1);
        assert_eq!(cache.tier2_rebuilds, 6);

        // 6) Segment mutation (segments_gen bump) rebuilds tier1 + tier2 and clears lowered_texts
        //    until search is used again.
        segments.push(sample_segment(5, 105_000, SpeakerChannel::Mic, "Added live segment."));
        cache.ensure_fresh(&segments, 2, "", 420.0, &mut heights);
        assert_eq!(cache.tier1_rebuilds, 3);
        assert_eq!(cache.lowered_rebuilds, 1);
        assert!(cache.lowered_texts.is_empty());
        assert_eq!(cache.tier2_rebuilds, 7);
        assert_eq!(cache.rows.len(), 5);
        assert_eq!(cache.ts_marks.len(), 4);

        // Searching after mutation lazily repopulates lowered_texts.
        cache.ensure_fresh(&segments, 2, "live", 420.0, &mut heights);
        assert_eq!(cache.lowered_rebuilds, 2);
        assert_eq!(cache.rows.len(), 1);
        assert_eq!(cache.rows[0].seg_idx, 4);
    }

    #[test]
    fn compute_sticky_timestamp_binary_search_matches_linear_reference() {
        fn linear_reference(
            marks: &[TranscriptTsMark],
            scroll_y: f32,
            scale: f32,
        ) -> Option<(usize, String, bool, f32)> {
            const PIN_REST_REM: f32 = 11.0;
            const TS_PUSH_DIST: f32 = 30.0;
            let mut active: Option<(usize, &TranscriptTsMark)> = None;
            for (pos, m) in marks.iter().enumerate() {
                let ts_rel_y = (m.content_y_rem * scale - scroll_y) / scale + PIN_REST_REM;
                if ts_rel_y <= PIN_REST_REM {
                    active = Some((pos, m));
                } else {
                    break;
                }
            }
            active.map(|(pos, m)| {
                let pin_y = if let Some(next) = marks.get(pos + 1) {
                    let next_ts_y = (next.content_y_rem * scale - scroll_y) / scale + PIN_REST_REM;
                    (next_ts_y - TS_PUSH_DIST).min(PIN_REST_REM)
                } else {
                    PIN_REST_REM
                };
                (m.seg_idx, m.label.clone(), m.is_mic, pin_y)
            })
        }

        assert_eq!(compute_sticky_timestamp_from_marks(&[], 0.0, 1.0), None);

        let marks = vec![
            TranscriptTsMark { seg_idx: 0, content_y_rem: 40.0, label: "00:00".into(), is_mic: true },
            TranscriptTsMark { seg_idx: 4, content_y_rem: 120.0, label: "00:45".into(), is_mic: false },
            TranscriptTsMark { seg_idx: 8, content_y_rem: 220.0, label: "01:30".into(), is_mic: true },
            TranscriptTsMark { seg_idx: 12, content_y_rem: 360.0, label: "02:15".into(), is_mic: false },
        ];

        for scale in [0.75_f32, 1.0, 1.25, 1.5, 2.0] {
            for scroll_y in [
                0.0_f32, 39.0, 40.0, 40.0 * scale, 110.0 * scale, 140.0 * scale,
                195.0 * scale, 200.0 * scale, 220.0 * scale, 345.0 * scale, 500.0 * scale,
            ] {
                let actual = compute_sticky_timestamp_from_marks(&marks, scroll_y, scale);
                let expected = linear_reference(&marks, scroll_y, scale);
                match (actual, expected) {
                    (None, None) => {}
                    (Some((ai, al, am, ay)), Some((ei, el, em, ey))) => {
                        assert_eq!((ai, al, am), (ei, el, em), "meta mismatch at scroll_y={scroll_y}, scale={scale}");
                        assert!(
                            (ay - ey).abs() < 1e-4,
                            "pin_y mismatch at scroll_y={scroll_y}, scale={scale}: actual={ay}, expected={ey}"
                        );
                    }
                    (a, e) => panic!("mismatch at scroll_y={scroll_y}, scale={scale}: actual={a:?}, expected={e:?}"),
                }
            }
        }
    }

    #[test]
    fn effective_transcript_col_w_rem_adapts_to_narrow_viewports_and_200_scale() {
        // Wide window at 100% scale caps cleanly at max_col_w_rem (610)
        assert_eq!(effective_transcript_col_w_rem(900.0, 1200.0, 1.0, 610.0), 610.0);
        // 200% scale on 1200px scroll container: 1200/2 - 112 = 488 rem (< 610)
        assert_eq!(effective_transcript_col_w_rem(1200.0, 1200.0, 2.0, 610.0), 488.0);
        // 200% scale on narrow 760px window: 760/2 - 112 = 268 rem
        assert_eq!(effective_transcript_col_w_rem(760.0, 760.0, 2.0, 610.0), 268.0);
        // First-frame fallback when scroll_w_px == 0 uses viewport_w_px
        assert_eq!(effective_transcript_col_w_rem(0.0, 760.0, 2.0, 610.0), 268.0);
        // Ultra-narrow viewport clamps to minimum safe column width (160 rem)
        assert_eq!(effective_transcript_col_w_rem(400.0, 400.0, 2.0, 610.0), 160.0);
    }
}
