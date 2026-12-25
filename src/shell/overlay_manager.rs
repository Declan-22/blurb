//! Unified overlay stack and focus-trap coordinator for `RootView`.
//!
//! Every modal, dropdown, context menu, and popover pushes a typed [`OverlayEntry`]
//! onto [`OverlayManager`] when opened and pops/removes it immediately on close
//! (even while visual fade-out animations finish). While the stack is non-empty,
//! `RootView::handle_key_down` routes all keystrokes to the topmost overlay and
//! prevents input from leaking to the obscured note editor or title field.

use super::modals::{CreateModalKind, SpeakerMergeScope, SpeakerMergeTarget};
use super::root::FocusTarget;
use super::settings_modal::SettingsTab;

/// Every top-level and nested overlay managed by `RootView`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    AppMenu,
    AppMenuSubmenu { menu_index: usize },
    TabContextMenu,
    SidebarItemMenu,
    EnhancedMenu,
    FolderPicker,
    AudioSettings,
    ModelPicker,
    EventPopover,
    CreateModal,
    CreateModalIconPicker,
    CreateModalSpaceDropdown,
    CreateModalTemplateDropdown,
    DeleteModal,
    SpeakerMergeModal,
    SettingsModal,
}

impl OverlayKind {
    /// Returns true if this overlay is a nested sub-popover of `CreateModal`.
    pub fn is_create_modal_popover(self) -> bool {
        matches!(
            self,
            Self::CreateModalIconPicker
                | Self::CreateModalSpaceDropdown
                | Self::CreateModalTemplateDropdown
        )
    }

    /// Returns true if this overlay is `AppMenu` or one of its submenus.
    pub fn is_app_menu(self) -> bool {
        matches!(self, Self::AppMenu | Self::AppMenuSubmenu { .. })
    }
}

/// One active layer on the overlay stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayEntry {
    pub kind: OverlayKind,
    pub focus_index: usize,
    pub saved_focus: FocusTarget,
}

/// Coordinates overlay stacking, internal focus indices, and `FocusTarget` restoration.
#[derive(Default, Debug, Clone)]
pub struct OverlayManager {
    stack: Vec<OverlayEntry>,
    /// True only after keyboard navigation (`Tab` or menu arrow keys) inside the active overlay;
    /// cleared on overlay open/close and mouse interaction so mouse users never see accent focus rings.
    keyboard_focus_visible: bool,
}

