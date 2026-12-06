//! Floating bottom transcript card (Desktop audio on left, Mic on right)
//! that smoothly morphs into a compact bottom pill:
//!   [ Waveform button (tooltip: "Show Transcript") ] [ Play / Stop button ]

use gpui::{AnyElement, FontWeight, MouseButton, WeakEntity, div, prelude::*, px, rgba, svg};

use super::root::RootView;
use super::tooltip::render_anchored_tooltip;
use crate::icons::{
    ICON_MINIMIZE, ICON_PLAY, ICON_SEARCH, ICON_SLIDERS, ICON_STOP, ICON_WAVEFORM,
};
use crate::persist::{SpeakerChannel, TranscriptSegment};
use crate::theme::{FONT_UI, Theme, rem, with_alpha};

const PILL_W: f32 = 96.0;
const PILL_H: f32 = 42.0;
const CARD_W: f32 = 500.0;
const CARD_H: f32 = 380.0;

#[allow(clippy::too_many_arguments)]
pub fn render_transcript_overlay(
    t: &Theme,
    root: WeakEntity<RootView>,
    segments: &[TranscriptSegment],
    progress: f32,
    is_recording: bool,
    tooltip_display: Option<&'static str>,
    tooltip_progress: f32,
    search_query: &str,
    search_open: bool,
    search_caret_visible: bool,
) -> AnyElement {
    let p = progress.clamp(0.0, 1.0);
    // Smooth cubic ease-in-out curve for size morphing
    let eased = p * p * (3.0 - 2.0 * p);

    let width = PILL_W + (CARD_W - PILL_W) * eased;
    let height = PILL_H + (CARD_H - PILL_H) * eased;
    let bottom = 20.0 - 2.0 * eased;

    let pill_opacity = (1.0 - p / 0.32).clamp(0.0, 1.0);
    let card_opacity = ((p - 0.22) / 0.78).clamp(0.0, 1.0);

    let show_tt =
        p < 0.05 && tooltip_display == Some("pill-waveform") && tooltip_progress > 0.005;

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
                // Only clip while expanded or mid-morph so the minimized tooltip isn't clipped.
                .when(p > 0.02, |el| el.overflow_hidden())
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                // Minimized pill contents (cross-fades out cleanly as card expands)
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
                                    .child(
                                        svg()
                                            .data(ICON_WAVEFORM)
                                            .w(rem(18.))
                                            .h(rem(18.))
                                            .text_color(rgba(if is_recording {
                                                t.success
                                            } else {
                                                t.text_primary
                                            })),
                                    )
                                    .when(show_tt, |el| {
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
                                    .on_mouse_down(MouseButton::Left, {
                                        let root = root.clone();
                                        move |_, _, cx| {
                                            let _ = root.update(cx, |r, cx| r.toggle_recording(cx));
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
                                    ),
                            ),
                    )
                })
                // Expanded transcript card contents (cross-fades in cleanly as card expands)
                .when(card_opacity > 0.01, |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .opacity(card_opacity)
                            .flex()
                            .flex_col()
                            // Card header: symmetric 6px x & y padding; button radius = 14 - 6 = 8px
                            .child(
                                div()
                                    .p(rem(6.))
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(6.))
                                            .child(
                                                div()
                                                    .id("transcript-search-btn")
                                                    .w(rem(26.))
                                                    .h(rem(26.))
                                                    .rounded(rem(8.))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgba(t.bg_hover)))
                                                    .on_mouse_down(MouseButton::Left, {
                                                        let root = root.clone();
                                                        move |_, _, cx| {
                                                            let _ = root.update(cx, |r, cx| {
                                                                r.toggle_transcript_search(cx)
                                                            });
                                                            cx.stop_propagation();
                                                        }
                                                    })
                                                    .child(
                                                        svg()
                                                            .data(ICON_SEARCH)
                                                            .w(rem(14.))
                                                            .h(rem(14.))
                                                            .text_color(rgba(t.text_muted)),
                                                    ),
                                            )
                                            .when(search_open, |el| {
                                                el.child(
                                                    div()
                                                        .px(rem(8.))
                                                        .py(rem(3.))
                                                        .rounded(rem(7.))
                                                        .bg(rgba(t.bg_sunken))
                                                        .border_1()
                                                        .border_color(rgba(t.border_color))
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .font_family(FONT_UI)
                                                        .text_size(rem(12.))
                                                        .text_color(rgba(
                                                            if search_query.is_empty() {
                                                                t.text_muted
                                                            } else {
                                                                t.text_primary
                                                            },
                                                        ))
                                                        .child(if search_query.is_empty() {
                                                            "Type to filter transcript…".to_string()
                                                        } else {
                                                            search_query.to_string()
                                                        })
                                                        .child(
                                                            div()
                                                                .ml(px(1.))
                                                                .w(px(1.))
                                                                .h(rem(13.))
                                                                .bg(rgba(t.text_primary))
                                                                .opacity(if search_caret_visible {
                                                                    1.0
                                                                } else {
                                                                    0.0
                                                                }),
                                                        ),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("transcript-minimize-btn")
                                            .w(rem(26.))
                                            .h(rem(26.))
                                            .rounded(rem(8.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                            .on_mouse_down(MouseButton::Left, {
                                                let root = root.clone();
                                                move |_, _, cx| {
                                                    let _ = root.update(cx, |r, cx| {
                                                        r.toggle_transcript(cx)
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
                                            ),
                                    ),
                            )
                            // Scrollable chat bubbles
                            .child(
                                div()
                                    .id("transcript-scroll")
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_y_scroll()
                                    .px(rem(14.))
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
                                                .child(if segments.is_empty() {
                                                    "Press Play to start local transcription."
                                                } else {
                                                    "No transcript lines match your search."
                                                }),
                                        )
                                    })
                                    .children(filtered.into_iter().map(|seg| {
                                        let is_mic = seg.channel == SpeakerChannel::Mic;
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
                                                    .child(seg.text.clone()),
                                            )
                                    })),
                            )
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
                                            .px(rem(8.))
                                            .py(rem(5.))
                                            .rounded(rem(8.))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(7.))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                            .on_mouse_down(MouseButton::Left, {
                                                let root = root.clone();
                                                move |_, _, cx| {
                                                    let _ = root.update(cx, |r, cx| {
                                                        r.toggle_recording(cx)
                                                    });
                                                    cx.stop_propagation();
                                                }
                                            })
                                            .child(
                                                svg()
                                                    .data(ICON_WAVEFORM)
                                                    .w(rem(16.))
                                                    .h(rem(16.))
                                                    .text_color(rgba(if is_recording {
                                                        t.success
                                                    } else {
                                                        t.text_secondary
                                                    })),
                                            )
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
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(10.))
                                            .child(
                                                svg()
                                                    .data(ICON_SLIDERS)
                                                    .w(rem(14.))
                                                    .h(rem(14.))
                                                    .text_color(rgba(t.text_muted)),
                                            )
                                            .child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .text_size(rem(12.))
                                                    .text_color(rgba(t.text_secondary))
                                                    .child("English"),
                                            ),
                                    ),
                            ),
                    )
                }),
        )
        .into_any_element()
}
