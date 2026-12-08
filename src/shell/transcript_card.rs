//! Floating bottom transcript card (Desktop audio on left, Mic on right)
//! that smoothly morphs into a compact bottom pill:
//!   [ Waveform button (tooltip: "Show Transcript") ] [ Play / Stop button ]
//!
//! Includes:
//! - Draggable top edge to resize card height vertically
//! - Animated two-stage inline search box (border fade -> slide right, X to clear) + match highlighting
//! - Interactive hoverable/draggable scrollbar & top scroll gradient fade-out
//! - Fade-in Audio Device & Transcription Model pickers
//! - Delayed fade-in tooltips on every control button

use std::collections::HashMap;
use std::ops::Range;

use gpui::{
    AnyElement, FontWeight, HighlightStyle, MouseButton, ScrollHandle, StyledText, WeakEntity,
    deferred, div, prelude::*, px, rgba, svg,
};

use super::dropdown::{ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::root::RootView;
use super::tooltip::render_anchored_tooltip;
use crate::icons::{
    ICON_CHECK, ICON_COPY, ICON_MINIMIZE, ICON_PLAY, ICON_SEARCH, ICON_SLIDERS, ICON_STOP,
    ICON_WAVEFORM,
};
use crate::models::{PARAKEET_V3_ID, is_model_downloaded};
use crate::persist::{SpeakerChannel, TranscriptSegment};
use crate::theme::{FONT_UI, Theme, WEIGHT_MEDIUM, lerp_rgb, rem, with_alpha};

const PILL_W: f32 = 96.0;
const PILL_H: f32 = 42.0;
const CARD_W: f32 = 500.0;

const CHEVRON_UP_DOWN_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.6" d="m6 9l6 6l6-6" />
</svg>"#;

const ICON_CLOSE_SM: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.6" d="m18 6l-6 6m0 0l-6 6m6-6l6 6m-6-6L6 6" />
</svg>"#;

#[allow(clippy::too_many_arguments)]
pub fn render_transcript_overlay(
    t: &Theme,
    root: WeakEntity<RootView>,
    segments: &[TranscriptSegment],
    progress: f32,
    card_height: f32,
    is_recording: bool,
    audio_level: f32,
    status_text: Option<&str>,
    scroll_handle: &ScrollHandle,
    scrollbar_dragging: bool,
    audio_settings_open: bool,
    model_picker_open: bool,
    popover_progress: f32,
    selected_asr: &str,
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
) -> AnyElement {
    let p = progress.clamp(0.0, 1.0);
    let eased = p * p * (3.0 - 2.0 * p);

    let width = PILL_W + (CARD_W - PILL_W) * eased;
    let height = PILL_H + (card_height - PILL_H) * eased;
    let bottom = 20.0 - 2.0 * eased;

    let pill_opacity = (1.0 - p / 0.32).clamp(0.0, 1.0);
    let card_opacity = ((p - 0.22) / 0.78).clamp(0.0, 1.0);

    let show_tt = |id: &str| tooltip_display == Some(id) && tooltip_progress > 0.005;

    let t_copy = *t;
    let query_lower = search_query.to_ascii_lowercase();
    let filtered: Vec<&TranscriptSegment> = segments
        .iter()
        .filter(|s| {
            query_lower.is_empty() || s.text.to_ascii_lowercase().contains(&query_lower)
        })
        .collect();

    let mic_bubble_bg = if t.is_dark() {
        with_alpha(t.accent, 0.24)
    } else {
        with_alpha(t.accent, 0.30)
    };

    div()
        .id("transcript-morph-anchor")
        .absolute()
        .bottom(rem(bottom))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            div()
                .id("transcript-morph-shell")
                .relative()
                .w(rem(width))
                .h(rem(height))
                .rounded(rem(14.))
                .bg(rgba(t.bg_elevated))
                .border_1()
                .border_color(rgba(t.border_color))
                .shadow(vec![if p > 0.35 {
                    t.shadow_lg()
                } else {
                    t.shadow_md()
                }])
                .when(p > 0.02, |el| el.overflow_hidden())
                .on_mouse_down(MouseButton::Left, {
                    let root = root.clone();
                    move |_, _, cx| {
                        let _ = root.update(cx, |r, cx| {
                            r.close_transcript_popovers(cx);
                        });
                        cx.stop_propagation();
                    }
                })
                // Minimized pill contents
                .when(pill_opacity > 0.01, |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .opacity(pill_opacity)
                            .p(rem(4.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap(rem(4.))
                            .child(
                                div()
                                    .id("pill-waveform-btn")
                                    .relative()
                                    .h(rem(32.))
                                    .px(rem(12.))
                                    .rounded(rem(10.))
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
                                                        Some("pill-waveform"),
                                                        cx,
                                                    );
                                                } else {
                                                    r.clear_toolbar_tooltip_hover(
                                                        "pill-waveform",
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
                                                r.dismiss_toolbar_tooltip("pill-waveform", cx);
                                                r.toggle_transcript(cx);
                                            });
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child(if is_recording {
                                        render_live_waveform(audio_level, t.success)
                                    } else {
                                        svg()
                                            .data(ICON_WAVEFORM)
                                            .w(rem(18.))
                                            .h(rem(18.))
                                            .text_color(rgba(t.text_primary))
                                            .into_any_element()
                                    })
                                    .when(p < 0.05 && show_tt("pill-waveform"), |el| {
                                        el.child(render_anchored_tooltip(
                                            "Show Transcript",
                                            None,
                                            tooltip_progress,
                                            t,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(1.))
                                    .h(rem(16.))
                                    .bg(rgba(t.border_color)),
                            )
                            .child(
                                div()
                                    .id("pill-play-stop-btn")
                                    .relative()
                                    .w(rem(32.))
                                    .h(rem(32.))
                                    .rounded(rem(10.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(rgba(if is_recording {
                                        with_alpha(t.error, 0.16)
                                    } else {
                                        0x00000000
                                    }))
                                    .hover(|s| {
                                        s.bg(rgba(if is_recording {
                                            with_alpha(t.error, 0.26)
                                        } else {
                                            t.bg_hover
                                        }))
                                    })
                                    .on_hover({
                                        let root = root.clone();
                                        move |hovered, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                if *hovered {
                                                    r.set_toolbar_tooltip_hover(
                                                        Some("pill-play-stop"),
                                                        cx,
                                                    );
                                                } else {
                                                    r.clear_toolbar_tooltip_hover(
                                                        "pill-play-stop",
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
                                                r.dismiss_toolbar_tooltip("pill-play-stop", cx);
                                                r.toggle_recording(cx);
                                            });
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child(
                                        svg()
                                            .data(if is_recording { ICON_STOP } else { ICON_PLAY })
                                            .w(rem(14.))
                                            .h(rem(14.))
                                            .text_color(rgba(if is_recording {
                                                t.error
                                            } else {
                                                t.text_primary
                                            })),
                                    )
                                    .when(p < 0.05 && show_tt("pill-play-stop"), |el| {
                                        el.child(render_anchored_tooltip(
                                            if is_recording {
                                                "Stop Transcription"
                                            } else {
                                                "Start Transcription"
                                            },
                                            None,
                                            tooltip_progress,
                                            t,
                                        ))
                                    }),
                            ),
                    )
                })
                // Expanded transcript card contents
                .when(card_opacity > 0.01, |el| {
                    // Two-stage search box animation:
                    // Stage 1 (0.0 -> 0.25): border fades in
                    // Stage 2 (0.18 -> 1.0): box slides smoothly right with bg_elevated
                    let sp = search_progress.clamp(0.0, 1.0);
                    let border_alpha = (sp / 0.25).clamp(0.0, 1.0);
                    let slide_raw = ((sp - 0.18) / 0.82).clamp(0.0, 1.0);
                    let slide = slide_raw * slide_raw * (3.0 - 2.0 * slide_raw);
                    let search_box_w = 26.0 + 190.0 * slide;
                    let show_close_icon = search_open || sp > 0.18;

                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .opacity(card_opacity)
                            .flex()
                            .flex_col()
                            // Card header: animated expanding Search box + Minimize button
                            .child(
                                div()
                                    .p(rem(6.))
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
                                            .border_color(rgba(with_alpha(
                                                t.border_color,
                                                border_alpha,
                                            )))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .when(slide > 0.01, |box_el| {
                                                box_el.cursor_text().on_mouse_down(
                                                    MouseButton::Left,
                                                    {
                                                        let root = root.clone();
                                                        move |_, _, cx| {
                                                            let _ = root.update(cx, |r, cx| {
                                                                r.focus_transcript_search(cx)
                                                            });
                                                            cx.stop_propagation();
                                                        }
                                                    },
                                                )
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
                                                                    r.clear_toolbar_tooltip_hover(
                                                                        "tr-search",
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
                                                                    "tr-search",
                                                                    cx,
                                                                );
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
                                            .flex_1()
                                            .min_h(px(0.))
                                            .overflow_y_scroll()
                                            .pl(rem(14.))
                                            .pr(rem(14.))
                                            .py(rem(4.))
                                            .flex()
                                            .flex_col()
                                            .gap(rem(7.))
                                            .when(filtered.is_empty(), |el| {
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
                                            })
                                            .children(filtered.into_iter().map(|seg| {
                                                let is_mic = seg.channel == SpeakerChannel::Mic;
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

                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .flex_row()
                                                    .when(is_mic, |el| el.justify_end())
                                                    .when(!is_mic, |el| el.justify_start())
                                                    .child(
                                                        div()
                                                            .max_w(rem(385.))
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
                                                            .text_color(rgba(t_copy.text_primary))
                                                            .child(bubble_content),
                                                    )
                                            })),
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
                            // Card footer
                            .child(
                                div()
                                    .h(rem(42.))
                                    .px(rem(12.))
                                    .flex_shrink_0()
                                    .border_t_1()
                                    .border_color(rgba(t.border_color))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .id("transcript-record-toggle")
                                            .relative()
                                            .px(rem(8.))
                                            .py(rem(5.))
                                            .rounded(rem(8.))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(7.))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                            .on_hover({
                                                let root = root.clone();
                                                move |hovered, _, cx| {
                                                    let _ = root.update(cx, |r, cx| {
                                                        if *hovered {
                                                            r.set_toolbar_tooltip_hover(
                                                                Some("tr-record"),
                                                                cx,
                                                            );
                                                        } else {
                                                            r.clear_toolbar_tooltip_hover(
                                                                "tr-record",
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
                                                        r.dismiss_toolbar_tooltip("tr-record", cx);
                                                        r.toggle_recording(cx);
                                                    });
                                                    cx.stop_propagation();
                                                }
                                            })
                                            .child(if is_recording {
                                                render_live_waveform(audio_level, t.success)
                                            } else {
                                                svg()
                                                    .data(ICON_WAVEFORM)
                                                    .w(rem(16.))
                                                    .h(rem(16.))
                                                    .text_color(rgba(t.text_secondary))
                                                    .into_any_element()
                                            })
                                            .child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_size(rem(12.5))
                                                    .text_color(rgba(if is_recording {
                                                        t.error
                                                    } else {
                                                        t.success
                                                    }))
                                                    .child(if is_recording {
                                                        "Stop"
                                                    } else {
                                                        "Resume"
                                                    }),
                                            )
                                            .when(show_tt("tr-record"), |tt_el| {
                                                tt_el.child(render_anchored_tooltip(
                                                    if is_recording {
                                                        "Stop Transcription"
                                                    } else {
                                                        "Start Transcription"
                                                    },
                                                    None,
                                                    tooltip_progress,
                                                    t,
                                                ))
                                            }),
                                    )
                                    .when_some(status_text, |el, st| {
                                        el.child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.))
                                                .px(rem(8.))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .font_family(FONT_UI)
                                                .text_size(rem(11.5))
                                                .text_color(rgba(t.text_muted))
                                                .child(st.to_string()),
                                        )
                                    })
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
                                        let model_short_label = match selected_asr {
                                            "moonshine-base" => "Moonshine Base",
                                            "whisper-base-en" => "Whisper base.en",
                                            _ => "Parakeet v3",
                                        };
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
                                                            .w(rem(24.))
                                                            .h(rem(24.))
                                                            .rounded(rem(7.))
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
                                                            popover_progress,
                                                            audio_inputs,
                                                            audio_outputs,
                                                            selected_input,
                                                            selected_output,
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
                                                            .h(rem(24.))
                                                            .px(rem(7.))
                                                            .rounded(rem(7.))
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
                                                        ))
                                                    }),
                                            )
                                    }),
                            ),
                    )
                })
                // Vertical top-edge resize handle when expanded
                .when(p > 0.95, |el| {
                    let root_rs = root.clone();
                    el.child(
                        div()
                            .id("transcript-top-resize-handle")
                            .absolute()
                            .top_0()
                            .left(rem(10.))
                            .right(rem(10.))
                            .h(rem(6.))
                            .cursor_ns_resize()
                            .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                                let _ = root_rs.update(cx, |r, cx| {
                                    r.begin_transcript_resize_drag(ev.position.y.as_f32(), cx);
                                });
                                cx.stop_propagation();
                            }),
                    )
                }),
        )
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

