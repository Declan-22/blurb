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
pub mod overlay_manager;
pub mod pages;
pub mod root;
pub mod settings_modal;
pub mod sidebar;
pub mod smooth_scroll;
pub mod speakers_page;
pub mod text_field;
pub mod tooltip;
pub mod transcript_card;
pub mod tray_menu;

pub use root::RootView;

use gpui::{
    AnyElement, App, Bounds, Element, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Pixels, Window, canvas, div, fill, point, prelude::*, px, rgba, size as gpui_size,
};
use crate::theme::rem;

/// Wraps a floating dropdown/popover element in `window.paint_layer(bounds, ...)` so its
/// background quad is guaranteed a higher GPUI `LayerId` than any text lines painted beneath it.
pub fn paint_in_layer(child: impl IntoElement) -> AnyElement {
    PaintLayerElement {
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct PaintLayerElement {
    child: AnyElement,
}

impl IntoElement for PaintLayerElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for PaintLayerElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let full_window = Bounds::new(point(px(0.), px(0.)), window.viewport_size());
        window.paint_layer(full_window, |window| {
            self.child.paint(window, cx);
        });
    }
}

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
