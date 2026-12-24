//! Reusable compact tooltip with delayed fade-in opacity (ported identically from Peeklet).
//! Automatically centers horizontally, clamps inside window edges, and flips above when near bottom.

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, FontWeight, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Position, Size, Style, Window, deferred,
    div, point, prelude::*, px, rgba, svg,
};

use crate::theme::{Theme, rem};

const EDGE_MARGIN: f32 = 6.0;
const ANCHOR_GAP: f32 = 6.0;

pub fn render_anchored_tooltip(
    label: &'static str,
    shortcut: Option<&'static str>,
    progress: f32,
    t: &Theme,
) -> AnyElement {
    let bg = if t.is_dark() { t.bg_hover } else { t.bg_elevated };
    let pill = div()
        .opacity(progress.clamp(0.0, 1.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(6.))
        .px(rem(10.))
        .py(rem(4.5))
        .rounded(rem(8.))
        .bg(rgba(bg))
        .border_1()
        .border_color(rgba(crate::theme::with_alpha(t.border_color, 0.85)))
        .shadow(vec![gpui::BoxShadow {
            color: rgba(crate::theme::with_alpha(
                0x000000ff,
                if t.is_dark() { 0.14 } else { 0.05 },
            ))
            .into(),
            offset: gpui::Point {
                x: px(0.),
                y: px(1.),
            },
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }])
        .font_family(crate::theme::FONT_UI)
        .font_weight(FontWeight::MEDIUM)
        .text_size(rem(12.5))
        .line_height(rem(16.))
        .text_color(rgba(t.text_primary))
        .whitespace_nowrap()
        .child(label)
        .when_some(shortcut, |el, key| {
            el.child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(rem(12.))
                    .text_color(rgba(t.text_muted))
                    .child(key),
            )
        })
        .into_any_element();

    deferred(AdaptiveTooltip { pill })
        .with_priority(1100)
        .into_any_element()
}

/// Compact two-line tooltip with a centered secondary badge line (`icon + text`) below the primary label.
pub fn render_anchored_tooltip_with_badge(
    label: &str,
    badge_icon: &'static [u8],
    badge_label: &'static str,
    badge_icon_color: u32,
    progress: f32,
    t: &Theme,
) -> AnyElement {
    let bg = if t.is_dark() { t.bg_hover } else { t.bg_elevated };
    let pill = div()
        .opacity(progress.clamp(0.0, 1.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(rem(2.))
        .px(rem(10.))
        .py(rem(5.))
        .rounded(rem(8.))
        .bg(rgba(bg))
        .border_1()
        .border_color(rgba(crate::theme::with_alpha(t.border_color, 0.85)))
        .shadow(vec![gpui::BoxShadow {
            color: rgba(crate::theme::with_alpha(
                0x000000ff,
                if t.is_dark() { 0.14 } else { 0.05 },
            ))
            .into(),
            offset: gpui::Point {
                x: px(0.),
                y: px(1.),
            },
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }])
        .child(
            div()
                .font_family(crate::theme::FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_size(rem(12.5))
                .line_height(rem(16.))
                .text_color(rgba(t.text_primary))
                .whitespace_nowrap()
                .child(label.to_string()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(rem(4.))
                .child(
                    svg()
                        .data(badge_icon)
                        .mt(px(1.))
                        .w(rem(10.))
                        .h(rem(10.))
                        .flex_shrink_0()
                        .text_color(rgba(badge_icon_color)),
                )
                .child(
                    div()
                        .font_family(crate::theme::FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(11.5))
                        .line_height(rem(14.))
                        .text_color(rgba(t.text_secondary))
                        .whitespace_nowrap()
                        .child(badge_label),
                ),
        )
        .into_any_element();

    deferred(AdaptiveTooltip { pill })
        .with_priority(1100)
        .into_any_element()
}

struct AdaptiveTooltip {
    pill: AnyElement,
}

impl IntoElement for AdaptiveTooltip {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for AdaptiveTooltip {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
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
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.position = Position::Absolute;
        style.inset = gpui::Edges::all(px(0.).into());
        let layout_id = window.request_layout(style, [], cx);
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let pill_size = self.pill.layout_as_root(
            Size::new(AvailableSpace::MinContent, AvailableSpace::MinContent),
            window,
            cx,
        );
        let viewport = window.viewport_size();
        let margin = px(EDGE_MARGIN);
        let gap = px(ANCHOR_GAP);

        let ideal_x = bounds.origin.x + (bounds.size.width - pill_size.width) * 0.5;
        let max_x = (viewport.width - pill_size.width - margin).max(margin);
        let x = ideal_x.clamp(margin, max_x);

        let below_y = bounds.origin.y + bounds.size.height + gap;
        let y = if below_y + pill_size.height + margin > viewport.height {
            (bounds.origin.y - pill_size.height - gap).max(margin)
        } else {
            below_y
        };

        self.pill.prepaint_at(point(x, y), window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.pill.paint(window, cx);
    }
}