impl OverlayManager {
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            keyboard_focus_visible: false,
        }
    }

    pub fn set_keyboard_focus_visible(&mut self, visible: bool) {
        self.keyboard_focus_visible = visible;
    }

    pub fn is_keyboard_focus_visible(&self) -> bool {
        self.keyboard_focus_visible
    }

    pub fn visual_focus_index_of(&self, kind: OverlayKind) -> Option<usize> {
        if self.keyboard_focus_visible {
            self.focus_index_of(kind)
        } else {
            None
        }
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }

    pub fn top(&self) -> Option<&OverlayEntry> {
        self.stack.last()
    }

    pub fn top_mut(&mut self) -> Option<&mut OverlayEntry> {
        self.stack.last_mut()
    }

    pub fn contains(&self, kind: OverlayKind) -> bool {
        self.stack.iter().any(|e| e.kind == kind)
    }

    pub fn focus_index_of(&self, kind: OverlayKind) -> Option<usize> {
        self.stack
            .iter()
            .rev()
            .find(|e| e.kind == kind)
            .map(|e| e.focus_index)
    }

    pub fn set_focus_index(&mut self, kind: OverlayKind, focus_index: usize) {
        if let Some(entry) = self.stack.iter_mut().rev().find(|e| e.kind == kind) {
            entry.focus_index = focus_index;
        }
    }

    /// Pushes `kind` onto the top of the stack (or moves it to the top if already present).
    /// Preserves the original `saved_focus` from the bottom-most entry when nested overlays push.
    pub fn push(&mut self, kind: OverlayKind, initial_focus: usize, current_focus: FocusTarget) {
        self.keyboard_focus_visible = false;
        let saved_focus = self
            .stack
            .first()
            .map(|e| e.saved_focus)
            .unwrap_or(current_focus);
        if let Some(pos) = self.stack.iter().position(|e| e.kind == kind) {
            let mut entry = self.stack.remove(pos);
            entry.focus_index = initial_focus;
            self.stack.push(entry);
        } else {
            self.stack.push(OverlayEntry {
                kind,
                focus_index: initial_focus,
                saved_focus,
            });
        }
    }

    /// Pops only the topmost overlay entry.
    /// Returns `(popped_entry, Some(saved_focus))` if the stack became empty.
    pub fn pop(&mut self) -> Option<(OverlayEntry, Option<FocusTarget>)> {
        let popped = self.stack.pop()?;
        let restore = if self.stack.is_empty() {
            self.keyboard_focus_visible = false;
            Some(popped.saved_focus)
        } else {
            None
        };
        Some((popped, restore))
    }

    /// Removes all entries matching `predicate`.
    /// Returns `Some(saved_focus)` if the stack was non-empty and is now empty.
    pub fn remove_matching(
        &mut self,
        mut predicate: impl FnMut(OverlayKind) -> bool,
    ) -> Option<FocusTarget> {
        let original_saved = self.stack.first().map(|e| e.saved_focus);
        let before = self.stack.len();
        self.stack.retain(|e| !predicate(e.kind));
        if before > 0 && self.stack.is_empty() {
            self.keyboard_focus_visible = false;
            original_saved
        } else {
            None
        }
    }

    /// Removes a specific overlay kind from the stack.
    /// Returns `Some(saved_focus)` if the stack became empty.
    pub fn remove(&mut self, kind: OverlayKind) -> Option<FocusTarget> {
        self.remove_matching(|k| k == kind)
    }

    /// Clears the entire overlay stack, returning the original `saved_focus` if non-empty.
    pub fn clear(&mut self) -> Option<FocusTarget> {
        let original_saved = self.stack.first().map(|e| e.saved_focus);
        self.stack.clear();
        self.keyboard_focus_visible = false;
        original_saved
    }

    /// Cycles a focus index forward or backward with clean wrap-around.
    pub fn cycle_index(current: usize, len: usize, reverse: bool) -> usize {
        if len == 0 {
            return 0;
        }
        let clamped = current % len;
        if reverse {
            if clamped == 0 { len - 1 } else { clamped - 1 }
        } else {
            (clamped + 1) % len
        }
    }

    /// Moves a linear menu/list index by `delta` with clean wrap-around.
    pub fn step_index(current: usize, len: usize, delta: isize) -> usize {
        if len == 0 {
            return 0;
        }
        let len_i = len as isize;
        let cur_i = (current % len) as isize;
        ((cur_i + delta).rem_euclid(len_i)) as usize
    }
}

// ---------- Ordered Focus Rings for Modals & Popovers ----------

/// Visual reading order for `create_modal` controls (WCAG 2.2 SC 2.4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateModalControl {
    NameInput,
    IconTrigger,
    DescriptionInput,
    SpaceSelect,
    TemplateSelect,
    CancelButton,
    SubmitButton,
    CloseButton,
}

pub fn create_modal_focus_ring(kind: CreateModalKind) -> Vec<CreateModalControl> {
    let mut ring = vec![
        CreateModalControl::NameInput,
        CreateModalControl::IconTrigger,
    ];
    if !matches!(kind, CreateModalKind::Speaker) {
        ring.push(CreateModalControl::DescriptionInput);
    }
    if matches!(kind, CreateModalKind::Folder { .. }) {
        ring.push(CreateModalControl::SpaceSelect);
    }
    if !matches!(kind, CreateModalKind::Speaker) {
        ring.push(CreateModalControl::TemplateSelect);
    }
    ring.push(CreateModalControl::CancelButton);
    ring.push(CreateModalControl::SubmitButton);
    ring.push(CreateModalControl::CloseButton);
    ring
}

