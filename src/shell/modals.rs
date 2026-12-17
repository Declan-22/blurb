//! Centered fade-in "Create space" / "Create folder" modal with Name, Description,
//! Space selector (for folders), and a 10-color + 70 solid filled icon picker (no emojis).

use std::collections::HashMap;

use gpui::{
    AnyElement, FontWeight, MouseButton, WeakEntity, deferred, div, prelude::*, px, rgba, svg,
};

use super::dropdown::{ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::root::RootView;
use crate::icons::{FILLED_ICONS, icon_by_name};
use crate::persist::{FolderRecord, SpaceRecord};
use crate::theme::{
    FONT_UI, TAG_COLOR_COUNT, Theme, WEIGHT_MEDIUM, color_index_from_stored, lerp_rgb, rem,
    with_alpha,
};

const MODAL_CLOSE_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.6" d="m18 6l-6 6m0 0l-6 6m6-6l6 6m-6-6L6 6" />
</svg>"#;

const CHEVRON_DOWN_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.6" d="m6 9l6 6l6-6" />
</svg>"#;

const MODAL_CHECK_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="m5 13.26l2.586 2.697C8.252 16.652 8.586 17 9 17s.748-.348 1.414-1.043L19 7" />
</svg>"#;

#[derive(Clone, Debug)]
pub struct DeleteConfirmModalState {
    pub meeting_id: i64,
    pub title: String,
    pub progress: f32,
    pub closing: bool,
}

impl DeleteConfirmModalState {
    pub fn new(meeting_id: i64, title: String) -> Self {
        Self {
            meeting_id,
            title: if title.trim().is_empty() {
                "Untitled note".to_string()
            } else {
                title
            },
            progress: 0.0,
            closing: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateModalKind {
    Space,
    Folder { space_id: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateModalField {
    Name,
    Description,
}

#[derive(Clone, Debug)]
pub struct CreateModalState {
    pub kind: CreateModalKind,
    pub editing_id: Option<i64>,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub color_idx: usize,
    pub focused_field: CreateModalField,
    pub picker_open: bool,
    pub space_dropdown_open: bool,
    pub popover_progress: f32,
    pub progress: f32,
    pub closing: bool,
}

impl CreateModalState {
    pub fn new_space() -> Self {
        Self {
            kind: CreateModalKind::Space,
            editing_id: None,
            name: String::new(),
            description: String::new(),
            icon: "spark".into(),
            color_idx: 0,
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_folder(space_id: i64) -> Self {
        Self {
            kind: CreateModalKind::Folder { space_id },
            editing_id: None,
            name: String::new(),
            description: String::new(),
            icon: "folder".into(),
            color_idx: 0,
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn edit_space(space: &SpaceRecord) -> Self {
        Self {
            kind: CreateModalKind::Space,
            editing_id: Some(space.id),
            name: space.name.clone(),
            description: space.description.clone(),
            icon: space.icon.clone(),
            color_idx: color_index_from_stored(space.color),
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn edit_folder(folder: &FolderRecord) -> Self {
        Self {
            kind: CreateModalKind::Folder {
                space_id: folder.space_id,
            },
            editing_id: Some(folder.id),
            name: folder.name.clone(),
            description: folder.description.clone(),
            icon: folder.icon.clone(),
            color_idx: color_index_from_stored(folder.color),
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }
}

pub fn render_create_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    modal: &CreateModalState,
    spaces: &[SpaceRecord],
    caret_visible: bool,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let opacity = modal.progress.clamp(0.0, 1.0);
    let is_folder = matches!(modal.kind, CreateModalKind::Folder { .. });
    let is_editing = modal.editing_id.is_some();
    let title = match (is_editing, is_folder) {
        (false, true) => "Create folder",
        (false, false) => "Create space",
        (true, true) => "Rename folder",
        (true, false) => "Rename space",
    };
    let submit_label = if is_editing { "Save" } else { "Create" };
    let desc_placeholder = if is_folder {
        "Describe the purpose of this folder"
    } else {
        "Describe the purpose of this space"
    };
    let tag = t.tag_colors[modal.color_idx.min(TAG_COLOR_COUNT - 1)];
    let can_submit = !modal.name.trim().is_empty();
    let close_fade = fades.get("modal-close-btn").copied().unwrap_or(0.0);
    let cancel_fade = fades.get("modal-cancel-btn").copied().unwrap_or(0.0);
    let create_fade = fades.get("modal-create-btn").copied().unwrap_or(0.0);

    let selected_space = match modal.kind {
        CreateModalKind::Folder { space_id } => spaces
            .iter()
            .find(|s| s.id == space_id)
            .or_else(|| spaces.first()),
        CreateModalKind::Space => None,
    };

    deferred(
        div()
            .id("create-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(rgba(with_alpha(0x000000ff, 0.36 * opacity)))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, {
                let root = root.clone();
                move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| r.close_create_modal(cx));
                    cx.stop_propagation();
                }
            })
            .child(
                div()
                    .id("create-modal-card")
                    .relative()
                    .w(rem(356.))
                    .p(rem(10.))
                    .rounded(rem(13.))
                    .bg(rgba(t.bg_elevated))
                    .border_1()
                    .border_color(rgba(t.border_color))
                    .shadow(vec![t.shadow_lg()])
                    .opacity(opacity)
                    .flex()
                    .flex_col()
                    .gap(rem(8.))
                    .on_mouse_down(MouseButton::Left, {
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.close_modal_popovers(cx));
                            cx.stop_propagation();
                        }
                    })
                    // Header
                    .child(
                        div()
                            .pl(rem(2.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(rem(14.5))
                                    .text_color(rgba(t.text_primary))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .id("modal-close-btn")
                                    .w(rem(22.))
                                    .h(rem(22.))
                                    .rounded(rem(7.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(rgba(with_alpha(t.bg_active, close_fade)))
                                    .on_hover({
                                        let root = root.clone();
                                        move |hovered, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "modal-close-btn",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        }
                                    })
                                    .on_mouse_down(MouseButton::Left, {
                                        let root = root.clone();
                                        move |_, _, cx| {
                                            let _ =
                                                root.update(cx, |r, cx| r.close_create_modal(cx));
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child(
                                        svg()
                                            .data(MODAL_CLOSE_ICON)
                                            .w(rem(13.))
                                            .h(rem(13.))
                                            .text_color(rgba(lerp_rgb(
                                                t.text_muted,
                                                t.text_primary,
                                                close_fade,
                                            ))),
                                    ),
                            ),
                    )
                    // Name and icon
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .gap(rem(3.))
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(12.))
                                    .text_color(rgba(t.text_primary))
                                    .child("Name and icon"),
                            )
                            .child(
                                div()
                                    .id("modal-name-input")
                                    .h(rem(32.))
                                    .px(rem(4.))
                                    .rounded(rem(8.))
                                    .bg(rgba(t.bg_sunken))
                                    .border_1()
                                    .border_color(rgba(
                                        if modal.focused_field == CreateModalField::Name {
                                            t.border_strong
                                        } else {
                                            t.border_color
                                        },
                                    ))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(7.))
                                    .cursor_text()
                                    .on_mouse_down(MouseButton::Left, {
                                        let root = root.clone();
                                        move |_, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.set_modal_field(CreateModalField::Name, cx)
                                            });
                                            cx.stop_propagation();
                                        }
                                    })
                                    // Clickable icon + color badge button
                                    .child(
                                        div()
                                            .id("modal-icon-trigger")
                                            .w(rem(24.))
                                            .h(rem(24.))
                                            .rounded(rem(6.))
                                            .bg(rgba(tag.bg))
                                            .border_1()
                                            .border_color(rgba(tag.border))
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(MouseButton::Left, {
                                                let root = root.clone();
                                                move |_, _, cx| {
                                                    let _ = root.update(cx, |r, cx| {
                                                        r.toggle_modal_icon_picker(cx)
                                                    });
                                                    cx.stop_propagation();
                                                }
                                            })
                                            .child(
                                                svg()
                                                    .data(icon_by_name(&modal.icon))
                                                    .w(rem(14.))
                                                    .h(rem(14.))
                                                    .text_color(rgba(tag.fg)),
                                            ),
                                    )
                                    // Name text + 1px blinking cursor
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .font_family(FONT_UI)
                                            .text_size(rem(13.5))
                                            .text_color(rgba(if modal.name.is_empty() {
                                                t.text_faint
                                            } else {
                                                t.text_primary
                                            }))
                                            .when(
                                                modal.name.is_empty()
                                                    && modal.focused_field == CreateModalField::Name,
                                                |el| {
                                                    el.child(
                                                        div()
                                                            .w(px(1.))
                                                            .h(rem(15.))
                                                            .bg(rgba(t.text_primary))
                                                            .opacity(if caret_visible {
                                                                1.0
                                                            } else {
                                                                0.0
                                                            }),
                                                    )
                                                },
                                            )
                                            .child(if modal.name.is_empty() {
                                                "Name".to_string()
                                            } else {
                                                modal.name.clone()
                                            })
                                            .when(
                                                !modal.name.is_empty()
                                                    && modal.focused_field == CreateModalField::Name,
                                                |el| {
                                                    el.child(
                                                        div()
                                                            .ml(px(1.))
                                                            .w(px(1.))
                                                            .h(rem(15.))
                                                            .bg(rgba(t.text_primary))
                                                            .opacity(if caret_visible {
                                                                1.0
                                                            } else {
                                                                0.0
                                                            }),
                                                    )
                                                },
                                            ),
                                    ),
                            )
                            // Floating 10-color + 70-filled-icon picker (Icons only, no Emojis)
                            .when(modal.picker_open, |el| {
                                el.child(render_icon_color_popover(
                                    &t_copy,
                                    root.clone(),
                                    modal,
                                    fades,
                                ))
                            }),
                    )
                    // Description
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rem(3.))
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(12.))
                                    .text_color(rgba(t.text_primary))
                                    .child("Description"),
                            )
                            .child(
                                div()
                                    .id("modal-desc-input")
                                    .min_h(rem(46.))
                                    .p(rem(7.))
                                    .rounded(rem(8.))
                                    .bg(rgba(t.bg_sunken))
                                    .border_1()
                                    .border_color(rgba(
                                        if modal.focused_field == CreateModalField::Description {
                                            t.border_strong
                                        } else {
                                            t.border_color
                                        },
                                    ))
                                    .cursor_text()
                                    .on_mouse_down(MouseButton::Left, {
                                        let root = root.clone();
                                        move |_, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.set_modal_field(CreateModalField::Description, cx)
                                            });
                                            cx.stop_propagation();
                                        }
                                    })
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .font_family(FONT_UI)
                                    .text_size(rem(13.))
                                    .line_height(rem(18.))
                                    .text_color(rgba(if modal.description.is_empty() {
                                        t.text_faint
                                    } else {
                                        t.text_primary
                                    }))
                                    .when(
                                        modal.description.is_empty()
                                            && modal.focused_field == CreateModalField::Description,
                                        |el| {
                                            el.child(
                                                div()
                                                    .mt(rem(2.))
                                                    .w(px(1.))
                                                    .h(rem(14.))
                                                    .bg(rgba(t.text_primary))
                                                    .opacity(if caret_visible { 1.0 } else { 0.0 }),
                                            )
                                        },
                                    )
                                    .child(if modal.description.is_empty() {
                                        desc_placeholder.to_string()
                                    } else {
                                        modal.description.clone()
                                    })
                                    .when(
                                        !modal.description.is_empty()
                                            && modal.focused_field == CreateModalField::Description,
                                        |el| {
                                            el.child(
                                                div()
                                                    .mt(rem(2.))
                                                    .ml(px(1.))
                                                    .w(px(1.))
                                                    .h(rem(14.))
                                                    .bg(rgba(t.text_primary))
                                                    .opacity(if caret_visible { 1.0 } else { 0.0 }),
                                            )
                                        },
                                    ),
                            ),
                    )
                    // Space selector (only when creating/editing a Folder)
                    .when_some(selected_space, |el, sp| {
                        let sp_tag = t.tag_color(sp.color);
                        let sel_fade = if modal.space_dropdown_open {
                            1.0
                        } else {
                            fades.get("modal-space-select").copied().unwrap_or(0.0)
                        };
                        el.child(
                            div()
                                .relative()
                                .flex()
                                .flex_col()
                                .gap(rem(3.))
                                .child(
                                    div()
                                        .font_family(FONT_UI)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_size(rem(12.))
                                        .text_color(rgba(t.text_primary))
                                        .child("Space"),
                                )
                                .child(
                                    div()
                                        .id("modal-space-select")
                                        .h(rem(32.))
                                        .px(rem(6.))
                                        .rounded(rem(8.))
                                        .bg(rgba(t.bg_sunken))
                                        .border_1()
                                        .border_color(rgba(lerp_rgb(
                                            t.border_color,
                                            t.border_strong,
                                            sel_fade,
                                        )))
                                        .cursor_pointer()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .on_hover({
                                            let root = root.clone();
                                            move |hovered, _, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.animate_fade(
                                                        "modal-space-select",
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
                                                    r.toggle_modal_space_dropdown(cx)
                                                });
                                                cx.stop_propagation();
                                            }
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(rem(8.))
                                                .child(
                                                    div()
                                                        .w(rem(22.))
                                                        .h(rem(22.))
                                                        .rounded(rem(5.))
                                                        .bg(rgba(sp_tag.bg))
                                                        .border_1()
                                                        .border_color(rgba(sp_tag.border))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            svg()
                                                                .data(icon_by_name(&sp.icon))
                                                                .w(rem(12.))
                                                                .h(rem(12.))
                                                                .text_color(rgba(sp_tag.fg)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(FONT_UI)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(rem(13.))
                                                        .text_color(rgba(t.text_primary))
                                                        .child(sp.name.clone()),
                                                ),
                                        )
                                        .child(
                                            svg()
                                                .data(CHEVRON_DOWN_ICON)
                                                .w(rem(14.))
                                                .h(rem(14.))
                                                .text_color(rgba(t.text_muted)),
                                        ),
                                )
                                .when(modal.space_dropdown_open, |wrap| {
                                    wrap.child(render_space_dropdown(
                                        &t_copy,
                                        root.clone(),
                                        spaces,
                                        modal.popover_progress,
                                        fades,
                                    ))
                                }),
                        )
                    })
                    // Footer: Cancel + Create/Save
                    .child(
                        div()
                            .mt(rem(2.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(rem(6.))
                            .child(
                                div()
                                    .id("modal-cancel-btn")
                                    .h(rem(28.))
                                    .px(rem(12.))
                                    .rounded(rem(8.))
                                    .bg(rgba(lerp_rgb(t.bg_sunken, t.bg_active, cancel_fade)))
                                    .border_1()
                                    .border_color(rgba(lerp_rgb(
                                        t.border_color,
                                        t.border_strong,
                                        cancel_fade,
                                    )))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(12.5))
                                    .text_color(rgba(t.text_primary))
                                    .on_hover({
                                        let root = root.clone();
                                        move |hovered, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "modal-cancel-btn",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        }
                                    })
                                    .on_mouse_down(MouseButton::Left, {
                                        let root = root.clone();
                                        move |_, _, cx| {
                                            let _ =
                                                root.update(cx, |r, cx| r.close_create_modal(cx));
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("modal-create-btn")
                                    .h(rem(28.))
                                    .px(rem(14.))
                                    .rounded(rem(8.))
                                    .bg(rgba(if can_submit {
                                        lerp_rgb(t.accent, t.bg_elevated, create_fade * 0.14)
                                    } else {
                                        t.bg_active
                                    }))
                                    .when(can_submit, |el| el.cursor_pointer())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(12.5))
                                    .text_color(rgba(if can_submit {
                                        t.bg_elevated
                                    } else {
                                        t.text_muted
                                    }))
                                    .on_hover({
                                        let root = root.clone();
                                        move |hovered, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "modal-create-btn",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        }
                                    })
                                    .on_mouse_down(MouseButton::Left, {
                                        let root = root.clone();
                                        move |_, _, cx| {
                                            if can_submit {
                                                let _ = root
                                                    .update(cx, |r, cx| r.submit_create_modal(cx));
                                            }
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child(submit_label),
                            ),
                    ),
            ),
    )
    .with_priority(1150)
    .into_any_element()
}

/// 10 square-rounded color chips + 70 compact solid filled icons (no emojis).
fn render_icon_color_popover(
    t: &Theme,
    root: WeakEntity<RootView>,
    modal: &CreateModalState,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let is_dark = t.is_dark();
    let selected_icon = modal.icon.clone();
    let selected_color_idx = modal.color_idx.min(TAG_COLOR_COUNT - 1);
    let active_tag = t.tag_colors[selected_color_idx];
    let chip_check_color = |rgb: u32| -> u32 {
        let r = ((rgb >> 24) & 0xff) as f32;
        let g = ((rgb >> 16) & 0xff) as f32;
        let b = ((rgb >> 8) & 0xff) as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        if luma > 165.0 { 0x201f1cff } else { 0xffffffff }
    };

    deferred(
        div()
            .id("modal-icon-popover")
            .occlude()
            .absolute()
            .top(rem(52.))
            .left_0()
            .w(rem(254.))
            .p(rem(7.))
            .rounded(rem(11.))
            .bg(rgba(t.bg_canvas))
            .border_1()
            .border_color(rgba(t.border_color))
            .shadow(vec![t.shadow_lg()])
            .opacity(modal.popover_progress.clamp(0.0, 1.0))
            .flex()
            .flex_col()
            .gap(rem(7.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // 20 compact squircle color chips (2 rows x 10) with light/dark border, hover darken fade, & checkmark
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
                                .id(format!("modal-swatch-row-{row_i}"))
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .children(range.map(|idx| {
                                    let tc = t_copy.tag_colors[idx];
                                    let is_sel = idx == selected_color_idx;
                                    let key = format!("modal-chip-{idx}");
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
                                        .id(format!("modal-swatch-{idx}"))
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
                                                r.set_modal_color(idx, cx)
                                            });
                                            cx.stop_propagation();
                                        })
                                        .when(is_sel, |el| {
                                            el.child(
                                                svg()
                                                    .data(MODAL_CHECK_ICON)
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
                            .id(format!("icon-row-{row_i}"))
                            .w_full()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .gap(rem(1.))
                            .children(row.iter().map(|(name, svg_bytes)| {
                                let icon_name = (*name).to_string();
                                let is_sel = selected_icon == *name;
                                let root = root.clone();
                                div()
                                    .id(format!("modal-ic-{name}"))
                                    .w(rem(23.))
                                    .h(rem(23.))
                                    .rounded(rem(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(rgba(if is_sel {
                                        active_tag.bg
                                    } else {
                                        0x00000000
                                    }))
                                    .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.set_modal_icon(&icon_name, cx)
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
    .with_priority(1200)
    .into_any_element()
}

fn render_space_dropdown(
    t: &Theme,
    root: WeakEntity<RootView>,
    spaces: &[SpaceRecord],
    progress: f32,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    deferred(
        div()
            .id("modal-space-dropdown")
            .occlude()
            .absolute()
            .top(rem(52.))
            .left_0()
            .w_full()
            .px(rem(PANEL_PADDING_X))
            .py(rem(PANEL_PADDING_Y))
            .gap(rem(2.))
            .rounded(rem(10.))
            .bg(rgba(t.bg_canvas))
            .border_1()
            .border_color(rgba(t.border_color))
            .shadow(vec![t.shadow_lg()])
            .opacity(progress.clamp(0.0, 1.0))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(spaces.iter().map(|sp| {
                let sid = sp.id;
                let sp_tag = t_copy.tag_color(sp.color);
                let opt_key = format!("modal-sp-opt-{sid}");
                let opt_fade = fades.get(&opt_key).copied().unwrap_or(0.0);
                let root_h = root.clone();
                let root_c = root.clone();
                div()
                    .id(format!("modal-sp-opt-{sid}"))
                    .h(rem(ENTRY_HEIGHT + 4.0))
                    .px(rem(6.))
                    .rounded(rem(8.))
                    .cursor_pointer()
                    .bg(rgba(with_alpha(t_copy.bg_hover, opt_fade)))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(8.))
                    .on_hover(move |hovered, _, cx| {
                        let _ = root_h.update(cx, |r, cx| {
                            r.animate_fade(&opt_key, if *hovered { 1.0 } else { 0.0 }, cx);
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let _ = root_c.update(cx, |r, cx| r.set_modal_space(sid, cx));
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .w(rem(20.))
                            .h(rem(20.))
                            .rounded(rem(5.))
                            .bg(rgba(sp_tag.bg))
                            .border_1()
                            .border_color(rgba(sp_tag.border))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .data(icon_by_name(&sp.icon))
                                    .w(rem(12.))
                                    .h(rem(12.))
                                    .text_color(rgba(sp_tag.fg)),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(WEIGHT_MEDIUM)
                            .text_color(rgba(t_copy.text_primary))
                            .child(sp.name.clone()),
                    )
            })),
    )
    .with_priority(1200)
    .into_any_element()
}

pub fn render_delete_confirm_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    modal: &DeleteConfirmModalState,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let opacity = modal.progress.clamp(0.0, 1.0);
    let close_fade = fades.get("del-modal-close-btn").copied().unwrap_or(0.0);
    let cancel_fade = fades.get("del-modal-cancel-btn").copied().unwrap_or(0.0);
    let confirm_fade = fades.get("del-modal-confirm-btn").copied().unwrap_or(0.0);

    deferred(
        div()
            .id("delete-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(rgba(with_alpha(0x000000ff, 0.36 * opacity)))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, {
                let root = root.clone();
                move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| r.close_delete_modal(cx));
                    cx.stop_propagation();
                }
            })
            .child(
                div()
                    .id("delete-modal-card")
                    .relative()
                    .w(rem(356.))
                    .p(rem(10.))
                    .rounded(rem(13.))
                    .bg(rgba(t.bg_elevated))
                    .border_1()
                    .border_color(rgba(t.border_color))
                    .shadow(vec![t.shadow_lg()])
                    .opacity(opacity)
                    .flex()
                    .flex_col()
                    .gap(rem(8.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Header
                    .child(
                        div()
                            .pl(rem(2.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(rem(14.5))
                                    .text_color(rgba(t.text_primary))
                                    .child("Delete note"),
                            )
                            .child(
                                div()
                                    .id("del-modal-close-btn")
                                    .w(rem(24.))
                                    .h(rem(24.))
                                    .rounded(rem(7.))
                                    .bg(rgba(with_alpha(t.bg_hover, close_fade)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_hover({
                                        let root = root.clone();
                                        move |hovered, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "del-modal-close-btn",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        }
                                    })
                                    .on_mouse_down(MouseButton::Left, {
                                        let root = root.clone();
                                        move |_, _, cx| {
                                            let _ =
                                                root.update(cx, |r, cx| r.close_delete_modal(cx));
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child(
                                        svg()
                                            .data(MODAL_CLOSE_ICON)
                                            .w(rem(14.))
                                            .h(rem(14.))
                                            .text_color(rgba(t.text_muted)),
                                    ),
                            ),
                    )
                    // Message
                    .child(
                        div()
                            .px(rem(2.))
                            .py(rem(2.))
                            .font_family(FONT_UI)
                            .text_size(rem(13.))
                            .line_height(rem(18.5))
                            .text_color(rgba(t.text_secondary))
                            .child(format!(
                                "Are you sure you want to delete “{}”? This note and its transcript will be permanently removed.",
                                modal.title
                            )),
                    )
                    // Footer buttons
                    .child(
                        div()
                            .mt(rem(4.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(rem(6.))
                            .child(
                                div()
                                    .id("del-modal-cancel-btn")
                                    .h(rem(28.))
                                    .px(rem(12.))
                                    .rounded(rem(8.))
                                    .bg(rgba(lerp_rgb(t.bg_sunken, t.bg_active, cancel_fade)))
                                    .border_1()
                                    .border_color(rgba(lerp_rgb(
                                        t.border_color,
                                        t.border_strong,
                                        cancel_fade,
                                    )))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(12.5))
                                    .text_color(rgba(t.text_primary))
                                    .on_hover({
                                        let root = root.clone();
                                        move |hovered, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "del-modal-cancel-btn",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            });
                                        }
                                    })
                                    .on_mouse_down(MouseButton::Left, {
                                        let root = root.clone();
                                        move |_, _, cx| {
                                            let _ =
                                                root.update(cx, |r, cx| r.close_delete_modal(cx));
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("del-modal-confirm-btn")
                                    .h(rem(28.))
                                    .px(rem(14.))
                                    .rounded(rem(8.))
                                    .bg(rgba(lerp_rgb(t.error, 0x000000ff, confirm_fade * 0.14)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(12.5))
                                    .text_color(rgba(0xffffffff))
                                    .on_hover({
                                        let root = root.clone();
                                        move |hovered, _, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "del-modal-confirm-btn",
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
                                                r.confirm_delete_modal(cx);
                                            });
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child("Delete"),
                            ),
                    ),
            ),
    )
    .with_priority(1050)
    .into_any_element()
}