/// 4-bar live audio level indicator used while recording is active.
fn render_live_waveform(level: f32, color: u32) -> AnyElement {
    let lvl = level.clamp(0.0, 1.0);
    let weights = [0.55_f32, 1.0, 0.82, 0.45];
    div()
        .w(rem(18.))
        .h(rem(16.))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(rem(2.))
        .children(weights.into_iter().map(|w| {
            let h = 4.0 + (11.0 * (lvl * w).clamp(0.08, 1.0));
            div()
                .w(rem(2.2))
                .h(rem(h))
                .rounded(rem(99.))
                .bg(rgba(color))
        }))
        .into_any_element()
}

fn render_audio_settings_popover(
    t: &Theme,
    root: WeakEntity<RootView>,
    progress: f32,
    inputs: &[String],
    outputs: &[String],
    selected_input: Option<&str>,
    selected_output: Option<&str>,
) -> AnyElement {
    let t_copy = *t;
    let opacity = progress.clamp(0.0, 1.0);

    let mut panel = div()
        .id("audio-settings-popover")
        .occlude()
        .absolute()
        .bottom(rem(32.))
        .right_0()
        .w(rem(248.))
        .max_h(rem(280.))
        .overflow_y_scroll()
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
                .child("Input (Microphone)"),
        )
        .child(render_device_row(
            "audio-in-default",
            "System Default",
            selected_input.is_none(),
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
                &t_copy,
                move |cx| {
                    let _ = root.update(cx, |r, cx| {
                        r.set_input_device(Some(name_owned.clone()), cx)
                    });
                },
            )
        }))
        .child(
            div()
                .my(rem(4.))
                .w_full()
                .h(px(1.))
                .bg(rgba(t.border_color)),
        )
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
                &t_copy,
                move |cx| {
                    let _ = root.update(cx, |r, cx| {
                        r.set_output_device(Some(name_owned.clone()), cx)
                    });
                },
            )
        }));

    if inputs.is_empty() && outputs.is_empty() {
        panel = panel.child(
            div()
                .px(rem(6.))
                .py(rem(4.))
                .font_family(FONT_UI)
                .text_size(rem(12.))
                .text_color(rgba(t.text_muted))
                .child("No audio devices detected"),
        );
    }

    deferred(panel).with_priority(1070).into_any_element()
}

fn render_model_picker_popover(
    t: &Theme,
    root: WeakEntity<RootView>,
    progress: f32,
    selected_asr: &str,
) -> AnyElement {
    let t_copy = *t;
    let opacity = progress.clamp(0.0, 1.0);
    let parakeet_ready = is_model_downloaded(PARAKEET_V3_ID);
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
        .children(options.iter().map(|(id, label, badge)| {
            let id_str = *id;
            let is_sel = selected_asr == id_str;
            let root = root.clone();
            div()
                .id(format!("tr-model-opt-{id_str}"))
                .h(rem(ENTRY_HEIGHT))
                .px(rem(6.))
                .rounded(rem(8.))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(t_copy.bg_hover)))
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
        .child(
            div()
                .my(rem(4.))
                .w_full()
                .h(px(1.))
                .bg(rgba(t.border_color)),
        )
        .child(
            div()
                .id("tr-manage-models")
                .h(rem(ENTRY_HEIGHT))
                .px(rem(6.))
                .rounded(rem(8.))
                .cursor_pointer()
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
        .hover(|s| s.bg(rgba(t_copy.bg_hover)))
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
