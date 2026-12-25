//! Centered fade-in "Create space" / "Create folder" modal with Name, Description,
//! Space selector (for folders), and a 10-color + 70 solid filled icon picker (no emojis).

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, FontWeight, MouseButton, MouseMoveEvent, ScrollHandle, WeakEntity, deferred, div,
    prelude::*, px, rgba, svg,
};

use super::dropdown::{ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::overlay_manager::{CreateModalControl, DeleteModalControl, SpeakerMergeControl};
use super::root::RootView;
use super::smooth_scroll::{SmoothScrollId, smooth_scroll_wrapper};
use super::text_field::{TextFieldState, render_text_field_content};
use crate::enhance::{DEFAULT_TEMPLATE_ID, NOTE_TEMPLATES, template_by_id};
use crate::icons::{FILLED_ICONS, SPEAKER_ICONS, icon_by_name, speaker_icon_by_name};
use crate::persist::{
    FolderRecord, SpaceRecord, SpeakerChannel, SpeakerProfileRecord, TranscriptSegment,
};
use crate::theme::{
    FONT_UI, SPEAKER_ACCENT_COUNT, TAG_COLOR_COUNT, Theme, WEIGHT_MEDIUM, color_index_from_stored,
    lerp_rgb, rem, with_alpha,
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

const MODAL_PLUS_THICK_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2.2" d="M12.001 4.001v16m8-8h-16" />
</svg>"#;

pub const DELETE_CONFIRM_MODAL_PRIORITY: usize = 1085;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeleteTarget {
    Meeting(i64),
    Speaker(i64),
    Space(i64),
    Folder(i64),
    TranscriptSegments(Vec<i64>),
    SpeakerSample(std::path::PathBuf),
    StandaloneEvent(i64),
    DictionaryEntry(i64),
}

#[derive(Clone, Debug)]
pub struct DeleteConfirmModalState {
    pub target: DeleteTarget,
    pub title: String,
    pub impact_summary: Option<String>,
    pub progress: f32,
    pub closing: bool,
}

impl DeleteConfirmModalState {
    pub fn new(meeting_id: i64, title: String) -> Self {
        Self {
            target: DeleteTarget::Meeting(meeting_id),
            title: if title.trim().is_empty() {
                "Untitled note".to_string()
            } else {
                title
            },
            impact_summary: None,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_speaker(speaker_id: i64, name: String) -> Self {
        Self {
            target: DeleteTarget::Speaker(speaker_id),
            title: if name.trim().is_empty() {
                "Speaker".to_string()
            } else {
                name
            },
            impact_summary: None,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_space(
        space_id: i64,
        name: String,
        folder_count: usize,
        meeting_count: usize,
    ) -> Self {
        let folder_word = if folder_count == 1 {
            "folder"
        } else {
            "folders"
        };
        let note_word = if meeting_count == 1 { "note" } else { "notes" };
        let impact_summary = format!(
            "This will permanently delete {folder_count} {folder_word} and {meeting_count} {note_word} (including their transcripts)."
        );
        Self {
            target: DeleteTarget::Space(space_id),
            title: if name.trim().is_empty() {
                "Untitled space".to_string()
            } else {
                name
            },
            impact_summary: Some(impact_summary),
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_folder(folder_id: i64, name: String) -> Self {
        Self {
            target: DeleteTarget::Folder(folder_id),
            title: if name.trim().is_empty() {
                "Untitled folder".to_string()
            } else {
                name
            },
            impact_summary: Some(
                "This folder will be permanently removed, while its meeting notes will remain in the parent space."
                    .to_string(),
            ),
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_transcript_segments(segment_ids: Vec<i64>) -> Self {
        let count = segment_ids.len();
        let title = if count == 1 {
            "1 transcript segment".to_string()
        } else {
            format!("{count} transcript segments")
        };
        let impact_summary = if count == 1 {
            "This selected transcript segment will be permanently removed from the note.".to_string()
        } else {
            format!(
                "These {count} selected transcript segments will be permanently removed from the note."
            )
        };
        Self {
            target: DeleteTarget::TranscriptSegments(segment_ids),
            title,
            impact_summary: Some(impact_summary),
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_speaker_sample(path: std::path::PathBuf, label: String) -> Self {
        Self {
            target: DeleteTarget::SpeakerSample(path),
            title: if label.trim().is_empty() {
                "voice clip".to_string()
            } else {
                label
            },
            impact_summary: Some(
                "This saved voice clip file will be permanently removed from disk.".to_string(),
            ),
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_standalone_event(event_id: i64, title: String) -> Self {
        Self {
            target: DeleteTarget::StandaloneEvent(event_id),
            title: if title.trim().is_empty() {
                "Untitled event".to_string()
            } else {
                title
            },
            impact_summary: Some(
                "This calendar event will be permanently removed.".to_string(),
            ),
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_dictionary_entry(entry_id: i64, term: String) -> Self {
        Self {
            target: DeleteTarget::DictionaryEntry(entry_id),
            title: if term.trim().is_empty() {
                "Dictionary entry".to_string()
            } else {
                term
            },
            impact_summary: Some(
                "This term will be permanently removed from your personal dictionary.".to_string(),
            ),
            progress: 0.0,
            closing: false,
        }
    }

    pub fn heading(&self) -> &'static str {
        match &self.target {
            DeleteTarget::Meeting(_) => "Delete note",
            DeleteTarget::Speaker(_) => "Delete speaker",
            DeleteTarget::Space(_) => "Delete space",
            DeleteTarget::Folder(_) => "Delete folder",
            DeleteTarget::TranscriptSegments(ids) => {
                if ids.len() == 1 {
                    "Delete transcript segment"
                } else {
                    "Delete transcript segments"
                }
            }
            DeleteTarget::SpeakerSample(_) => "Delete voice clip",
            DeleteTarget::StandaloneEvent(_) => "Delete event",
            DeleteTarget::DictionaryEntry(_) => "Delete dictionary entry",
        }
    }

    pub fn message(&self) -> String {
        match &self.target {
            DeleteTarget::Meeting(_) => format!(
                "Are you sure you want to delete “{}”? This note and its transcript will be permanently removed.",
                self.title
            ),
            DeleteTarget::Speaker(_) => format!(
                "Are you sure you want to delete “{}”? This speaker and all of their saved voice clips will be permanently removed.",
                self.title
            ),
            DeleteTarget::Space(_) => match &self.impact_summary {
                Some(summary) => format!(
                    "Are you sure you want to delete “{}”? {summary}",
                    self.title
                ),
                None => format!(
                    "Are you sure you want to delete “{}”? This space and all of its folders and notes will be permanently removed.",
                    self.title
                ),
            },
            DeleteTarget::Folder(_) => match &self.impact_summary {
                Some(summary) => format!(
                    "Are you sure you want to delete “{}”? {summary}",
                    self.title
                ),
                None => format!(
                    "Are you sure you want to delete “{}”? This folder will be permanently removed, while its meeting notes will remain in the parent space.",
                    self.title
                ),
            },
            DeleteTarget::TranscriptSegments(ids) => match &self.impact_summary {
                Some(summary) => format!(
                    "Are you sure you want to delete {}? {summary}",
                    self.title
                ),
                None => format!(
                    "Are you sure you want to delete {} selected transcript {}? This cannot be undone.",
                    ids.len(),
                    if ids.len() == 1 {
                        "segment"
                    } else {
                        "segments"
                    }
                ),
            },
            DeleteTarget::SpeakerSample(_) => match &self.impact_summary {
                Some(summary) => format!(
                    "Are you sure you want to delete “{}”? {summary}",
                    self.title
                ),
                None => format!(
                    "Are you sure you want to delete “{}”? This saved voice clip file will be permanently removed from disk.",
                    self.title
                ),
            },
            DeleteTarget::StandaloneEvent(_) => match &self.impact_summary {
                Some(summary) => format!(
                    "Are you sure you want to delete “{}”? {summary}",
                    self.title
                ),
                None => format!(
                    "Are you sure you want to delete “{}”? This calendar event will be permanently removed.",
                    self.title
                ),
            },
            DeleteTarget::DictionaryEntry(_) => match &self.impact_summary {
                Some(summary) => format!(
                    "Are you sure you want to delete “{}”? {summary}",
                    self.title
                ),
                None => format!(
                    "Are you sure you want to delete “{}”? This term will be permanently removed from your personal dictionary.",
                    self.title
                ),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateModalKind {
    Space,
    Folder { space_id: i64 },
    Speaker,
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
    pub name: TextFieldState,
    pub description: TextFieldState,
    pub icon: String,
    pub color_idx: usize,
    pub default_template: String,
    pub focused_field: CreateModalField,
    pub picker_open: bool,
    pub space_dropdown_open: bool,
    pub template_dropdown_open: bool,
    pub popover_progress: f32,
    pub progress: f32,
    pub closing: bool,
}

impl CreateModalState {
    pub fn new_space() -> Self {
        Self {
            kind: CreateModalKind::Space,
            editing_id: None,
            name: TextFieldState::default(),
            description: TextFieldState::default(),
            icon: "spark".into(),
            color_idx: 0,
            default_template: DEFAULT_TEMPLATE_ID.into(),
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            template_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_folder(space_id: i64) -> Self {
        Self {
            kind: CreateModalKind::Folder { space_id },
            editing_id: None,
            name: TextFieldState::default(),
            description: TextFieldState::default(),
            icon: "folder".into(),
            color_idx: 0,
            default_template: DEFAULT_TEMPLATE_ID.into(),
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            template_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn edit_space(space: &SpaceRecord) -> Self {
        Self {
            kind: CreateModalKind::Space,
            editing_id: Some(space.id),
            name: TextFieldState::new(space.name.clone()),
            description: TextFieldState::new(space.description.clone()),
            icon: space.icon.clone(),
            color_idx: color_index_from_stored(space.color),
            default_template: if space.default_template.is_empty() {
                DEFAULT_TEMPLATE_ID.into()
            } else {
                space.default_template.clone()
            },
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            template_dropdown_open: false,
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
            name: TextFieldState::new(folder.name.clone()),
            description: TextFieldState::new(folder.description.clone()),
            icon: folder.icon.clone(),
            color_idx: color_index_from_stored(folder.color),
            default_template: if folder.default_template.is_empty() {
                DEFAULT_TEMPLATE_ID.into()
            } else {
                folder.default_template.clone()
            },
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            template_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn new_speaker(default_color_idx: u32) -> Self {
        Self {
            kind: CreateModalKind::Speaker,
            editing_id: None,
            name: TextFieldState::default(),
            description: TextFieldState::default(),
            icon: "user".into(),
            color_idx: (default_color_idx as usize) % SPEAKER_ACCENT_COUNT,
            default_template: DEFAULT_TEMPLATE_ID.into(),
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            template_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }

    pub fn edit_speaker(speaker: &SpeakerProfileRecord) -> Self {
        Self {
            kind: CreateModalKind::Speaker,
            editing_id: Some(speaker.id),
            name: TextFieldState::new(speaker.name.clone()),
            description: TextFieldState::default(),
            icon: if speaker.icon.is_empty() {
                "user".into()
            } else {
                speaker.icon.clone()
            },
            color_idx: (speaker.color_idx as usize) % SPEAKER_ACCENT_COUNT,
            default_template: DEFAULT_TEMPLATE_ID.into(),
            focused_field: CreateModalField::Name,
            picker_open: false,
            space_dropdown_open: false,
            template_dropdown_open: false,
            popover_progress: 0.0,
            progress: 0.0,
            closing: false,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_create_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    modal: &CreateModalState,
    spaces: &[SpaceRecord],
    caret_visible: bool,
    focused_control: Option<CreateModalControl>,
    sub_popover_focus: Option<usize>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let opacity = modal.progress.clamp(0.0, 1.0);
    let is_folder = matches!(modal.kind, CreateModalKind::Folder { .. });
    let is_speaker = matches!(modal.kind, CreateModalKind::Speaker);
    let is_editing = modal.editing_id.is_some();
    let title = match (is_editing, modal.kind) {
        (false, CreateModalKind::Folder { .. }) => "Create folder",
        (false, CreateModalKind::Space) => "Create space",
        (false, CreateModalKind::Speaker) => "Add speaker",
        (true, CreateModalKind::Folder { .. }) => "Rename folder",
        (true, CreateModalKind::Space) => "Rename space",
        (true, CreateModalKind::Speaker) => "Edit speaker",
    };
    let submit_label = if is_editing { "Save" } else { "Create" };
    let desc_placeholder = if is_folder {
        "Describe the purpose of this folder"
    } else {
        "Describe the purpose of this space"
    };
    let (badge_bg, badge_border, badge_fg) = if is_speaker {
        let acc = t.speaker_accent(modal.color_idx as u32);
        (acc.bg, acc.border, acc.text)
    } else {
        let tag = t.tag_colors[modal.color_idx.min(TAG_COLOR_COUNT - 1)];
        (tag.bg, tag.border, tag.fg)
    };
    let can_submit = !modal.name.as_str().trim().is_empty();
    let close_fade = fades.get("modal-close-btn").copied().unwrap_or(0.0);
    let cancel_fade = fades.get("modal-cancel-btn").copied().unwrap_or(0.0);
    let create_fade = fades.get("modal-create-btn").copied().unwrap_or(0.0);

    let selected_space = match modal.kind {
        CreateModalKind::Folder { space_id } => spaces
            .iter()
            .find(|s| s.id == space_id)
            .or_else(|| spaces.first()),
        CreateModalKind::Space | CreateModalKind::Speaker => None,
    };

    deferred(
        div()
            .id("create-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(rgba(with_alpha(
                0x000000ff,
                (if t.is_dark() { 0.22 } else { 0.12 }) * opacity,
            )))
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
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
                    .bg(rgba(t.bg_canvas))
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
                                    .bg(rgba(if focused_control
                                        == Some(CreateModalControl::CloseButton)
                                    {
                                        t.accent_bg
                                    } else {
                                        with_alpha(t.bg_active, close_fade)
                                    }))
                                    .when(
                                        focused_control == Some(CreateModalControl::CloseButton),
                                        |el| el.border_1().border_color(rgba(t.accent)),
                                    )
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
                                    .border(px(if focused_control
                                        == Some(CreateModalControl::NameInput)
                                    {
                                        1.5
                                    } else {
                                        1.0
                                    }))
                                    .border_color(rgba(if focused_control
                                        == Some(CreateModalControl::NameInput)
                                    {
                                        t.accent
                                    } else {
                                        t.border_color
                                    }))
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
                                            .bg(rgba(badge_bg))
                                            .border(px(if focused_control
                                                == Some(CreateModalControl::IconTrigger)
                                            {
                                                1.5
                                            } else {
                                                1.0
                                            }))
                                            .border_color(rgba(if focused_control
                                                == Some(CreateModalControl::IconTrigger)
                                            {
                                                t.accent
                                            } else {
                                                badge_border
                                            }))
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
                                                    .data(if is_speaker {
                                                        speaker_icon_by_name(&modal.icon)
                                                    } else {
                                                        icon_by_name(&modal.icon)
                                                    })
                                                    .w(rem(14.))
                                                    .h(rem(14.))
                                                    .text_color(rgba(badge_fg)),
                                            ),
                                    )
                                    // Interactive name text field (click/drag/double-click/select)
                                    .child(render_text_field_content(
                                        "modal-name-field-inner",
                                        t,
                                        &modal.name,
                                        "Name",
                                        13.5,
                                        if focused_control.is_some() {
                                            focused_control == Some(CreateModalControl::NameInput)
                                        } else {
                                            modal.focused_field == CreateModalField::Name
                                        },
                                        caret_visible,
                                        {
                                            let root = root.clone();
                                            move |x, clicks, shift, window, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.create_modal_field_mouse_down(
                                                        CreateModalField::Name,
                                                        x,
                                                        clicks,
                                                        shift,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }
                                        },
                                        {
                                            let root = root.clone();
                                            move |x, window, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.create_modal_field_mouse_move(
                                                        CreateModalField::Name,
                                                        x,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }
                                        },
                                    )),
                            )
                            // Floating 10-color + 70-filled-icon picker (Icons only, no Emojis)
                            .when(modal.picker_open, |el| {
                                el.child(render_icon_color_popover(
                                    &t_copy,
                                    root.clone(),
                                    modal,
                                    sub_popover_focus,
                                    fades,
                                ))
                            }),
                    )
                    // Description (Space & Folder only — omitted for Speakers)
                    .when(!is_speaker, |el| el.child(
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
                                    .h(rem(34.))
                                    .px(rem(8.))
                                    .rounded(rem(8.))
                                    .bg(rgba(t.bg_sunken))
                                    .border(px(if focused_control
                                        == Some(CreateModalControl::DescriptionInput)
                                    {
                                        1.5
                                    } else {
                                        1.0
                                    }))
                                    .border_color(rgba(if focused_control
                                        == Some(CreateModalControl::DescriptionInput)
                                    {
                                        t.accent
                                    } else {
                                        t.border_color
                                    }))
                                    .cursor_text()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .child(render_text_field_content(
                                        "modal-desc-field-inner",
                                        t,
                                        &modal.description,
                                        desc_placeholder,
                                        13.0,
                                        if focused_control.is_some() {
                                            focused_control
                                                == Some(CreateModalControl::DescriptionInput)
                                        } else {
                                            modal.focused_field == CreateModalField::Description
                                        },
                                        caret_visible,
                                        {
                                            let root = root.clone();
                                            move |x, clicks, shift, window, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.create_modal_field_mouse_down(
                                                        CreateModalField::Description,
                                                        x,
                                                        clicks,
                                                        shift,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }
                                        },
                                        {
                                            let root = root.clone();
                                            move |x, window, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.create_modal_field_mouse_move(
                                                        CreateModalField::Description,
                                                        x,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }
                                        },
                                    )),
                            ),
                    ))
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
                                        .border(px(if focused_control
                                            == Some(CreateModalControl::SpaceSelect)
                                        {
                                            1.5
                                        } else {
                                            1.0
                                        }))
                                        .border_color(rgba(if focused_control
                                            == Some(CreateModalControl::SpaceSelect)
                                        {
                                            t.accent
                                        } else {
                                            lerp_rgb(t.border_color, t.border_strong, sel_fade)
                                        }))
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
                                        sp.id,
                                        sub_popover_focus,
                                        modal.popover_progress,
                                        fades,
                                    ))
                                }),
                        )
                    })
                    // Default template selector (Space & Folder — defaults to Enhanced)
                    .when(!is_speaker, |el| {
                        let sel_tpl = template_by_id(&modal.default_template);
                        let tpl_sel_fade = if modal.template_dropdown_open {
                            1.0
                        } else {
                            fades.get("modal-tpl-select").copied().unwrap_or(0.0)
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
                                        .child("Default template"),
                                )
                                .child(
                                    div()
                                        .id("modal-tpl-select")
                                        .h(rem(32.))
                                        .px(rem(8.))
                                        .rounded(rem(8.))
                                        .bg(rgba(t.bg_sunken))
                                        .border(px(if focused_control
                                            == Some(CreateModalControl::TemplateSelect)
                                        {
                                            1.5
                                        } else {
                                            1.0
                                        }))
                                        .border_color(rgba(if focused_control
                                            == Some(CreateModalControl::TemplateSelect)
                                        {
                                            t.accent
                                        } else {
                                            lerp_rgb(t.border_color, t.border_strong, tpl_sel_fade)
                                        }))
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
                                                        "modal-tpl-select",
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
                                                    r.toggle_modal_template_dropdown(cx)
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
                                                    svg()
                                                        .data(sel_tpl.icon())
                                                        .w(rem(14.))
                                                        .h(rem(14.))
                                                        .flex_shrink_0()
                                                        .text_color(rgba(t.text_secondary)),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(FONT_UI)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(rem(13.))
                                                        .text_color(rgba(t.text_primary))
                                                        .child(sel_tpl.name),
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
                                .when(modal.template_dropdown_open, |wrap| {
                                    wrap.child(render_template_dropdown(
                                        &t_copy,
                                        root.clone(),
                                        &modal.default_template,
                                        sub_popover_focus,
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
                                    .bg(rgba(if focused_control
                                        == Some(CreateModalControl::CancelButton)
                                    {
                                        t.accent_bg
                                    } else {
                                        lerp_rgb(t.bg_sunken, t.bg_active, cancel_fade)
                                    }))
                                    .border(px(if focused_control
                                        == Some(CreateModalControl::CancelButton)
                                    {
                                        1.5
                                    } else {
                                        1.0
                                    }))
                                    .border_color(rgba(if focused_control
                                        == Some(CreateModalControl::CancelButton)
                                    {
                                        t.accent
                                    } else {
                                        lerp_rgb(t.border_color, t.border_strong, cancel_fade)
                                    }))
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
                                    .when(
                                        focused_control == Some(CreateModalControl::SubmitButton),
                                        |el| {
                                            el.border(px(1.5)).border_color(rgba(if can_submit {
                                                t.text_primary
                                            } else {
                                                t.accent
                                            }))
                                        },
                                    )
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
    focused_index: Option<usize>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let is_dark = t.is_dark();
    let is_speaker = matches!(modal.kind, CreateModalKind::Speaker);
    let selected_icon = modal.icon.clone();
    let max_colors = if is_speaker {
        SPEAKER_ACCENT_COUNT
    } else {
        TAG_COLOR_COUNT
    };
    let selected_color_idx = modal.color_idx.min(max_colors - 1);
    let (active_tag_bg, active_tag_fg) = if is_speaker {
        let sa = t.speaker_accent(selected_color_idx as u32);
        (sa.bg, sa.text)
    } else {
        let tc = t.tag_colors[selected_color_idx];
        (tc.bg, tc.fg)
    };
    let chip_check_color = |rgb: u32| -> u32 {
        let r = ((rgb >> 24) & 0xff) as f32;
        let g = ((rgb >> 16) & 0xff) as f32;
        let b = ((rgb >> 8) & 0xff) as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        if luma > 165.0 { 0x201f1cff } else { 0xffffffff }
    };
    let color_rows: Vec<Vec<usize>> = if is_speaker {
        // Spectral order: Rose -> Terracotta -> Apricot -> Ochre -> Olive -> Moss -> Eucalyptus -> Seafoam -> Slate Blue -> Lavender -> Plum
        vec![vec![5, 2, 7, 4, 0, 10, 6, 8, 3, 1, 9]]
    } else {
        vec![(0..10).collect(), (10..TAG_COLOR_COUNT).collect()]
    };
    let color_count: usize = color_rows.iter().map(|r| r.len()).sum();
    let icon_cols: usize = if is_speaker { 8 } else { 10 };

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
            // Compact squircle color chips (11 speaker colors or 2x10 tag colors)
            .child(
                div()
                    .w_full()
                    .px(rem(2.))
                    .flex()
                    .flex_col()
                    .gap(rem(5.))
                    .children(color_rows.into_iter().enumerate().map(
                        |(row_i, range)| {
                            let row_base = row_i * 10;
                            div()
                                .id(format!("modal-swatch-row-{row_i}"))
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .children(range.into_iter().enumerate().map(|(col_i, idx)| {
                                    let flat_idx = row_base + col_i;
                                    let is_focused = focused_index == Some(flat_idx);
                                    let base_chip = if is_speaker {
                                        t_copy.speaker_accent(idx as u32).border
                                    } else {
                                        t_copy.tag_colors[idx].fg
                                    };
                                    let is_sel = idx == selected_color_idx;
                                    let key = format!("modal-chip-{idx}");
                                    let hov = fades.get(&key).copied().unwrap_or(0.0);
                                    let chip_bg = lerp_rgb(base_chip, 0x000000ff, hov * 0.18);
                                    let chip_border = if is_focused {
                                        t_copy.accent
                                    } else if is_dark {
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
                                        .border(px(if is_focused { 2.0 } else { 1.0 }))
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
            .child(super::render_dashed_divider(t.border_color, 0.0, 0.0))
            // Solid filled icons (24 speaker icons in 3x8 for speakers; 70 space/folder icons in 7x10 otherwise)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(rem(1.))
                    .children(
                        (if is_speaker { SPEAKER_ICONS } else { FILLED_ICONS })
                            .chunks(icon_cols)
                            .enumerate()
                            .map(|(row_i, row)| {
                                div()
                                    .id(format!("icon-row-{row_i}"))
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .gap(rem(1.))
                                    .children(row.iter().enumerate().map(|(col_i, (name, svg_bytes))| {
                                        let flat_idx = color_count + row_i * icon_cols + col_i;
                                        let is_focused = focused_index == Some(flat_idx);
                                        let icon_name = (*name).to_string();
                                        let is_sel = selected_icon == *name;
                                        let root = root.clone();
                                        div()
                                            .id(format!("modal-ic-{name}"))
                                            .w(rem(if is_speaker { 28. } else { 23. }))
                                            .h(rem(if is_speaker { 28. } else { 23. }))
                                            .rounded(rem(if is_speaker { 7. } else { 5. }))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .bg(rgba(if is_sel {
                                                active_tag_bg
                                            } else if is_focused {
                                                t_copy.accent_bg
                                            } else {
                                                0x00000000
                                            }))
                                            .when(is_focused, |el| {
                                                el.border_1().border_color(rgba(t_copy.accent))
                                            })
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
                                                    .w(rem(if is_speaker { 16. } else { 14. }))
                                                    .h(rem(if is_speaker { 16. } else { 14. }))
                                                    .text_color(rgba(active_tag_fg)),
                                            )
                                    }))
                            }),
                    ),
            ),
    )
    .with_priority(1200)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_space_dropdown(
    t: &Theme,
    root: WeakEntity<RootView>,
    spaces: &[SpaceRecord],
    selected_space_id: i64,
    focused_index: Option<usize>,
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
            .children(spaces.iter().enumerate().map(|(i, sp)| {
                let sid = sp.id;
                let is_active = sid == selected_space_id;
                let is_focused = focused_index == Some(i);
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
                    .bg(rgba(if is_active {
                        t_copy.popup_item_active()
                    } else if is_focused {
                        t_copy.popup_item_hover()
                    } else {
                        with_alpha(t_copy.popup_item_hover(), opt_fade)
                    }))
                    .when(is_focused, |el| {
                        el.border_1().border_color(rgba(t_copy.accent))
                    })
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

fn render_template_dropdown(
    t: &Theme,
    root: WeakEntity<RootView>,
    selected_id: &str,
    focused_index: Option<usize>,
    progress: f32,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let active_id = template_by_id(selected_id).id;
    deferred(
        div()
            .id("modal-template-dropdown")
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
            .children(NOTE_TEMPLATES.iter().enumerate().map(|(i, tpl)| {
                let tid = tpl.id;
                let is_active = tid == active_id;
                let is_focused = focused_index == Some(i);
                let opt_key = format!("modal-tpl-opt-{tid}");
                let opt_fade = fades.get(&opt_key).copied().unwrap_or(0.0);
                let root_h = root.clone();
                let root_c = root.clone();
                div()
                    .id(format!("modal-tpl-opt-{tid}"))
                    .h(rem(ENTRY_HEIGHT + 2.0))
                    .px(rem(7.))
                    .rounded(rem(8.))
                    .cursor_pointer()
                    .bg(rgba(if is_active {
                        t_copy.popup_item_active()
                    } else if is_focused {
                        t_copy.popup_item_hover()
                    } else {
                        with_alpha(t_copy.popup_item_hover(), opt_fade)
                    }))
                    .when(is_focused, |el| {
                        el.border_1().border_color(rgba(t_copy.accent))
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(rem(8.))
                    .on_hover(move |hovered, _, cx| {
                        let _ = root_h.update(cx, |r, cx| {
                            r.animate_fade(&opt_key, if *hovered { 1.0 } else { 0.0 }, cx);
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let _ = root_c.update(cx, |r, cx| r.set_modal_template(tid, cx));
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rem(8.))
                            .child(
                                svg()
                                    .data(tpl.icon())
                                    .w(rem(13.5))
                                    .h(rem(13.5))
                                    .flex_shrink_0()
                                    .text_color(rgba(if is_active {
                                        t_copy.text_primary
                                    } else {
                                        t_copy.text_muted
                                    })),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(WEIGHT_MEDIUM)
                                    .text_color(rgba(t_copy.text_primary))
                                    .child(tpl.name),
                            ),
                    )
                    .when(is_active, |row| {
                        row.child(
                            svg()
                                .data(MODAL_CHECK_ICON)
                                .w(rem(13.))
                                .h(rem(13.))
                                .flex_shrink_0()
                                .text_color(rgba(t_copy.text_secondary)),
                        )
                    })
            })),
    )
    .with_priority(1200)
    .into_any_element()
}

pub fn render_delete_confirm_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    modal: &DeleteConfirmModalState,
    focused_control: Option<DeleteModalControl>,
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
            .bg(rgba(with_alpha(
                0x000000ff,
                (if t.is_dark() { 0.22 } else { 0.12 }) * opacity,
            )))
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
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
                    .bg(rgba(t.bg_canvas))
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
                                    .child(modal.heading()),
                            )
                            .child(
                                div()
                                    .id("del-modal-close-btn")
                                    .w(rem(24.))
                                    .h(rem(24.))
                                    .rounded(rem(7.))
                                    .bg(rgba(if focused_control
                                        == Some(DeleteModalControl::CloseButton)
                                    {
                                        t.accent_bg
                                    } else {
                                        with_alpha(t.bg_hover, close_fade)
                                    }))
                                    .when(
                                        focused_control == Some(DeleteModalControl::CloseButton),
                                        |el| el.border_1().border_color(rgba(t.accent)),
                                    )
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
                            .child(modal.message()),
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
                                    .bg(rgba(if focused_control
                                        == Some(DeleteModalControl::CancelButton)
                                    {
                                        t.accent_bg
                                    } else {
                                        lerp_rgb(t.bg_sunken, t.bg_active, cancel_fade)
                                    }))
                                    .border(px(if focused_control
                                        == Some(DeleteModalControl::CancelButton)
                                    {
                                        1.5
                                    } else {
                                        1.0
                                    }))
                                    .border_color(rgba(if focused_control
                                        == Some(DeleteModalControl::CancelButton)
                                    {
                                        t.accent
                                    } else {
                                        lerp_rgb(t.border_color, t.border_strong, cancel_fade)
                                    }))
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
                                    .when(
                                        focused_control == Some(DeleteModalControl::ConfirmButton),
                                        |el| el.border(px(1.5)).border_color(rgba(t.text_primary)),
                                    )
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
    .with_priority(DELETE_CONFIRM_MODAL_PRIORITY)
    .into_any_element()
}

// ---------- Smart Transcript Speaker Reassign / Merge Modal ----------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionSpeakerGroup {
    pub speaker_id: Option<i64>,
    pub label: String,
    pub color_idx: Option<u32>,
    pub is_unknown: bool,
    pub selected_count: usize,
    pub note_total_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeakerMergeTarget {
    SavedSpeaker(i64),
    TranscriptSpeaker { label: String, color_idx: u32 },
    NewSpeaker,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeakerMergeScope {
    SelectedOnly,
    AllMatchingInNote,
    MergeProfilesEverywhere,
}

#[derive(Clone, Debug)]
pub struct SpeakerMergeModalState {
    pub selected_desktop_ids: Vec<i64>,
    pub skipped_mic_count: usize,
    pub groups: Vec<SelectionSpeakerGroup>,
    pub target: SpeakerMergeTarget,
    pub scope: SpeakerMergeScope,
    pub new_speaker_name: TextFieldState,
    pub new_speaker_color_idx: u32,
    pub list_scroll: ScrollHandle,
    pub progress: f32,
    pub closing: bool,
}

impl SpeakerMergeModalState {
    pub fn analyze(
        segments: &[TranscriptSegment],
        selected_ids: &HashSet<i64>,
        speakers: &[SpeakerProfileRecord],
    ) -> Option<Self> {
        let mut selected_desktop_ids = Vec::new();
        let mut skipped_mic_count = 0usize;
        let mut groups: Vec<SelectionSpeakerGroup> = Vec::new();

        for seg in segments {
            if !selected_ids.contains(&seg.id) {
                continue;
            }
            if seg.channel == SpeakerChannel::Mic {
                skipped_mic_count += 1;
                continue;
            }
            selected_desktop_ids.push(seg.id);
            let is_unknown = seg.speaker_color.is_none();
            let label = if is_unknown {
                "Unknown speaker".to_string()
            } else {
                seg.speaker_label.clone()
            };
            let existing = groups.iter_mut().find(|g| {
                if is_unknown {
                    g.is_unknown
                } else if let Some(sid) = seg.speaker_id {
                    g.speaker_id == Some(sid)
                } else {
                    !g.is_unknown && g.speaker_id.is_none() && g.label == label
                }
            });
            if let Some(g) = existing {
                g.selected_count += 1;
            } else {
                groups.push(SelectionSpeakerGroup {
                    speaker_id: if is_unknown { None } else { seg.speaker_id },
                    label,
                    color_idx: seg.speaker_color,
                    is_unknown,
                    selected_count: 1,
                    note_total_count: 0,
                });
            }
        }

        if selected_desktop_ids.is_empty() {
            return None;
        }

        // Count total bubbles in this note for each group
        for seg in segments {
            if seg.channel != SpeakerChannel::Desktop {
                continue;
            }
            let is_unknown = seg.speaker_color.is_none();
            for g in &mut groups {
                let matches = if g.is_unknown {
                    is_unknown
                } else if let Some(sid) = g.speaker_id {
                    !is_unknown && seg.speaker_id == Some(sid)
                } else {
                    !is_unknown && seg.speaker_id.is_none() && seg.speaker_label == g.label
                };
                if matches {
                    g.note_total_count += 1;
                }
            }
        }

        // Sort: saved speakers first (by selected_count desc), then transcript-only speakers, then Unknown
        groups.sort_by(|a, b| {
            let rank = |g: &SelectionSpeakerGroup| -> u8 {
                if g.speaker_id.is_some() {
                    0
                } else if !g.is_unknown {
                    1
                } else {
                    2
                }
            };
            rank(a)
                .cmp(&rank(b))
                .then_with(|| b.selected_count.cmp(&a.selected_count))
        });

        // Pick a smart default target
        let target = if let Some(g) = groups.iter().find(|g| g.speaker_id.is_some()) {
            SpeakerMergeTarget::SavedSpeaker(g.speaker_id.unwrap())
        } else if let Some(g) = groups.iter().find(|g| !g.is_unknown) {
            SpeakerMergeTarget::TranscriptSpeaker {
                label: g.label.clone(),
                color_idx: g.color_idx.unwrap_or(0),
            }
        } else if let Some(sp) = speakers.first() {
            SpeakerMergeTarget::SavedSpeaker(sp.id)
        } else {
            SpeakerMergeTarget::NewSpeaker
        };

        let next_color = (speakers.len() as u32) % (SPEAKER_ACCENT_COUNT as u32);
        let mut state = Self {
            selected_desktop_ids,
            skipped_mic_count,
            groups,
            target,
            scope: SpeakerMergeScope::SelectedOnly,
            new_speaker_name: TextFieldState::default(),
            new_speaker_color_idx: next_color,
            list_scroll: ScrollHandle::new(),
            progress: 0.0,
            closing: false,
        };
        // Pick a smart default scope
        if state.groups.len() >= 2 && state.can_merge_profiles_everywhere() {
            state.scope = SpeakerMergeScope::MergeProfilesEverywhere;
        } else if state.groups.len() >= 2 && state.can_expand_to_note() {
            state.scope = SpeakerMergeScope::AllMatchingInNote;
        }
        Some(state)
    }

    pub fn is_group_same_as_target(&self, g: &SelectionSpeakerGroup) -> bool {
        match &self.target {
            SpeakerMergeTarget::SavedSpeaker(tid) => g.speaker_id == Some(*tid),
            SpeakerMergeTarget::TranscriptSpeaker { label, .. } => {
                !g.is_unknown && g.speaker_id.is_none() && g.label == *label
            }
            SpeakerMergeTarget::Unknown => g.is_unknown,
            SpeakerMergeTarget::NewSpeaker => false,
        }
    }

    pub fn can_expand_to_note(&self) -> bool {
        self.groups.iter().any(|g| {
            !self.is_group_same_as_target(g) && g.note_total_count > g.selected_count
        })
    }

    pub fn can_merge_profiles_everywhere(&self) -> bool {
        let SpeakerMergeTarget::SavedSpeaker(tid) = self.target else {
            return false;
        };
        self.groups
            .iter()
            .any(|g| g.speaker_id.is_some_and(|fid| fid != tid))
    }

    pub fn source_saved_ids_to_merge(&self) -> Vec<i64> {
        let SpeakerMergeTarget::SavedSpeaker(tid) = self.target else {
            return Vec::new();
        };
        self.groups
            .iter()
            .filter_map(|g| g.speaker_id.filter(|&fid| fid != tid))
            .collect()
    }

    pub fn sanitize_scope(&mut self) {
        if self.scope == SpeakerMergeScope::MergeProfilesEverywhere
            && !self.can_merge_profiles_everywhere()
        {
            self.scope = if self.can_expand_to_note() {
                SpeakerMergeScope::AllMatchingInNote
            } else {
                SpeakerMergeScope::SelectedOnly
            };
        }
        if self.scope == SpeakerMergeScope::AllMatchingInNote && !self.can_expand_to_note() {
            self.scope = SpeakerMergeScope::SelectedOnly;
        }
    }

    pub fn affected_note_bubble_count(&self) -> usize {
        match self.scope {
            SpeakerMergeScope::SelectedOnly => self.selected_desktop_ids.len(),
            SpeakerMergeScope::AllMatchingInNote | SpeakerMergeScope::MergeProfilesEverywhere => {
                self.groups
                    .iter()
                    .map(|g| {
                        if self.is_group_same_as_target(g) {
                            g.selected_count
                        } else {
                            g.note_total_count
                        }
                    })
                    .sum()
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_speaker_merge_modal(
    t: &Theme,
    root: WeakEntity<RootView>,
    modal: &SpeakerMergeModalState,
    speakers: &[SpeakerProfileRecord],
    caret_visible: bool,
    scrollbar_dragging: bool,
    focused_control: Option<&SpeakerMergeControl>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let opacity = modal.progress.clamp(0.0, 1.0);
    let eased = opacity * opacity * (3.0 - 2.0 * opacity);
    let close_fade = fades.get("sm-modal-close").copied().unwrap_or(0.0);
    let cancel_fade = fades.get("sm-modal-cancel").copied().unwrap_or(0.0);
    let apply_fade = fades.get("sm-modal-apply").copied().unwrap_or(0.0);
    let new_sp_fade = fades.get("sm-target-new").copied().unwrap_or(0.0);
    let unk_fade = fades.get("sm-target-unk").copied().unwrap_or(0.0);

    let can_expand = modal.can_expand_to_note();
    let can_merge_everywhere = modal.can_merge_profiles_everywhere();
    let affected = modal.affected_note_bubble_count();

    let is_new_target = matches!(modal.target, SpeakerMergeTarget::NewSpeaker);
    let is_unk_target = matches!(modal.target, SpeakerMergeTarget::Unknown);
    let apply_enabled = !is_new_target || !modal.new_speaker_name.as_str().trim().is_empty();

    let target_display_name = match &modal.target {
        SpeakerMergeTarget::SavedSpeaker(tid) => speakers
            .iter()
            .find(|s| s.id == *tid)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Speaker".to_string()),
        SpeakerMergeTarget::TranscriptSpeaker { label, .. } => label.clone(),
        SpeakerMergeTarget::NewSpeaker => {
            let trimmed = modal.new_speaker_name.as_str().trim();
            if trimmed.is_empty() {
                "new speaker".to_string()
            } else {
                trimmed.to_string()
            }
        }
        SpeakerMergeTarget::Unknown => "Unknown speaker".to_string(),
    };

    let apply_label = if is_new_target {
        "Create & assign".to_string()
    } else if is_unk_target {
        "Set as unknown".to_string()
    } else if modal.scope == SpeakerMergeScope::MergeProfilesEverywhere {
        format!("Merge into {target_display_name}")
    } else if modal.scope == SpeakerMergeScope::AllMatchingInNote {
        format!("Merge into {target_display_name}")
    } else {
        format!("Assign to {target_display_name}")
    };

    // Transcript-only named speakers in the current selection (not yet in Speakers tab)
    let transcript_only_targets: Vec<&SelectionSpeakerGroup> = modal
        .groups
        .iter()
        .filter(|g| !g.is_unknown && g.speaker_id.is_none())
        .collect();

    // Put saved speakers that are already in the selection at the top of the saved list
    let mut ordered_saved: Vec<(&SpeakerProfileRecord, bool)> = speakers
        .iter()
        .map(|sp| {
            let in_sel = modal.groups.iter().any(|g| g.speaker_id == Some(sp.id));
            (sp, in_sel)
        })
        .collect();
    ordered_saved.sort_by(|a, b| b.1.cmp(&a.1));

    let scope_options: Vec<(SpeakerMergeScope, String, String, String)> = {
        let mut opts = Vec::new();
        let sel_cnt = modal.selected_desktop_ids.len();
        opts.push((
            SpeakerMergeScope::SelectedOnly,
            "Selected bubbles only".into(),
            "Only updates the bubbles you checked.".into(),
            format!(
                "{sel_cnt} {}",
                if sel_cnt == 1 { "bubble" } else { "bubbles" }
            ),
        ));
        if can_expand {
            let note_cnt: usize = modal
                .groups
                .iter()
                .map(|g| {
                    if modal.is_group_same_as_target(g) {
                        g.selected_count
                    } else {
                        g.note_total_count
                    }
                })
                .sum();
            opts.push((
                SpeakerMergeScope::AllMatchingInNote,
                "All matching in this note".into(),
                "Reassigns every bubble from those speakers in this note.".into(),
                format!(
                    "{note_cnt} {}",
                    if note_cnt == 1 { "bubble" } else { "bubbles" }
                ),
            ));
        }
        if can_merge_everywhere {
            opts.push((
                SpeakerMergeScope::MergeProfilesEverywhere,
                "Merge profiles everywhere".into(),
                "Combines voice clips, updates all past notes, and removes the duplicate.".into(),
                format!(
                    "{affected} {}",
                    if affected == 1 { "bubble" } else { "bubbles" }
                ),
            ));
        }
        opts
    };

    deferred(
        div()
            .id("speaker-merge-modal-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(rgba(with_alpha(
                0x000000ff,
                (if t.is_dark() { 0.22 } else { 0.12 }) * eased,
            )))
            .opacity(eased)
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_move({
                let root = root.clone();
                move |ev: &MouseMoveEvent, _, cx| {
                    if scrollbar_dragging {
                        let _ = root.update(cx, |r, cx| {
                            if ev.pressed_button == Some(MouseButton::Left) {
                                r.update_speaker_merge_scrollbar_drag(ev.position.y.as_f32(), cx);
                            } else {
                                r.end_speaker_merge_scrollbar_drag(cx);
                            }
                        });
                    }
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let root = root.clone();
                move |_, _, cx| {
                    if scrollbar_dragging {
                        let _ = root.update(cx, |r, cx| r.end_speaker_merge_scrollbar_drag(cx));
                    }
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let root = root.clone();
                move |_, _, cx| {
                    let _ = root.update(cx, |r, cx| r.close_speaker_merge_modal(cx));
                    cx.stop_propagation();
                }
            })
            .child(
                div()
                    .id("speaker-merge-modal-card")
                    .occlude()
                    .w(rem(420.))
                    .p(rem(16.))
                    .rounded(rem(14.))
                    .bg(rgba(t.bg_canvas))
                    .border_1()
                    .border_color(rgba(t.border_color))
                    .shadow(vec![t.shadow_lg()])
                    .flex()
                    .flex_col()
                    .gap(rem(12.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Header + speaker breakdown chips (count badge in front with accent border bg)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rem(7.))
                            .child(
                                div()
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
                                            .child("Reassign speakers"),
                                    )
                                    .child(
                                        div()
                                            .id("sm-modal-close-btn")
                                            .w(rem(24.))
                                            .h(rem(24.))
                                            .rounded(rem(7.))
                                            .bg(rgba(if focused_control
                                                == Some(&SpeakerMergeControl::CloseButton)
                                            {
                                                t.accent_bg
                                            } else {
                                                with_alpha(t.bg_hover, close_fade)
                                            }))
                                            .when(
                                                focused_control
                                                    == Some(&SpeakerMergeControl::CloseButton),
                                                |el| el.border_1().border_color(rgba(t.accent)),
                                            )
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_hover({
                                                let root = root.clone();
                                                move |hovered, _, cx| {
                                                    let _ = root.update(cx, |r, cx| {
                                                        r.animate_fade(
                                                            "sm-modal-close",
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
                                                        r.close_speaker_merge_modal(cx);
                                                    });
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
                            // Speaker chips: padded count badge in front (accent border fill) + speaker name
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(rem(5.))
                                    .children(modal.groups.iter().map(|g| {
                                        let name = if g.is_unknown {
                                            "Unknown speaker".to_string()
                                        } else {
                                            g.label.clone()
                                        };
                                        let (chip_bg, chip_bd, chip_fg) =
                                            if let Some(cidx) = g.color_idx {
                                                let acc = t_copy.speaker_accent(cidx);
                                                (acc.bg, acc.border, acc.text)
                                            } else {
                                                (
                                                    t_copy.unknown_speaker.bg,
                                                    t_copy.unknown_speaker.border,
                                                    t_copy.unknown_speaker.text,
                                                )
                                            };
                                        div()
                                            .pl(rem(7.))
                                            .pr(rem(3.))
                                            .py(rem(3.))
                                            .rounded(rem(7.))
                                            .bg(rgba(chip_bg))
                                            .border_1()
                                            .border_color(rgba(chip_bd))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(5.))
                                            .child(
                                                div()
                                                    .font_family(FONT_UI)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_size(rem(11.5))
                                                    .text_color(rgba(chip_fg))
                                                    .child(name),
                                            )
                                            .child(
                                                div()
                                                    .h(rem(17.))
                                                    .min_w(rem(17.))
                                                    .px(rem(if g.selected_count >= 10 { 4.5 } else { 0. }))
                                                    .rounded(rem(4.5))
                                                    .bg(rgba(chip_bd))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .font_family(FONT_UI)
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_size(rem(10.5))
                                                    .line_height(rem(10.5))
                                                    .text_color(rgba(chip_fg))
                                                    .child(g.selected_count.to_string()),
                                            )
                                    })),
                            ),
                    )
                    // Target speaker picker (Create new & Unknown at top, with top/bottom gradient fades + draggable scrollbar)
                    .child({
                        let scroll_y = (-modal.list_scroll.offset().y.as_f32()).max(0.0);
                        let max_y = modal.list_scroll.max_offset().y.as_f32().max(0.0);
                        let vp_h = modal.list_scroll.bounds().size.height.as_f32().max(1.0);
                        let top_fade_op = (scroll_y / 16.0).clamp(0.0, 1.0);
                        let bot_fade_op = ((max_y - scroll_y) / 16.0).clamp(0.0, 1.0);
                        let show_sb = max_y > 1.0 && vp_h > 20.0;
                        let track_h = (vp_h - 8.0).max(16.0);
                        let min_thumb = 20.0_f32.min(track_h);
                        let thumb_h =
                            (track_h * (vp_h / (vp_h + max_y))).clamp(min_thumb, track_h);
                        let thumb_top = 4.0
                            + (track_h - thumb_h)
                                * if max_y > 0.0 {
                                    (scroll_y / max_y).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                        let sb_fade = if scrollbar_dragging {
                            1.0
                        } else {
                            fades.get("sm-list-sb").copied().unwrap_or(0.0)
                        };
                        let track_top_screen = modal.list_scroll.bounds().origin.y.as_f32();

                        div()
                            .flex()
                            .flex_col()
                            .gap(rem(6.))
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(12.))
                                    .text_color(rgba(t.text_primary))
                                    .child("Speaker"),
                            )
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .child(
                                        div()
                                            .id("sm-target-list")
                                            .track_scroll(&modal.list_scroll)
                                            .on_mouse_down(MouseButton::Middle, {
                                                let root_as = root.clone();
                                                let scroll_as = modal.list_scroll.clone();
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
                                            .w_full()
                                            .max_h(rem(196.))
                                            .overflow_y_scroll()
                                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                                            .child(
                                                smooth_scroll_wrapper(
                                                    SmoothScrollId::SpeakerMergeList,
                                                    modal.list_scroll.clone(),
                                                    root.clone(),
                                                )
                                                .when(show_sb, |d| d.pr(rem(12.)))
                                                .flex()
                                                .flex_col()
                                                .gap(rem(4.))
                                                // 1. Create new speaker (top row)
                                                .child({
                                                let is_focused = focused_control
                                                    == Some(&SpeakerMergeControl::Target(
                                                        SpeakerMergeTarget::NewSpeaker,
                                                    ));
                                                let bg = if is_new_target {
                                                    t_copy.bg_elevated
                                                } else if is_focused {
                                                    t_copy.accent_bg
                                                } else {
                                                    lerp_rgb(
                                                        t_copy.bg_canvas,
                                                        t_copy.bg_hover,
                                                        new_sp_fade,
                                                    )
                                                };
                                                let bd = if is_focused {
                                                    t_copy.accent
                                                } else if is_new_target {
                                                    t_copy.border_strong
                                                } else {
                                                    lerp_rgb(
                                                        t_copy.border_subtle,
                                                        t_copy.border_color,
                                                        new_sp_fade,
                                                    )
                                                };
                                                let root_h = root.clone();
                                                let root_c = root.clone();
                                                div()
                                                    .id("sm-opt-new-speaker")
                                                    .w_full()
                                                    .px(rem(8.))
                                                    .py(rem(6.))
                                                    .rounded(rem(8.))
                                                    .bg(rgba(bg))
                                                    .border_1()
                                                    .border_color(rgba(bd))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(8.))
                                                    .on_hover(move |hovered, _, cx| {
                                                        let _ = root_h.update(cx, |r, cx| {
                                                            r.animate_fade(
                                                                "sm-target-new",
                                                                if *hovered { 1.0 } else { 0.0 },
                                                                cx,
                                                            );
                                                        });
                                                    })
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            let _ = root_c.update(cx, |r, cx| {
                                                                r.set_speaker_merge_target(
                                                                    SpeakerMergeTarget::NewSpeaker,
                                                                    cx,
                                                                );
                                                            });
                                                            cx.stop_propagation();
                                                        },
                                                    )
                                                    .child(
                                                        div()
                                                            .w(rem(22.))
                                                            .h(rem(22.))
                                                            .rounded(rem(6.))
                                                            .bg(rgba(t_copy.bg_sunken))
                                                            .border_1()
                                                            .border_color(rgba(t_copy.border_subtle))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .flex_shrink_0()
                                                            .child(
                                                                svg()
                                                                    .data(MODAL_PLUS_THICK_ICON)
                                                                    .w(rem(13.))
                                                                    .h(rem(13.))
                                                                    .text_color(rgba(
                                                                        t_copy.text_primary,
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .font_family(FONT_UI)
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_size(rem(12.5))
                                                            .text_color(rgba(t_copy.text_primary))
                                                            .child("Create new speaker"),
                                                    )
                                            })
                                            // 2. Unknown speaker (second row, same primary text color)
                                            .child({
                                                let is_focused = focused_control
                                                    == Some(&SpeakerMergeControl::Target(
                                                        SpeakerMergeTarget::Unknown,
                                                    ));
                                                let bg = if is_unk_target {
                                                    t_copy.bg_elevated
                                                } else if is_focused {
                                                    t_copy.accent_bg
                                                } else {
                                                    lerp_rgb(
                                                        t_copy.bg_canvas,
                                                        t_copy.bg_hover,
                                                        unk_fade,
                                                    )
                                                };
                                                let bd = if is_focused {
                                                    t_copy.accent
                                                } else if is_unk_target {
                                                    t_copy.border_strong
                                                } else {
                                                    lerp_rgb(
                                                        t_copy.border_subtle,
                                                        t_copy.border_color,
                                                        unk_fade,
                                                    )
                                                };
                                                let root_h = root.clone();
                                                let root_c = root.clone();
                                                div()
                                                    .id("sm-opt-unknown")
                                                    .w_full()
                                                    .px(rem(8.))
                                                    .py(rem(6.))
                                                    .rounded(rem(8.))
                                                    .bg(rgba(bg))
                                                    .border_1()
                                                    .border_color(rgba(bd))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(8.))
                                                    .on_hover(move |hovered, _, cx| {
                                                        let _ = root_h.update(cx, |r, cx| {
                                                            r.animate_fade(
                                                                "sm-target-unk",
                                                                if *hovered { 1.0 } else { 0.0 },
                                                                cx,
                                                            );
                                                        });
                                                    })
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            let _ = root_c.update(cx, |r, cx| {
                                                                r.set_speaker_merge_target(
                                                                    SpeakerMergeTarget::Unknown,
                                                                    cx,
                                                                );
                                                            });
                                                            cx.stop_propagation();
                                                        },
                                                    )
                                                    .child(
                                                        div()
                                                            .w(rem(22.))
                                                            .h(rem(22.))
                                                            .rounded(rem(6.))
                                                            .bg(rgba(t_copy.bg_sunken))
                                                            .border_1()
                                                            .border_color(rgba(t_copy.border_subtle))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .flex_shrink_0()
                                                            .font_family(FONT_UI)
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_size(rem(11.5))
                                                            .text_color(rgba(t_copy.text_primary))
                                                            .child("?"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .font_family(FONT_UI)
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_size(rem(12.5))
                                                            .text_color(rgba(t_copy.text_primary))
                                                            .child("Unknown speaker"),
                                                    )
                                            })
                                            // 3. Saved speakers (in-selection ones first)
                                            .children(ordered_saved.into_iter().map(
                                                |(sp, in_sel)| {
                                                    let sp_id = sp.id;
                                                    let is_sel = modal.target
                                                        == SpeakerMergeTarget::SavedSpeaker(sp_id);
                                                    let is_focused = focused_control
                                                        == Some(&SpeakerMergeControl::Target(
                                                            SpeakerMergeTarget::SavedSpeaker(sp_id),
                                                        ));
                                                    let acc = t_copy.speaker_accent(sp.color_idx);
                                                    let key = format!("sm-tgt-sp-{sp_id}");
                                                    let hov =
                                                        fades.get(&key).copied().unwrap_or(0.0);
                                                    let bg = if is_sel {
                                                        t_copy.bg_elevated
                                                    } else if is_focused {
                                                        t_copy.accent_bg
                                                    } else {
                                                        lerp_rgb(
                                                            t_copy.bg_canvas,
                                                            t_copy.bg_hover,
                                                            hov,
                                                        )
                                                    };
                                                    let bd = if is_focused {
                                                        t_copy.accent
                                                    } else if is_sel {
                                                        t_copy.border_strong
                                                    } else {
                                                        lerp_rgb(
                                                            t_copy.border_subtle,
                                                            t_copy.border_color,
                                                            hov,
                                                        )
                                                    };
                                                    let root_h = root.clone();
                                                    let root_c = root.clone();
                                                    let badge_text = if in_sel {
                                                        "selected".to_string()
                                                    } else {
                                                        format!("{} clips", sp.sample_count)
                                                    };
                                                    div()
                                                        .id(format!("sm-opt-sp-{sp_id}"))
                                                        .w_full()
                                                        .px(rem(8.))
                                                        .py(rem(6.))
                                                        .rounded(rem(8.))
                                                        .bg(rgba(bg))
                                                        .border_1()
                                                        .border_color(rgba(bd))
                                                        .cursor_pointer()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(rem(8.))
                                                        .on_hover(move |hovered, _, cx| {
                                                            let _ = root_h.update(cx, |r, cx| {
                                                                r.animate_fade(
                                                                    &key,
                                                                    if *hovered { 1.0 } else { 0.0 },
                                                                    cx,
                                                                );
                                                            });
                                                        })
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            move |_, _, cx| {
                                                                let _ = root_c.update(cx, |r, cx| {
                                                                    r.set_speaker_merge_target(
                                                                        SpeakerMergeTarget::SavedSpeaker(
                                                                            sp_id,
                                                                        ),
                                                                        cx,
                                                                    );
                                                                });
                                                                cx.stop_propagation();
                                                            },
                                                        )
                                                        .child(
                                                            div()
                                                                .w(rem(22.))
                                                                .h(rem(22.))
                                                                .rounded(rem(6.))
                                                                .bg(rgba(acc.bg))
                                                                .border_1()
                                                                .border_color(rgba(acc.border))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .flex_shrink_0()
                                                                .child(
                                                                    svg()
                                                                        .data(speaker_icon_by_name(
                                                                            &sp.icon,
                                                                        ))
                                                                        .w(rem(13.))
                                                                        .h(rem(13.))
                                                                        .text_color(rgba(acc.text)),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(px(0.))
                                                                .font_family(FONT_UI)
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_size(rem(12.5))
                                                                .text_color(rgba(
                                                                    t_copy.text_primary,
                                                                ))
                                                                .child(sp.name.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .px(rem(5.5))
                                                                .py(rem(1.5))
                                                                .rounded(rem(5.))
                                                                .bg(rgba(t_copy.bg_sunken))
                                                                .font_family(FONT_UI)
                                                                .text_size(rem(10.5))
                                                                .text_color(rgba(if in_sel {
                                                                    t_copy.text_secondary
                                                                } else {
                                                                    t_copy.text_muted
                                                                }))
                                                                .child(badge_text),
                                                        )
                                                },
                                            ))
                                            // 4. Transcript-only named speakers in selection
                                            .children(
                                                transcript_only_targets.into_iter().enumerate().map(
                                                    |(ti, g)| {
                                                        let lbl = g.label.clone();
                                                        let cidx = g.color_idx.unwrap_or(0);
                                                        let is_sel = matches!(
                                                            &modal.target,
                                                            SpeakerMergeTarget::TranscriptSpeaker {
                                                                label,
                                                                ..
                                                            } if *label == lbl
                                                        );
                                                        let is_focused = matches!(
                                                            focused_control,
                                                            Some(SpeakerMergeControl::Target(
                                                                SpeakerMergeTarget::TranscriptSpeaker {
                                                                    label,
                                                                    ..
                                                                }
                                                            )) if *label == lbl
                                                        );
                                                        let acc = t_copy.speaker_accent(cidx);
                                                        let key = format!("sm-tgt-tr-{ti}");
                                                        let hov =
                                                            fades.get(&key).copied().unwrap_or(0.0);
                                                        let bg = if is_sel {
                                                            t_copy.bg_elevated
                                                        } else if is_focused {
                                                            t_copy.accent_bg
                                                        } else {
                                                            lerp_rgb(
                                                                t_copy.bg_canvas,
                                                                t_copy.bg_hover,
                                                                hov,
                                                            )
                                                        };
                                                        let bd = if is_focused {
                                                            t_copy.accent
                                                        } else if is_sel {
                                                            t_copy.border_strong
                                                        } else {
                                                            lerp_rgb(
                                                                t_copy.border_subtle,
                                                                t_copy.border_color,
                                                                hov,
                                                            )
                                                        };
                                                        let root_h = root.clone();
                                                        let root_c = root.clone();
                                                        let lbl_c = lbl.clone();
                                                        div()
                                                            .id(format!("sm-opt-tr-{ti}"))
                                                            .w_full()
                                                            .px(rem(8.))
                                                            .py(rem(6.))
                                                            .rounded(rem(8.))
                                                            .bg(rgba(bg))
                                                            .border_1()
                                                            .border_color(rgba(bd))
                                                            .cursor_pointer()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(rem(8.))
                                                            .on_hover(move |hovered, _, cx| {
                                                                let _ = root_h.update(cx, |r, cx| {
                                                                    r.animate_fade(
                                                                        &key,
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
                                                                    let _ =
                                                                        root_c.update(cx, |r, cx| {
                                                                            r.set_speaker_merge_target(
                                                                                SpeakerMergeTarget::TranscriptSpeaker {
                                                                                    label: lbl_c.clone(),
                                                                                    color_idx: cidx,
                                                                                },
                                                                                cx,
                                                                            );
                                                                        });
                                                                    cx.stop_propagation();
                                                                },
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(rem(22.))
                                                                    .h(rem(22.))
                                                                    .rounded(rem(6.))
                                                                    .bg(rgba(acc.bg))
                                                                    .border_1()
                                                                    .border_color(rgba(acc.border))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .flex_shrink_0()
                                                                    .child(
                                                                        svg()
                                                                            .data(
                                                                                speaker_icon_by_name(
                                                                                    "user",
                                                                                ),
                                                                            )
                                                                            .w(rem(13.))
                                                                            .h(rem(13.))
                                                                            .text_color(rgba(
                                                                                acc.text,
                                                                            )),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w(px(0.))
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(12.5))
                                                                    .text_color(rgba(
                                                                        t_copy.text_primary,
                                                                    ))
                                                                    .child(lbl),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px(rem(5.5))
                                                                    .py(rem(1.5))
                                                                    .rounded(rem(5.))
                                                                    .bg(rgba(t_copy.bg_sunken))
                                                                    .font_family(FONT_UI)
                                                                    .text_size(rem(10.5))
                                                                    .text_color(rgba(
                                                                        t_copy.text_muted,
                                                                    ))
                                                                    .child("note"),
                                                            )
                                                    },
                                                ),
                                            ),
                                            ),
                                    )
                                    // Top gradient fade overlay when scrolled down
                                    .when(top_fade_op > 0.01, |wrap| {
                                        wrap.child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .left_0()
                                                .right(rem(if show_sb { 12. } else { 0. }))
                                                .h(rem(22.))
                                                .opacity(top_fade_op)
                                                .bg(gpui::linear_gradient(
                                                    180.0,
                                                    gpui::linear_color_stop(rgba(t.bg_canvas), 0.0),
                                                    gpui::linear_color_stop(
                                                        rgba(t.bg_canvas & 0xffffff00),
                                                        1.0,
                                                    ),
                                                )),
                                        )
                                    })
                                    // Bottom gradient fade overlay when more items below
                                    .when(bot_fade_op > 0.01, |wrap| {
                                        wrap.child(
                                            div()
                                                .absolute()
                                                .bottom_0()
                                                .left_0()
                                                .right(rem(if show_sb { 12. } else { 0. }))
                                                .h(rem(22.))
                                                .opacity(bot_fade_op)
                                                .bg(gpui::linear_gradient(
                                                    0.0,
                                                    gpui::linear_color_stop(rgba(t.bg_canvas), 0.0),
                                                    gpui::linear_color_stop(
                                                        rgba(t.bg_canvas & 0xffffff00),
                                                        1.0,
                                                    ),
                                                )),
                                        )
                                    })
                                    // Clickable & draggable scrollbar on right edge
                                    .when(show_sb, |wrap| {
                                        let thumb_w = 4.0 + 1.0 * sb_fade;
                                        let thumb_alpha = 0.36 + 0.28 * sb_fade;
                                        let root_sb_h = root.clone();
                                        let root_sb_d = root.clone();
                                        wrap.child(
                                            div()
                                                .id("sm-list-scrollbar")
                                                .absolute()
                                                .top_0()
                                                .bottom_0()
                                                .right_0()
                                                .w(rem(10.))
                                                .cursor_pointer()
                                                .on_hover(move |hovered, _, cx| {
                                                    let _ = root_sb_h.update(cx, |r, cx| {
                                                        r.animate_fade(
                                                            "sm-list-sb",
                                                            if *hovered { 1.0 } else { 0.0 },
                                                            cx,
                                                        );
                                                    });
                                                })
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |ev, _, cx| {
                                                        let click_y = ev.position.y.as_f32();
                                                        let local_y = click_y - track_top_screen;
                                                        let on_thumb = local_y >= thumb_top
                                                            && local_y <= thumb_top + thumb_h;
                                                        let _ = root_sb_d.update(cx, |r, cx| {
                                                            r.begin_speaker_merge_scrollbar_drag(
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
                                                    },
                                                )
                                                .child(
                                                    div()
                                                        .absolute()
                                                        .top(px(thumb_top))
                                                        .right(rem(1.))
                                                        .w(rem(thumb_w))
                                                        .h(px(thumb_h))
                                                        .rounded(rem(3.))
                                                        .bg(rgba(with_alpha(
                                                            t_copy.text_muted,
                                                            thumb_alpha,
                                                        ))),
                                                ),
                                        )
                                    }),
                            )
                    })
                    // Inline new speaker name input when "Create new speaker" is selected
                    .when(is_new_target, |el| {
                        let acc = t_copy.speaker_accent(modal.new_speaker_color_idx);
                        let input_focused = focused_control.is_none()
                            || focused_control
                                == Some(&SpeakerMergeControl::NewSpeakerNameInput);
                        let input_ring = focused_control
                            == Some(&SpeakerMergeControl::NewSpeakerNameInput);
                        el.child(
                            div()
                                .w_full()
                                .h(rem(34.))
                                .px(rem(8.))
                                .rounded(rem(8.))
                                .bg(rgba(t_copy.bg_sunken))
                                .border(px(if input_ring { 1.5 } else { 1.0 }))
                                .border_color(rgba(if input_ring {
                                    t_copy.accent
                                } else {
                                    t_copy.border_color
                                }))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(8.))
                                .child(
                                    div()
                                        .w(rem(22.))
                                        .h(rem(22.))
                                        .rounded(rem(6.))
                                        .bg(rgba(acc.bg))
                                        .border_1()
                                        .border_color(rgba(acc.border))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .flex_shrink_0()
                                        .child(
                                            svg()
                                                .data(speaker_icon_by_name("user"))
                                                .w(rem(13.))
                                                .h(rem(13.))
                                                .text_color(rgba(acc.text)),
                                        ),
                                )
                                .child(render_text_field_content(
                                    "merge-new-speaker-field",
                                    &t_copy,
                                    &modal.new_speaker_name,
                                    "New speaker name",
                                    13.0,
                                    input_focused,
                                    caret_visible,
                                    {
                                        let root = root.clone();
                                        move |x, clicks, shift, window, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.merge_modal_field_mouse_down(
                                                    x, clicks, shift, window, cx,
                                                );
                                            });
                                        }
                                    },
                                    {
                                        let root = root.clone();
                                        move |x, window, cx| {
                                            let _ = root.update(cx, |r, cx| {
                                                r.merge_modal_field_mouse_move(x, window, cx);
                                            });
                                        }
                                    },
                                )),
                        )
                    })
                    // Smart Scope picker (readable descriptions + sans pills, no checkmarks)
                    .when(scope_options.len() > 1, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(rem(5.))
                                .child(
                                    div()
                                        .font_family(FONT_UI)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_size(rem(12.))
                                        .text_color(rgba(t_copy.text_primary))
                                        .child("Scope"),
                                )
                                .children(scope_options.into_iter().enumerate().map(
                                    |(si, (scope_val, title, desc, count_badge))| {
                                        let is_sel = modal.scope == scope_val;
                                        let is_focused = focused_control
                                            == Some(&SpeakerMergeControl::Scope(scope_val));
                                        let key = format!("sm-scope-{si}");
                                        let hov = fades.get(&key).copied().unwrap_or(0.0);
                                        let bg = if is_sel {
                                            t_copy.bg_elevated
                                        } else if is_focused {
                                            t_copy.accent_bg
                                        } else {
                                            lerp_rgb(t_copy.bg_canvas, t_copy.bg_hover, hov)
                                        };
                                        let bd = if is_focused {
                                            t_copy.accent
                                        } else if is_sel {
                                            t_copy.border_strong
                                        } else {
                                            lerp_rgb(
                                                t_copy.border_subtle,
                                                t_copy.border_color,
                                                hov,
                                            )
                                        };
                                        let root_h = root.clone();
                                        let root_c = root.clone();
                                        div()
                                            .id(format!("sm-scope-opt-{si}"))
                                            .w_full()
                                            .px(rem(9.))
                                            .py(rem(7.5))
                                            .rounded(rem(8.))
                                            .bg(rgba(bg))
                                            .border_1()
                                            .border_color(rgba(bd))
                                            .cursor_pointer()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(10.))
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
                                                    r.set_speaker_merge_scope(scope_val, cx);
                                                });
                                                cx.stop_propagation();
                                            })
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .flex()
                                                    .flex_col()
                                                    .gap(rem(2.))
                                                    .child(
                                                        div()
                                                            .font_family(FONT_UI)
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_size(rem(12.5))
                                                            .text_color(rgba(t_copy.text_primary))
                                                            .child(title),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(11.5))
                                                            .line_height(rem(15.))
                                                            .text_color(rgba(t_copy.text_muted))
                                                            .child(desc),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .px(rem(6.5))
                                                    .py(rem(2.))
                                                    .rounded(rem(5.))
                                                    .bg(rgba(t_copy.bg_sunken))
                                                    .flex_shrink_0()
                                                    .font_family(FONT_UI)
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_size(rem(11.))
                                                    .text_color(rgba(t_copy.text_secondary))
                                                    .child(count_badge),
                                            )
                                    },
                                )),
                        )
                    })
                    // Footer buttons (identical to Create/Edit modal)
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
                                    .id("sm-modal-cancel-btn")
                                    .h(rem(28.))
                                    .px(rem(12.))
                                    .rounded(rem(8.))
                                    .bg(rgba(if focused_control
                                        == Some(&SpeakerMergeControl::CancelButton)
                                    {
                                        t.accent_bg
                                    } else {
                                        lerp_rgb(t.bg_sunken, t.bg_active, cancel_fade)
                                    }))
                                    .border(px(if focused_control
                                        == Some(&SpeakerMergeControl::CancelButton)
                                    {
                                        1.5
                                    } else {
                                        1.0
                                    }))
                                    .border_color(rgba(if focused_control
                                        == Some(&SpeakerMergeControl::CancelButton)
                                    {
                                        t.accent
                                    } else {
                                        lerp_rgb(t.border_color, t.border_strong, cancel_fade)
                                    }))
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
                                                    "sm-modal-cancel",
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
                                                r.close_speaker_merge_modal(cx);
                                            });
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("sm-modal-apply-btn")
                                    .h(rem(28.))
                                    .px(rem(14.))
                                    .rounded(rem(8.))
                                    .bg(rgba(if apply_enabled {
                                        lerp_rgb(t.accent, t.bg_elevated, apply_fade * 0.14)
                                    } else {
                                        t.bg_active
                                    }))
                                    .when(
                                        focused_control
                                            == Some(&SpeakerMergeControl::ApplyButton),
                                        |el| {
                                            el.border(px(1.5)).border_color(rgba(if apply_enabled {
                                                t.text_primary
                                            } else {
                                                t.accent
                                            }))
                                        },
                                    )
                                    .when(apply_enabled, |b| {
                                        b.cursor_pointer()
                                            .on_hover({
                                                let root = root.clone();
                                                move |hovered, _, cx| {
                                                    let _ = root.update(cx, |r, cx| {
                                                        r.animate_fade(
                                                            "sm-modal-apply",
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
                                                        r.confirm_speaker_merge_modal(cx);
                                                    });
                                                    cx.stop_propagation();
                                                }
                                            })
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(12.5))
                                    .text_color(rgba(if apply_enabled {
                                        t.bg_elevated
                                    } else {
                                        t.text_muted
                                    }))
                                    .child(apply_label),
                            ),
                    ),
            ),
    )
    .with_priority(1060)
    .into_any_element()
}
