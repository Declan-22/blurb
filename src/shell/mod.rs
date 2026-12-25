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
    AnyElement, App, Bounds, ClickEvent, Div, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, MouseButton, Pixels, Stateful,
    StatefulInteractiveElement, Window, div, point, prelude::*, px, rgba,
};
use crate::theme::rem;

/// Convenience constructor for a clickable shell control with a required GPUI element ID.
///
/// Pairing `.id(...)` with [`ClickableControl::on_clickable`] ensures GPUI tracks
/// press-and-release hitbox containment so pointer presses can be aborted by sliding
/// outside the element before release (WCAG 2.2 SC 2.5.2, Technique G212).
#[allow(dead_code)]
pub fn clickable_control(id: impl Into<ElementId>) -> Stateful<Div> {
    div().id(id)
}

/// Extension trait for discrete left-button shell controls.
///
/// Implemented only for [`StatefulInteractiveElement`] (elements with a unique `.id(...)`)
/// so GPUI tracks press-and-release hitbox containment and aborts activation when the
/// pointer is released outside the element bounds (WCAG 2.2 SC 2.5.2, Technique G212).
///
/// Pairs GPUI's native `.on_click(...)` with a default left-button down-event
/// `cx.stop_propagation()` guard so child controls neither activate on press nor trigger
/// parent drag, reorder, or backdrop dismissal handlers.
pub trait ClickableControl: StatefulInteractiveElement + Sized {
    fn on_clickable(
        self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        // ALLOW_LEFT_MOUSE_DOWN(propagation-guard): prevent parent drag or backdrop dismissal on press while deferring activation to on_click
        self.on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(move |ev, window, cx| {
            handler(ev, window, cx);
            cx.stop_propagation();
        })
    }
}

impl<E: StatefulInteractiveElement> ClickableControl for E {}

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