/// Visual reading order for `delete_modal` controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteModalControl {
    CancelButton,
    ConfirmButton,
    CloseButton,
}

pub const DELETE_MODAL_RING: &[DeleteModalControl] = &[
    DeleteModalControl::CancelButton,
    DeleteModalControl::ConfirmButton,
    DeleteModalControl::CloseButton,
];

/// Visual reading order for `speaker_merge_modal` controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeakerMergeControl {
    Target(SpeakerMergeTarget),
    NewSpeakerNameInput,
    Scope(SpeakerMergeScope),
    CancelButton,
    ApplyButton,
    CloseButton,
}

/// Visual reading order for `settings_modal` controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsModalControl {
    NavAppearance,
    NavDictionary,
    // Appearance tab controls
    ThemeLight,
    ThemeDark,
    ScaleReset,
    ScaleDec,
    ScaleInc,
    HideTabBarToggle,
    CloseToTrayToggle,
    ReduceMotionSystem,
    ReduceMotionOn,
    ReduceMotionOff,
    // Dictionary tab controls
    DictTermInput,
    DictAddButton,
    DictHintInput,
    DictAliasesInput,
    DictDeleteEntry(i64),
}

pub fn settings_modal_focus_ring(
    tab: SettingsTab,
    is_default_scale: bool,
    dictionary_ids: &[i64],
) -> Vec<SettingsModalControl> {
    let mut ring = vec![
        SettingsModalControl::NavAppearance,
        SettingsModalControl::NavDictionary,
    ];
    match tab {
        SettingsTab::Appearance => {
            ring.push(SettingsModalControl::ThemeLight);
            ring.push(SettingsModalControl::ThemeDark);
            if !is_default_scale {
                ring.push(SettingsModalControl::ScaleReset);
            }
            ring.push(SettingsModalControl::ScaleDec);
            ring.push(SettingsModalControl::ScaleInc);
            ring.push(SettingsModalControl::HideTabBarToggle);
            ring.push(SettingsModalControl::CloseToTrayToggle);
            ring.push(SettingsModalControl::ReduceMotionSystem);
            ring.push(SettingsModalControl::ReduceMotionOn);
            ring.push(SettingsModalControl::ReduceMotionOff);
        }
        SettingsTab::Dictionary => {
            ring.push(SettingsModalControl::DictTermInput);
            ring.push(SettingsModalControl::DictAddButton);
            ring.push(SettingsModalControl::DictHintInput);
            ring.push(SettingsModalControl::DictAliasesInput);
            for &id in dictionary_ids {
                ring.push(SettingsModalControl::DictDeleteEntry(id));
            }
        }
    }
    ring
}

/// Visual reading order for `event_popover` controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventPopoverControl {
    StartDatePill,
    StartTimeDec,
    StartTimeInc,
    EndDatePill,
    EndTimeDec,
    EndTimeInc,
    NowButton,
    PrevMonthButton,
    NextMonthButton,
    CalendarGrid,
    ToggleEndDate,
    ToggleIncludeTime,
    ToggleCheckbox,
    ClearButton,
}

