pub mod actions;
pub mod calendar_ui;
pub mod chrome;
pub mod context_menu;
pub mod dropdown;
pub mod event_popover;
pub mod math_render;
pub mod menu;
pub mod modals;
pub mod note_editor;
pub mod pages;
pub mod root;
pub mod settings_modal;
pub mod sidebar;
pub mod speakers_page;
pub mod tooltip;
pub mod transcript_card;

pub use root::RootView;

use gpui::{AnyElement, Bounds, canvas, div, fill, point, prelude::*, px, rgba, size as gpui_size};
use crate::theme::rem;

/// Crisp 1px horizontal dashed divider (`8px` dash, `5px` gap) used across modals,
/// dropdowns, context menus, and card sections.
pub fn render_dashed_divider(color: u32, inset_x: f32, margin_y: f32) -> AnyElement {
    div()
        .w_full()
        .when(inset_x > 0.0, |el| el.px(rem(inset_x)))
        .when(margin_y > 0.0, |el| el.my(rem(margin_y)))
        .h(px(1.))
        .flex_shrink_0()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let y = bounds.origin.y.as_f32();
                    let start_x = bounds.origin.x.as_f32();
                    let end_x = start_x + bounds.size.width.as_f32();
                    let dash = 8.0_f32;
                    let step = 13.0_f32;
                    let mut x = start_x;
                    while x < end_x {
                        let w = dash.min(end_x - x);
                        window.paint_quad(fill(
                            Bounds {
                                origin: point(px(x), px(y)),
                                size: gpui_size(px(w), px(1.0)),
                            },
                            rgba(color),
                        ));
                        x += step;
                    }
                },
            )
            .w_full()
            .h(px(1.)),
        )
        .into_any_element()
}