/// Crisp 1px horizontal dashed divider rendered natively via GPUI's GPU dashed-border shader
/// (1 quad instead of dozens of canvas quads per divider).
pub fn render_dashed_divider(color: u32, inset_x: f32, margin_y: f32) -> AnyElement {
    div()
        .w_full()
        .when(inset_x > 0.0, |el| el.px(rem(inset_x)))
        .when(margin_y > 0.0, |el| el.my(rem(margin_y)))
        .h(px(1.))
        .flex_shrink_0()
        .child(
            div()
                .w_full()
                .h(px(1.))
                .border_b_1()
                .border_dashed()
                .border_color(rgba(color)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    const ALLOWED_CATEGORIES: &[&str] = &[
        "ALLOW_LEFT_MOUSE_DOWN(propagation-guard)",
        "ALLOW_LEFT_MOUSE_DOWN(drag)",
        "ALLOW_LEFT_MOUSE_DOWN(text-caret)",
        "ALLOW_LEFT_MOUSE_DOWN(backdrop)",
    ];

    const SHELL_MODULES: &[(&str, &str)] = &[
        ("actions.rs", include_str!("actions.rs")),
        ("calendar_ui.rs", include_str!("calendar_ui.rs")),
        ("chrome.rs", include_str!("chrome.rs")),
        ("context_menu.rs", include_str!("context_menu.rs")),
        ("dropdown.rs", include_str!("dropdown.rs")),
        ("event_popover.rs", include_str!("event_popover.rs")),
        ("math_render.rs", include_str!("math_render.rs")),
        ("menu.rs", include_str!("menu.rs")),
        ("mod.rs", include_str!("mod.rs")),
        ("modals.rs", include_str!("modals.rs")),
        ("note_editor.rs", include_str!("note_editor.rs")),
        ("overlay_manager.rs", include_str!("overlay_manager.rs")),
        ("pages.rs", include_str!("pages.rs")),
        ("root.rs", include_str!("root.rs")),
        ("settings_modal.rs", include_str!("settings_modal.rs")),
        ("sidebar.rs", include_str!("sidebar.rs")),
        ("smooth_scroll.rs", include_str!("smooth_scroll.rs")),
        ("speakers_page.rs", include_str!("speakers_page.rs")),
        ("text_field.rs", include_str!("text_field.rs")),
        ("tooltip.rs", include_str!("tooltip.rs")),
        ("transcript_card.rs", include_str!("transcript_card.rs")),
        ("tray_menu.rs", include_str!("tray_menu.rs")),
    ];

    fn prod_source(src: &str) -> &str {
        if let Some(idx) = src.find("#[cfg(test)]") {
            &src[..idx]
        } else {
            src
        }
    }

    fn has_valid_allow_marker(lines: &[&str], line_idx: usize) -> bool {
        let start = line_idx.saturating_sub(2);
        for candidate in &lines[start..=line_idx] {
            if ALLOWED_CATEGORIES.iter().any(|cat| candidate.contains(cat)) {
                return true;
            }
        }
        false
    }

    #[test]
    fn regression_no_unannotated_left_mouse_down_in_shell() {
        let mut violations = Vec::new();

        for &(filename, full_src) in SHELL_MODULES {
            let src = prod_source(full_src);
            let lines: Vec<&str> = src.lines().collect();

            let mut search_from = 0usize;
            while let Some(rel) = src[search_from..].find(".on_mouse_down(") {
                let pos = search_from + rel;
                search_from = pos + ".on_mouse_down(".len();

                // Inspect the first argument (up to the first comma or 120 bytes) to see if it's MouseButton::Left.
                let arg_slice_end = (pos + 140).min(src.len());
                let arg_slice = &src[pos..arg_slice_end];
                let first_arg = arg_slice.split(',').next().unwrap_or(arg_slice);
                if !first_arg.contains("MouseButton::Left") {
                    continue;
                }

                let line_idx = src[..pos].bytes().filter(|&b| b == b'\n').count();
                if !has_valid_allow_marker(&lines, line_idx) {
                    violations.push(format!(
                        "src/shell/{filename}:{}: unannotated MouseButton::Left .on_mouse_down(...) — \
                         migrate discrete controls to ClickableControl::on_clickable(...) or annotate \
                         legitimate drag/text-caret/backdrop/propagation-guard handlers with \
                         `// ALLOW_LEFT_MOUSE_DOWN(<category>): <reason>`",
                        line_idx + 1
                    ));
                }
            }
        }

        assert!(
            violations.is_empty(),
            "WCAG 2.2 SC 2.5.2 regression — found {} unannotated left-button .on_mouse_down handler(s) in src/shell/:\n{}",
            violations.len(),
            violations.join("\n")
        );
    }

    #[test]
    fn regression_high_risk_actions_never_run_on_mouse_down() {
        let forbidden_in_mouse_down = [
            "confirm_delete_modal(",
            "open_delete_event_modal(",
            "delete_event_modal(",
            "open_delete_selected_segments_modal(",
            "delete_selected_segments(",
            "open_delete_dictionary_entry_modal(",
            "delete_dictionary_entry(",
            "open_delete_speaker_sample_modal(",
            "delete_speaker_sample(",
            "open_delete_speaker_modal(",
            "open_delete_meeting_modal(",
            "delete_space(",
            "delete_folder(",
            "close_tab_by_id(",
            "this.dispatch(cmd",
        ];

        let mut violations = Vec::new();
        for &(filename, full_src) in SHELL_MODULES {
            let src = prod_source(full_src);
            let mut search_from = 0usize;
            while let Some(rel) = src[search_from..].find(".on_mouse_down(") {
                let pos = search_from + rel;
                search_from = pos + ".on_mouse_down(".len();

                let window_end = (pos + 600).min(src.len());
                let snippet = &src[pos..window_end];
                let first_arg = snippet.split(',').next().unwrap_or(snippet);
                if !first_arg.contains("MouseButton::Left") {
                    continue;
                }
                // Stop scanning at the next element chain boundary if any
                let body = snippet.split(".child(").next().unwrap_or(snippet);
                for needle in forbidden_in_mouse_down {
                    if body.contains(needle) {
                        let line_no = src[..pos].bytes().filter(|&b| b == b'\n').count() + 1;
                        violations.push(format!(
                            "src/shell/{filename}:{line_no}: high-risk action `{needle}` must not run inside .on_mouse_down"
                        ));
                    }
                }
            }
        }

        assert!(
            violations.is_empty(),
            "Found high-risk actions inside left-button .on_mouse_down:\n{}",
            violations.join("\n")
        );
    }
}