pub fn event_popover_focus_ring(
    has_time: bool,
    has_end_time: bool,
    range_mode: bool,
) -> Vec<EventPopoverControl> {
    let show_end_row = range_mode || (has_time && has_end_time);
    let mut ring = vec![EventPopoverControl::StartDatePill];
    if has_time {
        ring.push(EventPopoverControl::StartTimeDec);
        ring.push(EventPopoverControl::StartTimeInc);
    }
    if show_end_row {
        ring.push(EventPopoverControl::EndDatePill);
        if has_time && has_end_time {
            ring.push(EventPopoverControl::EndTimeDec);
            ring.push(EventPopoverControl::EndTimeInc);
        }
    }
    ring.extend_from_slice(&[
        EventPopoverControl::NowButton,
        EventPopoverControl::PrevMonthButton,
        EventPopoverControl::NextMonthButton,
        EventPopoverControl::CalendarGrid,
        EventPopoverControl::ToggleEndDate,
        EventPopoverControl::ToggleIncludeTime,
        EventPopoverControl::ToggleCheckbox,
        EventPopoverControl::ClearButton,
    ]);
    ring
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_push_pop_and_nested_restore() {
        let mut mgr = OverlayManager::new();
        assert!(mgr.is_empty());

        mgr.push(OverlayKind::CreateModal, 0, FocusTarget::Title);
        assert_eq!(mgr.len(), 1);
        assert_eq!(mgr.top().unwrap().kind, OverlayKind::CreateModal);

        mgr.push(OverlayKind::CreateModalIconPicker, 3, FocusTarget::Notes);
        assert_eq!(mgr.len(), 2);
        assert_eq!(mgr.top().unwrap().kind, OverlayKind::CreateModalIconPicker);

        // Popping nested sub-popover does not restore yet
        let (popped, restore) = mgr.pop().unwrap();
        assert_eq!(popped.kind, OverlayKind::CreateModalIconPicker);
        assert!(restore.is_none());
        assert_eq!(mgr.top().unwrap().kind, OverlayKind::CreateModal);

        // Popping last overlay restores the original pre-overlay FocusTarget::Title
        let (popped, restore) = mgr.pop().unwrap();
        assert_eq!(popped.kind, OverlayKind::CreateModal);
        assert_eq!(restore, Some(FocusTarget::Title));
        assert!(mgr.is_empty());
    }

    #[test]
    fn cycle_and_step_wrap_cleanly() {
        assert_eq!(OverlayManager::cycle_index(0, 4, false), 1);
        assert_eq!(OverlayManager::cycle_index(3, 4, false), 0);
        assert_eq!(OverlayManager::cycle_index(0, 4, true), 3);
        assert_eq!(OverlayManager::cycle_index(2, 4, true), 1);
        assert_eq!(OverlayManager::step_index(0, 3, -1), 2);
        assert_eq!(OverlayManager::step_index(2, 3, 1), 0);
    }

    #[test]
    fn create_modal_ring_matches_visual_order() {
        let folder_ring = create_modal_focus_ring(CreateModalKind::Folder { space_id: 1 });
        assert_eq!(
            folder_ring,
            vec![
                CreateModalControl::NameInput,
                CreateModalControl::IconTrigger,
                CreateModalControl::DescriptionInput,
                CreateModalControl::SpaceSelect,
                CreateModalControl::TemplateSelect,
                CreateModalControl::CancelButton,
                CreateModalControl::SubmitButton,
                CreateModalControl::CloseButton,
            ]
        );
        let speaker_ring = create_modal_focus_ring(CreateModalKind::Speaker);
        assert_eq!(
            speaker_ring,
            vec![
                CreateModalControl::NameInput,
                CreateModalControl::IconTrigger,
                CreateModalControl::CancelButton,
                CreateModalControl::SubmitButton,
                CreateModalControl::CloseButton,
            ]
        );
    }

    #[test]
    fn settings_modal_appearance_ring_includes_reduce_motion_controls() {
        let ring = settings_modal_focus_ring(SettingsTab::Appearance, true, &[]);
        assert_eq!(
            ring,
            vec![
                SettingsModalControl::NavAppearance,
                SettingsModalControl::NavDictionary,
                SettingsModalControl::ThemeLight,
                SettingsModalControl::ThemeDark,
                SettingsModalControl::ScaleDec,
                SettingsModalControl::ScaleInc,
                SettingsModalControl::HideTabBarToggle,
                SettingsModalControl::CloseToTrayToggle,
                SettingsModalControl::ReduceMotionSystem,
                SettingsModalControl::ReduceMotionOn,
                SettingsModalControl::ReduceMotionOff,
            ]
        );
    }
}
