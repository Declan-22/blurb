//! RootView: coordinates Peeklet-identical TopBar + draggable/pinnable note TabBar,
//! Peeklet `dropdown.rs` AppMenu & `context_menu.rs` tab right-click menu,
//! collapsible sidebar (Home, Models, Spaces -> Folders), meeting view with live block editor,
//! and floating collapsible transcript card.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Local;
use gpui::{
    AnyElement, Bounds, ClipboardItem, Context, FocusHandle, FontWeight, KeyDownEvent,
    MouseButton, MouseMoveEvent, Point, Render, ScrollHandle, Window, canvas, deferred, div, fill,
    point, prelude::*, px, rgba, size as gpui_size, svg,
};

use super::chrome::{TOP_BAR_CONTROL_CLUSTER_WIDTH, TopBar};
use super::context_menu::{ContextMenuEntry, ContextMenuItem, render_context_menu};
use super::dropdown::{AppMenu, ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::modals::{
    CreateModalField, CreateModalKind, CreateModalState, render_create_modal,
};
use super::note_editor::{
    NoteDoc, SlashCommand, SlashMenuState, col_for_pos_in_block, render_block_editor,
    render_enhanced_view, shape_text_line,
};
use super::pages::{CollectionKind, render_collection_page, render_models_page};
use super::sidebar::{
    SIDEBAR_WIDTH, SidebarItemMenu, SidebarMenuTarget, render_sidebar, render_sidebar_item_menu,
};
use super::transcript_card::{
    DEFAULT_TRANSCRIPT_RAIL_WIDTH, MAX_TRANSCRIPT_RAIL_WIDTH, MIN_TRANSCRIPT_RAIL_WIDTH,
    render_live_waveform, render_transcript_rail,
};
use super::tooltip::render_anchored_tooltip;
use crate::enhance::{EnhanceEvent, EnhanceSession};
use crate::icons::{
    ICON_CHEVRON_DOWN, ICON_FOLDER, ICON_LINES, ICON_PLAY, ICON_REGENERATE, ICON_SPARK, ICON_STOP,
    ICON_TRANSCRIPT, icon_by_name,
};
use crate::models::{self, DownloadProgress, PARAKEET_V3_ID, QWEN3_0_6B_ID};
use crate::persist::{
    FolderRecord, MeetingRecord, SpaceRecord, SpeakerChannel, Store, TabRecord, TabTarget,
    TranscriptSegment,
};
use crate::theme::{self, FONT_SERIF, FONT_UI, Theme, ThemeMode, WEIGHT_MEDIUM, rem, with_alpha};
use crate::transcribe::{RecordingSession, TranscriptEvent};

pub const TAB_FALLBACK_WIDTH: f32 = 128.0;

#[derive(Clone)]
pub struct NoteTab {
    pub meeting_id: i64,
    pub title: String,
    pub pinned: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct TabReorderDrag {
    pub tab_id: i64,
    pub origin_x: f32,
    pub offset_x: f32,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteViewMode {
    MyNotes,
    Enhanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusTarget {
    Title,
    Notes,
    TranscriptSearch,
}

pub struct RootView {
    pub focus: FocusHandle,
    store: Store,
    spaces: Vec<SpaceRecord>,
    folders: Vec<FolderRecord>,
    meetings: Vec<MeetingRecord>,

    /// Open meeting note tabs (strictly notes only — identical to Peeklet's tab model).
    tabs: Vec<NoteTab>,
    active_tab: usize,
    /// When viewing a sidebar page (Home, Models, Space, Folder) instead of a note tab.
    active_page: Option<TabTarget>,

    // Peeklet-identical tab bar state
    pub hovered_tab: Option<i64>,
    pub hovered_pin_tab: Option<i64>,
    pub hovered_close_tab: Option<i64>,
    pub tab_scroll_offset: f32,
    tab_scroll_target: f32,
    tab_scroll_animating: bool,
    tab_scroll_drag: Option<(f32, f32)>,
    pub tab_reorder: Option<TabReorderDrag>,
    pub tab_slide_offsets: HashMap<i64, f32>,
    tab_slide_animating: bool,
    pub tab_widths: Rc<RefCell<HashMap<i64, f32>>>,
    pub tab_viewport_width: Rc<Cell<f32>>,

    // Peeklet-identical AppMenu (`dropdown.rs`) & ContextMenu (`context_menu.rs`) state
    pub menu_open: bool,
    pub active_menu: Option<usize>,
    pub hovered_entry: Option<usize>,
    menu_animation: f32,
    cursor_history: Vec<(Point<gpui::Pixels>, Instant)>,
    tab_context_menu: Option<(i64, f32, f32)>,
    tab_context_menu_progress: f32,

    // Smooth hover fade tweens (Peeklet pattern)
    fades: HashMap<String, f32>,
    fade_targets: HashMap<String, f32>,
    fade_animating: bool,

    sidebar_open: bool,
    sidebar_progress: f32,
    sidebar_target: f32,
    sidebar_animating: bool,
    collapsed_spaces: HashSet<i64>,
    folder_picker_open: bool,
    enhanced_menu_open: bool,
    icon_picker_open: bool,
    create_modal: Option<CreateModalState>,
    sidebar_item_menu: Option<SidebarItemMenu>,
    sidebar_item_menu_progress: f32,

    // Peeklet-identical delayed + fade-in tooltip state
    toolbar_tooltip_hover: Option<String>,
    pub toolbar_tooltip_display: Option<String>,
    toolbar_tooltip_visible: Option<String>,
    toolbar_tooltip_suppressed: Option<String>,
    toolbar_tooltip_warm: bool,
    toolbar_tooltip_gen: u64,
    toolbar_tooltip_cool_gen: u64,
    pub toolbar_tooltip_progress: f32,
    toolbar_tooltip_animating: bool,

    // Active meeting state
    active_meeting_id: Option<i64>,
    note_doc: NoteDoc,
    note_selecting: bool,
    slash_menu: Option<SlashMenuState>,
    block_text_bounds: Rc<RefCell<HashMap<usize, (f32, f32, f32, f32)>>>,
    title_cursor: usize,
    title_anchor: Option<usize>,
    title_selecting: bool,
    title_origin_x: Rc<Cell<f32>>,
    undo_stack: Vec<String>,
    redo_stack: Vec<String>,
    view_mode: NoteViewMode,
    view_mode_progress: f32,
    view_mode_target: f32,
    view_mode_animating: bool,
    focus_target: FocusTarget,
    // Peeklet-identical 530ms blinking cursor state
    caret_blink_epoch: Instant,
    last_caret_visible: bool,
    blink_started: bool,
    segments: Vec<TranscriptSegment>,
    transcript_expanded: bool,
    transcript_progress: f32,
    transcript_target: f32,
    transcript_animating: bool,
    note_col_width: f32,
    transcript_rail_width: f32,
    /// `(origin_mouse_x, origin_note_width, origin_rail_width)` while dragging the divider between notes and transcript.
    transcript_resize_drag: Option<(f32, f32, f32)>,
    recording_meeting_id: Option<i64>,
    sticky_pill_meeting_id: Option<i64>,
    recording_session: Option<RecordingSession>,
    recording_status: Option<String>,
    recording_active_channel: Option<SpeakerChannel>,
    recording_partial: Option<(SpeakerChannel, String)>,
    recording_anim_epoch: Instant,
    audio_level: f32,
    transcript_search_open: bool,
    transcript_search_progress: f32,
    transcript_search_target: f32,
    transcript_search_animating: bool,
    transcript_search_query: String,
    transcript_scroll: ScrollHandle,
    /// `(origin_mouse_y, origin_scroll_y, track_travel, max_scroll_y)` while dragging the transcript scrollbar thumb.
    transcript_scrollbar_drag: Option<(f32, f32, f32, f32)>,
    audio_settings_open: bool,
    model_picker_open: bool,
    transcript_popover_progress: f32,
    audio_inputs: Vec<String>,
    audio_outputs: Vec<String>,
    selected_input_device: Option<String>,
    selected_output_device: Option<String>,

    // Persisted model selections & download state
    selected_asr: String,
    selected_llm: String,
    model_download: Option<Arc<Mutex<DownloadProgress>>>,
    model_download_snapshot: Option<DownloadProgress>,

    // On-demand local AI note enhancement session (dropped immediately on completion)
    enhance_session: Option<EnhanceSession>,
    enhance_status: Option<String>,
    hovered_enhanced_bullet: Option<usize>,
    enhanced_doc: NoteDoc,
    enhanced_from_user: Vec<bool>,
    enhanced_grounded: Vec<Option<crate::enhance::GroundedQuote>>,
    enhanced_selecting: bool,
    enhanced_text_bounds: Rc<RefCell<HashMap<usize, (f32, f32, f32, f32)>>>,
}

impl RootView {
    pub fn new(cx: &mut Context<Self>, store: Store) -> Self {
        let spaces = store.spaces();
        let folders = store.folders();
        let meetings = store.meetings();

        let tabs: Vec<NoteTab> = store
            .tabs()
            .into_iter()
            .filter_map(|t| match t.target {
                TabTarget::Meeting(mid) => meetings.iter().find(|m| m.id == mid).map(|m| NoteTab {
                    meeting_id: mid,
                    title: if m.title.trim().is_empty() {
                        "Untitled meeting".into()
                    } else {
                        m.title.clone()
                    },
                    pinned: t.pinned,
                }),
                _ => None,
            })
            .collect();

        let active_page = if tabs.is_empty() {
            Some(TabTarget::Home)
        } else {
            None
        };
        let sidebar_open = store.get("ui.sidebar_open").as_deref() != Some("false");
        let selected_asr = store
            .get("model.asr")
            .unwrap_or_else(|| PARAKEET_V3_ID.to_string());
        let selected_llm = store
            .get("model.llm")
            .filter(|id| !models::files_for_model(id).is_empty())
            .unwrap_or_else(|| QWEN3_0_6B_ID.to_string());
        let selected_input_device = store
            .get("audio.input_device")
            .filter(|s| !s.trim().is_empty());
        let selected_output_device = store
            .get("audio.output_device")
            .filter(|s| !s.trim().is_empty());

        let mut view = Self {
            focus: cx.focus_handle(),
            store,
            spaces,
            folders,
            meetings,
            tabs,
            active_tab: 0,
            active_page,
            hovered_tab: None,
            hovered_pin_tab: None,
            hovered_close_tab: None,
            tab_scroll_offset: 0.0,
            tab_scroll_target: 0.0,
            tab_scroll_animating: false,
            tab_scroll_drag: None,
            tab_reorder: None,
            tab_slide_offsets: HashMap::new(),
            tab_slide_animating: false,
            tab_widths: Rc::new(RefCell::new(HashMap::new())),
            tab_viewport_width: Rc::new(Cell::new(0.0)),
            menu_open: false,
            active_menu: None,
            hovered_entry: None,
            menu_animation: 0.0,
            cursor_history: Vec::new(),
            tab_context_menu: None,
            tab_context_menu_progress: 0.0,
            fades: HashMap::new(),
            fade_targets: HashMap::new(),
            fade_animating: false,
            sidebar_open,
            sidebar_progress: if sidebar_open { 1.0 } else { 0.0 },
            sidebar_target: if sidebar_open { 1.0 } else { 0.0 },
            sidebar_animating: false,
            collapsed_spaces: HashSet::new(),
            folder_picker_open: false,
            enhanced_menu_open: false,
            icon_picker_open: false,
            create_modal: None,
            sidebar_item_menu: None,
            sidebar_item_menu_progress: 0.0,
            toolbar_tooltip_hover: None,
            toolbar_tooltip_display: None,
            toolbar_tooltip_visible: None,
            toolbar_tooltip_suppressed: None,
            toolbar_tooltip_warm: false,
            toolbar_tooltip_gen: 0,
            toolbar_tooltip_cool_gen: 0,
            toolbar_tooltip_progress: 0.0,
            toolbar_tooltip_animating: false,
            active_meeting_id: None,
            note_doc: NoteDoc::from_markdown(""),
            note_selecting: false,
            slash_menu: None,
            block_text_bounds: Rc::new(RefCell::new(HashMap::new())),
            title_cursor: 0,
            title_anchor: None,
            title_selecting: false,
            title_origin_x: Rc::new(Cell::new(0.0)),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            view_mode: NoteViewMode::MyNotes,
            view_mode_progress: 0.0,
            view_mode_target: 0.0,
            view_mode_animating: false,
            focus_target: FocusTarget::Notes,
            caret_blink_epoch: Instant::now(),
            last_caret_visible: true,
            blink_started: false,
            segments: Vec::new(),
            transcript_expanded: false,
            transcript_progress: 0.0,
            transcript_target: 0.0,
            transcript_animating: false,
            note_col_width: 560.0,
            transcript_rail_width: DEFAULT_TRANSCRIPT_RAIL_WIDTH,
            transcript_resize_drag: None,
            recording_meeting_id: None,
            sticky_pill_meeting_id: None,
            recording_session: None,
            recording_status: None,
            recording_active_channel: None,
            recording_partial: None,
            recording_anim_epoch: Instant::now(),
            audio_level: 0.0,
            transcript_search_open: false,
            transcript_search_progress: 0.0,
            transcript_search_target: 0.0,
            transcript_search_animating: false,
            transcript_search_query: String::new(),
            transcript_scroll: ScrollHandle::new(),
            transcript_scrollbar_drag: None,
            audio_settings_open: false,
            model_picker_open: false,
            transcript_popover_progress: 0.0,
            audio_inputs: Vec::new(),
            audio_outputs: Vec::new(),
            selected_input_device,
            selected_output_device,
            selected_asr,
            selected_llm,
            model_download: None,
            model_download_snapshot: None,
            enhance_session: None,
            enhance_status: None,
            hovered_enhanced_bullet: None,
            enhanced_doc: NoteDoc::from_markdown(""),
            enhanced_from_user: Vec::new(),
            enhanced_grounded: Vec::new(),
            enhanced_selecting: false,
            enhanced_text_bounds: Rc::new(RefCell::new(HashMap::new())),
        };
        view.sync_active_meeting();
        view
    }

    fn current_target(&self) -> Option<TabTarget> {
        self.active_page
            .or_else(|| self.tabs.get(self.active_tab).map(|t| TabTarget::Meeting(t.meeting_id)))
    }

    fn commit_placeholder_title_if_empty(&mut self) {
        let Some(mid) = self.active_meeting_id else {
            return;
        };
        let needs_commit = self
            .meetings
            .iter()
            .find(|m| m.id == mid)
            .is_some_and(|m| m.title.trim().is_empty());
        if needs_commit {
            if let Some(m) = self.meetings.iter_mut().find(|m| m.id == mid) {
                m.title = "Untitled meeting".into();
            }
            self.store.update_meeting_title(mid, "Untitled meeting");
            self.sync_tab_title_for(mid, "Untitled meeting");
            self.title_cursor = "Untitled meeting".len();
            self.title_anchor = None;
        }
    }

    fn sync_active_meeting(&mut self) {
        let target = self.current_target();
        if let Some(TabTarget::Meeting(mid)) = target {
            if self.active_meeting_id != Some(mid) {
                self.commit_placeholder_title_if_empty();
                self.active_meeting_id = Some(mid);
                self.block_text_bounds.borrow_mut().clear();
                self.enhanced_text_bounds.borrow_mut().clear();
                self.enhanced_selecting = false;
                if let Some(m) = self.meetings.iter().find(|m| m.id == mid) {
                    self.note_doc = NoteDoc::from_markdown(&m.raw_notes);
                    self.enhanced_doc = NoteDoc::from_enhanced_markdown(&m.enhanced_notes);
                    self.title_cursor = m.title.chars().count();
                } else {
                    self.note_doc = NoteDoc::from_markdown("");
                    self.enhanced_doc = NoteDoc::from_enhanced_markdown("");
                    self.title_cursor = 0;
                }
                self.title_anchor = None;
                self.title_selecting = false;
                self.slash_menu = None;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.clear_fades_with_prefix("chk-");
                self.segments = self.store.segments_for_meeting(mid);
                self.refresh_enhanced_caches();
                self.view_mode = NoteViewMode::MyNotes;
                self.view_mode_progress = 0.0;
                self.view_mode_target = 0.0;
                self.focus_target = FocusTarget::Notes;
                self.reset_caret_blink();
                self.transcript_search_open = false;
                self.transcript_search_query.clear();
                self.folder_picker_open = false;
            }
        } else {
            self.active_meeting_id = None;
            self.folder_picker_open = false;
        }
    }

    fn refresh_enhanced_caches(&mut self) {
        self.enhanced_from_user = self
            .enhanced_doc
            .blocks
            .iter()
            .map(|b| super::note_editor::is_from_user_notes(&b.text, &self.note_doc))
            .collect();
        self.enhanced_grounded = self
            .enhanced_doc
            .blocks
            .iter()
            .map(|b| {
                if b.kind.heading_level() == 0 && !b.text.trim().is_empty() {
                    crate::enhance::ground_bullet(&b.text, &self.segments)
                } else {
                    None
                }
            })
            .collect();
    }

    fn persist_tabs(&self) {
        let records: Vec<TabRecord> = self
            .tabs
            .iter()
            .map(|t| TabRecord {
                target: TabTarget::Meeting(t.meeting_id),
                pinned: t.pinned,
            })
            .collect();
        self.store.set_tabs(&records);
    }

    // ---------- Peeklet Fade Tweens ----------

    pub fn fade(&self, key: &str) -> f32 {
        self.fades.get(key).copied().unwrap_or(0.0)
    }

    pub fn fade_opt(&self, key: &str) -> Option<f32> {
        self.fades.get(key).copied()
    }

    pub fn animate_fade(&mut self, key: &str, target: f32, cx: &mut Context<Self>) {
        self.fade_targets.insert(key.to_string(), target);
        if self.fade_animating {
            return;
        }
        self.fade_animating = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        let mut any_active = false;
                        let keys: Vec<String> = root.fade_targets.keys().cloned().collect();
                        for k in keys {
                            let target = root.fade_targets[&k];
                            let cur = root.fades.get(&k).copied().unwrap_or(0.0);
                            let diff = target - cur;
                            if diff.abs() < 0.02 {
                                if target == 0.0 {
                                    root.fades.remove(&k);
                                    root.fade_targets.remove(&k);
                                } else {
                                    root.fades.insert(k.clone(), target);
                                    root.fade_targets.remove(&k);
                                }
                            } else {
                                root.fades.insert(k.clone(), cur + diff * 0.44);
                                any_active = true;
                            }
                        }
                        if !any_active {
                            root.fade_animating = false;
                            done = true;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    fn clear_fades_with_prefix(&mut self, prefix: &str) {
        self.fades.retain(|k, _| !k.starts_with(prefix));
        self.fade_targets.retain(|k, _| !k.starts_with(prefix));
    }

    // ---------- Peeklet AppMenu (`dropdown.rs`) ----------

    pub fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_open {
            self.close_menu(cx);
        } else {
            self.tab_context_menu = None;
            self.folder_picker_open = false;
            self.menu_open = true;
            self.active_menu = None;
            self.hovered_entry = None;
            self.menu_animation = 0.0;
            cx.notify();
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(12))
                        .await;
                    let mut done = false;
                    let alive = this
                        .update(cx, |root, cx| {
                            if !root.menu_open {
                                done = true;
                                return;
                            }
                            let delta = 1.0 - root.menu_animation;
                            if delta.abs() < 0.01 {
                                root.menu_animation = 1.0;
                                done = true;
                            } else {
                                root.menu_animation += delta * 0.34;
                            }
                            cx.notify();
                        })
                        .is_ok();
                    if !alive || done {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_open {
            self.menu_open = false;
            self.active_menu = None;
            self.hovered_entry = None;
            self.menu_animation = 0.0;
            self.clear_fades_with_prefix("menu-entry-");
            self.clear_fades_with_prefix("submenu-");
            cx.notify();
        }
    }

    pub fn set_active_menu(&mut self, idx: Option<usize>, cx: &mut Context<Self>) {
        if self.active_menu != idx {
            self.active_menu = idx;
            self.clear_fades_with_prefix("submenu-");
            cx.notify();
        }
    }

    pub fn record_cursor(&mut self, pos: Point<gpui::Pixels>) {
        let now = Instant::now();
        self.cursor_history.push((pos, now));
        if self.cursor_history.len() > 8 {
            self.cursor_history.remove(0);
        }
    }

    pub fn cursor_velocity(&self) -> (f32, f32) {
        if self.cursor_history.len() < 2 {
            return (0.0, 0.0);
        }
        let (p0, t0) = self.cursor_history[0];
        let (p1, t1) = self.cursor_history[self.cursor_history.len() - 1];
        let dt = (t1 - t0).as_secs_f32().max(0.001) * 1000.0;
        ((f32::from(p1.x) - f32::from(p0.x)) / dt, (f32::from(p1.y) - f32::from(p0.y)) / dt)
    }

    // ---------- Peeklet TabBar Methods (Scroll, Drag-Reorder, Pin, Right-Click Menu) ----------

    pub fn left_occupancy(&self) -> f32 {
        (SIDEBAR_WIDTH * self.sidebar_progress).max(TOP_BAR_CONTROL_CLUSTER_WIDTH)
    }

    fn tab_width_of(&self, tab_id: i64) -> f32 {
        self.tab_widths
            .borrow()
            .get(&tab_id)
            .copied()
            .unwrap_or(TAB_FALLBACK_WIDTH)
    }

    pub fn total_tabs_width(&self) -> f32 {
        let map = self.tab_widths.borrow();
        16.0 + self
            .tabs
            .iter()
            .map(|t| map.get(&t.meeting_id).copied().unwrap_or(TAB_FALLBACK_WIDTH))
            .sum::<f32>()
    }

    fn max_tab_scroll(&self, viewport_w: f32) -> f32 {
        (self.total_tabs_width() - viewport_w).max(0.0)
    }

    pub fn scroll_tabs(&mut self, delta: f32, viewport_w: f32, cx: &mut Context<Self>) {
        self.tab_scroll_animating = false;
        let max = self.max_tab_scroll(viewport_w);
        let next = (self.tab_scroll_offset + delta).clamp(0.0, max);
        if (next - self.tab_scroll_offset).abs() > 0.01 {
            self.tab_scroll_offset = next;
            self.tab_scroll_target = next;
            cx.notify();
        }
    }

    pub fn begin_tab_scroll(&mut self, x: f32) {
        self.tab_scroll_animating = false;
        self.tab_scroll_drag = Some((x, self.tab_scroll_offset));
    }

    /// Smoothly animates `tab_scroll_offset` so `tab_id` (if unpinned) lands centered
    /// within the visible unpinned portion of `#tab-viewport`, clamped to `[0, max_scroll]`.
    fn animate_center_tab(&mut self, tab_id: i64, cx: &mut Context<Self>) {
        let Some(idx) = self.tabs.iter().position(|t| t.meeting_id == tab_id) else {
            return;
        };
        if self.tabs[idx].pinned {
            return;
        }
        let vp_w = self.tab_viewport_width.get();
        if vp_w <= 1.0 {
            return;
        }
        let map = self.tab_widths.borrow();
        let mut pinned_w = 0.0_f32;
        let mut unpinned_left = 0.0_f32;
        for (i, t) in self.tabs.iter().enumerate() {
            let w = map.get(&t.meeting_id).copied().unwrap_or(TAB_FALLBACK_WIDTH);
            if t.pinned {
                pinned_w += w;
            } else if i < idx {
                unpinned_left += w;
            }
        }
        let tab_w = map.get(&tab_id).copied().unwrap_or(TAB_FALLBACK_WIDTH);
        drop(map);

        let visible_unpinned_w = (vp_w - pinned_w).max(80.0);
        let tab_center = unpinned_left + tab_w * 0.5;
        let max_scroll = self.max_tab_scroll(vp_w);
        let target = (tab_center - visible_unpinned_w * 0.5).clamp(0.0, max_scroll);

        self.tab_scroll_target = target;
        if (self.tab_scroll_offset - target).abs() < 0.5 {
            self.tab_scroll_offset = target;
            return;
        }
        if self.tab_scroll_animating {
            return;
        }
        self.tab_scroll_animating = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        if !root.tab_scroll_animating {
                            done = true;
                            return;
                        }
                        let delta = root.tab_scroll_target - root.tab_scroll_offset;
                        if delta.abs() < 0.5 {
                            root.tab_scroll_offset = root.tab_scroll_target;
                            root.tab_scroll_animating = false;
                            done = true;
                        } else {
                            root.tab_scroll_offset += delta * 0.24;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn update_tab_scroll(&mut self, x: f32, viewport_w: f32, cx: &mut Context<Self>) {
        let Some((start_x, start_offset)) = self.tab_scroll_drag else {
            return;
        };
        let max = self.max_tab_scroll(viewport_w);
        self.tab_scroll_offset = (start_offset + start_x - x).clamp(0.0, max);
        cx.notify();
    }

    pub fn end_tab_scroll(&mut self, cx: &mut Context<Self>) {
        if self.tab_scroll_drag.take().is_some() {
            cx.notify();
        }
    }

    pub fn set_hovered_tab(&mut self, id: Option<i64>, cx: &mut Context<Self>) {
        if self.hovered_tab != id {
            self.hovered_tab = id;
            cx.notify();
        }
    }

    pub fn clear_hovered_tab(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.hovered_tab == Some(id) {
            self.hovered_tab = None;
            cx.notify();
        }
    }

    pub fn activate_tab(&mut self, tab_id: i64, cx: &mut Context<Self>) {
        if let Some(idx) = self.tabs.iter().position(|t| t.meeting_id == tab_id) {
            self.active_tab = idx;
            self.active_page = None;
            self.menu_open = false;
            self.icon_picker_open = false;
            self.sync_active_meeting();
            self.animate_center_tab(tab_id, cx);
            cx.notify();
        }
    }

    pub fn begin_tab_reorder(&mut self, tab_id: i64, x: f32, cx: &mut Context<Self>) {
        self.tab_reorder = Some(TabReorderDrag {
            tab_id,
            origin_x: x,
            offset_x: 0.0,
            active: false,
        });
        cx.notify();
    }

    pub fn update_tab_reorder(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(mut drag) = self.tab_reorder else {
            return;
        };
        let dx = x - drag.origin_x;
        if !drag.active {
            if dx.abs() < 6.0 {
                return;
            }
            drag.active = true;
        }
        drag.offset_x = dx;

        let Some(mut idx) = self.tabs.iter().position(|t| t.meeting_id == drag.tab_id) else {
            self.tab_reorder = None;
            return;
        };
        let dragged_pinned = self.tabs[idx].pinned;
        let dragged_w = self.tab_width_of(drag.tab_id);
        let mut swapped = false;

        while idx + 1 < self.tabs.len() {
            if self.tabs[idx + 1].pinned != dragged_pinned {
                break;
            }
            let neighbor_id = self.tabs[idx + 1].meeting_id;
            let neighbor_w = self.tab_width_of(neighbor_id);
            if drag.offset_x <= neighbor_w * 0.5 {
                break;
            }
            self.tabs.swap(idx, idx + 1);
            if self.active_tab == idx {
                self.active_tab = idx + 1;
            } else if self.active_tab == idx + 1 {
                self.active_tab = idx;
            }
            *self.tab_slide_offsets.entry(neighbor_id).or_insert(0.0) += dragged_w;
            drag.origin_x += neighbor_w;
            drag.offset_x -= neighbor_w;
            idx += 1;
            swapped = true;
        }
        while idx > 0 {
            if self.tabs[idx - 1].pinned != dragged_pinned {
                break;
            }
            let neighbor_id = self.tabs[idx - 1].meeting_id;
            let neighbor_w = self.tab_width_of(neighbor_id);
            if drag.offset_x >= -neighbor_w * 0.5 {
                break;
            }
            self.tabs.swap(idx, idx - 1);
            if self.active_tab == idx {
                self.active_tab = idx - 1;
            } else if self.active_tab == idx - 1 {
                self.active_tab = idx;
            }
            *self.tab_slide_offsets.entry(neighbor_id).or_insert(0.0) -= dragged_w;
            drag.origin_x -= neighbor_w;
            drag.offset_x += neighbor_w;
            idx -= 1;
            swapped = true;
        }
        self.tab_reorder = Some(drag);
        if swapped {
            self.persist_tabs();
            self.animate_tab_slides(cx);
        }
        cx.notify();
    }

    pub fn end_tab_reorder(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.tab_reorder.take() {
            if !drag.active {
                self.activate_tab(drag.tab_id, cx);
            } else if drag.offset_x.abs() > 0.5 {
                *self.tab_slide_offsets.entry(drag.tab_id).or_insert(0.0) += drag.offset_x;
                self.animate_tab_slides(cx);
            }
            cx.notify();
        }
    }

    fn animate_tab_slides(&mut self, cx: &mut Context<Self>) {
        if self.tab_slide_animating {
            return;
        }
        self.tab_slide_animating = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        root.tab_slide_offsets.retain(|_, v| {
                            *v *= 0.70;
                            v.abs() >= 0.4
                        });
                        if root.tab_slide_offsets.is_empty() {
                            root.tab_slide_animating = false;
                            done = true;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn toggle_pin_tab(&mut self, tab_id: i64, cx: &mut Context<Self>) {
        let Some(idx) = self.tabs.iter().position(|t| t.meeting_id == tab_id) else {
            return;
        };
        let active_id = self.tabs.get(self.active_tab).map(|t| t.meeting_id);
        let mut tab = self.tabs.remove(idx);
        tab.pinned = !tab.pinned;
        let pinned_count = self.tabs.iter().filter(|t| t.pinned).count();
        self.tabs.insert(pinned_count, tab);
        if let Some(aid) = active_id {
            if let Some(new_active) = self.tabs.iter().position(|t| t.meeting_id == aid) {
                self.active_tab = new_active;
            }
        }
        self.persist_tabs();
        cx.notify();
    }

    pub fn close_tab_by_id(&mut self, tab_id: i64, cx: &mut Context<Self>) {
        if let Some(idx) = self.tabs.iter().position(|t| t.meeting_id == tab_id) {
            self.tabs.remove(idx);
            if self.tabs.is_empty() {
                self.active_tab = 0;
                self.active_page = Some(TabTarget::Home);
            } else if self.active_tab >= self.tabs.len() {
                self.active_tab = self.tabs.len() - 1;
            }
            self.persist_tabs();
            self.sync_active_meeting();
            cx.notify();
        }
    }

    pub fn close_other_tabs(&mut self, keep_id: i64, cx: &mut Context<Self>) {
        self.tabs.retain(|t| t.meeting_id == keep_id || t.pinned);
        if let Some(pos) = self.tabs.iter().position(|t| t.meeting_id == keep_id) {
            self.active_tab = pos;
            self.active_page = None;
        }
        self.persist_tabs();
        self.sync_active_meeting();
        if self.transcript_expanded {
            self.schedule_transcript_scroll_bottom(cx);
        }
        cx.notify();
    }

    pub fn close_active_tab(&mut self, cx: &mut Context<Self>) {
        if self.active_page.is_none() {
            if let Some(tab) = self.tabs.get(self.active_tab) {
                let id = tab.meeting_id;
                self.close_tab_by_id(id, cx);
            }
        }
    }

    pub fn open_tab_context_menu(&mut self, tab_id: i64, x: f32, y: f32, cx: &mut Context<Self>) {
        self.close_menu(cx);
        self.clear_fades_with_prefix("ctx-item-");
        self.tab_context_menu = Some((tab_id, x, y));
        self.tab_context_menu_progress = 0.0;
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        if root.tab_context_menu.is_none() {
                            done = true;
                            return;
                        }
                        let delta = 1.0 - root.tab_context_menu_progress;
                        if delta.abs() < 0.01 {
                            root.tab_context_menu_progress = 1.0;
                            done = true;
                        } else {
                            root.tab_context_menu_progress += delta * 0.34;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn close_tab_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.tab_context_menu.is_some() {
            self.tab_context_menu = None;
            self.clear_fades_with_prefix("ctx-item-");
            cx.notify();
        }
    }

    // ---------- Global Actions ----------

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        theme::toggle(cx);
        let mode_str = match theme::mode(cx) {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        };
        self.store.set("theme.mode", mode_str);
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        self.store
            .set("ui.sidebar_open", if self.sidebar_open { "true" } else { "false" });
        let target = if self.sidebar_open { 1.0 } else { 0.0 };
        self.animate_sidebar(target, cx);
    }

    fn animate_sidebar(&mut self, target: f32, cx: &mut Context<Self>) {
        self.sidebar_target = target;
        if (self.sidebar_progress - target).abs() < 0.001 {
            self.sidebar_progress = target;
            cx.notify();
            return;
        }
        if self.sidebar_animating {
            cx.notify();
            return;
        }
        self.sidebar_animating = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        let delta = root.sidebar_target - root.sidebar_progress;
                        if delta.abs() < 0.005 {
                            root.sidebar_progress = root.sidebar_target;
                            root.sidebar_animating = false;
                            done = true;
                        } else {
                            root.sidebar_progress += delta * 0.28;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    // ---------- Peeklet Delayed + Fade-In Tooltip System ----------

    pub fn set_toolbar_tooltip_hover(
        &mut self,
        id: Option<impl Into<String>>,
        cx: &mut Context<Self>,
    ) {
        let id = id.map(Into::into);
        if let Some(target_id) = id {
            if self.toolbar_tooltip_suppressed.as_deref() == Some(target_id.as_str())
                || self.toolbar_tooltip_hover.as_deref() == Some(target_id.as_str())
            {
                return;
            }
            self.toolbar_tooltip_suppressed = None;
            self.toolbar_tooltip_hover = Some(target_id.clone());
            self.toolbar_tooltip_gen = self.toolbar_tooltip_gen.wrapping_add(1);
            self.toolbar_tooltip_cool_gen = self.toolbar_tooltip_cool_gen.wrapping_add(1);
            let epoch = self.toolbar_tooltip_gen;

            if self.toolbar_tooltip_warm {
                self.toolbar_tooltip_display = Some(target_id.clone());
                self.toolbar_tooltip_visible = Some(target_id);
                self.toolbar_tooltip_progress = 1.0;
                self.toolbar_tooltip_animating = false;
                cx.notify();
                return;
            }

            if self.toolbar_tooltip_visible.is_some() {
                self.toolbar_tooltip_visible = None;
                self.animate_toolbar_tooltip(cx);
            }

            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(650))
                    .await;
                let _ = this.update(cx, |root, cx| {
                    if root.toolbar_tooltip_gen == epoch
                        && root.toolbar_tooltip_hover.as_deref() == Some(target_id.as_str())
                        && root.toolbar_tooltip_suppressed.as_deref() != Some(target_id.as_str())
                    {
                        root.toolbar_tooltip_warm = true;
                        if root.toolbar_tooltip_display.as_deref() != Some(target_id.as_str()) {
                            root.toolbar_tooltip_display = Some(target_id.clone());
                            root.toolbar_tooltip_progress = 0.0;
                        }
                        root.toolbar_tooltip_visible = Some(target_id);
                        root.animate_toolbar_tooltip(cx);
                    }
                });
            })
            .detach();
        } else {
            self.toolbar_tooltip_suppressed = None;
            if self.toolbar_tooltip_hover.is_none() {
                return;
            }
            self.toolbar_tooltip_hover = None;
            self.toolbar_tooltip_gen = self.toolbar_tooltip_gen.wrapping_add(1);
            if self.toolbar_tooltip_visible.is_some() {
                self.toolbar_tooltip_visible = None;
                self.animate_toolbar_tooltip(cx);
            }
            if self.toolbar_tooltip_warm {
                self.toolbar_tooltip_cool_gen = self.toolbar_tooltip_cool_gen.wrapping_add(1);
                let cool_epoch = self.toolbar_tooltip_cool_gen;
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    let _ = this.update(cx, |root, _| {
                        if root.toolbar_tooltip_cool_gen == cool_epoch
                            && root.toolbar_tooltip_hover.is_none()
                        {
                            root.toolbar_tooltip_warm = false;
                        }
                    });
                })
                .detach();
            }
        }
    }

    pub fn clear_toolbar_tooltip_hover(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.toolbar_tooltip_suppressed.as_deref() == Some(id) {
            self.toolbar_tooltip_suppressed = None;
        }
        if self.toolbar_tooltip_hover.as_deref() == Some(id) {
            self.set_toolbar_tooltip_hover(None::<String>, cx);
        }
    }

    pub fn dismiss_toolbar_tooltip(&mut self, id: &str, cx: &mut Context<Self>) {
        self.toolbar_tooltip_hover = None;
        self.toolbar_tooltip_suppressed = Some(id.to_string());
        self.toolbar_tooltip_warm = false;
        self.toolbar_tooltip_gen = self.toolbar_tooltip_gen.wrapping_add(1);
        self.toolbar_tooltip_cool_gen = self.toolbar_tooltip_cool_gen.wrapping_add(1);
        self.toolbar_tooltip_visible = None;
        self.toolbar_tooltip_display = None;
        self.toolbar_tooltip_progress = 0.0;
        self.toolbar_tooltip_animating = false;
        cx.notify();
    }

    fn animate_toolbar_tooltip(&mut self, cx: &mut Context<Self>) {
        if self.toolbar_tooltip_animating {
            return;
        }
        self.toolbar_tooltip_animating = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        let target = if root.toolbar_tooltip_visible.is_some() {
                            1.0
                        } else {
                            0.0
                        };
                        let delta = target - root.toolbar_tooltip_progress;
                        if delta.abs() < 0.015 {
                            root.toolbar_tooltip_progress = target;
                            if target == 0.0 {
                                root.toolbar_tooltip_display = None;
                            }
                            root.toolbar_tooltip_animating = false;
                            done = true;
                        } else {
                            root.toolbar_tooltip_progress += delta * 0.32;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        // Settings opens the Local Models & preferences view for now.
        self.open_or_focus(TabTarget::Models, cx);
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.note_doc.to_markdown());
            self.note_doc = NoteDoc::from_markdown(&prev);
            self.save_active_notes();
            cx.notify();
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.note_doc.to_markdown());
            self.note_doc = NoteDoc::from_markdown(&next);
            self.save_active_notes();
            cx.notify();
        }
    }

    pub fn toggle_icon_picker(&mut self, cx: &mut Context<Self>) {
        self.icon_picker_open = !self.icon_picker_open;
        cx.notify();
    }

    pub fn set_custom_icon(
        &mut self,
        is_space: bool,
        id: i64,
        icon: &str,
        color: u32,
        cx: &mut Context<Self>,
    ) {
        if is_space {
            self.store.update_space_icon(id, icon, color);
            self.spaces = self.store.spaces();
        } else {
            self.store.update_folder_icon(id, icon, color);
            self.folders = self.store.folders();
        }
        cx.notify();
    }

    /// Sidebar navigation: Home / Models / Space / Folder render directly in the main
    /// canvas without adding tabs to the note tab bar. Only Meeting notes live in tabs.
    pub fn open_or_focus(&mut self, target: TabTarget, cx: &mut Context<Self>) {
        self.close_menu(cx);
        self.icon_picker_open = false;
        match target {
            TabTarget::Meeting(mid) => {
                self.active_page = None;
                if let Some(pos) = self.tabs.iter().position(|t| t.meeting_id == mid) {
                    self.active_tab = pos;
                } else {
                    let title = self
                        .meetings
                        .iter()
                        .find(|m| m.id == mid)
                        .map(|m| {
                            if m.title.trim().is_empty() {
                                "Untitled meeting".into()
                            } else {
                                m.title.clone()
                            }
                        })
                        .unwrap_or_else(|| "Meeting".into());
                    self.tabs.push(NoteTab {
                        meeting_id: mid,
                        title,
                        pinned: false,
                    });
                    self.active_tab = self.tabs.len() - 1;
                    self.persist_tabs();
                }
                self.animate_center_tab(mid, cx);
            }
            page => {
                self.active_page = Some(page);
            }
        }
        self.sync_active_meeting();
        if self.transcript_expanded {
            self.schedule_transcript_scroll_bottom(cx);
        }
        cx.notify();
    }

    pub fn create_and_open_meeting(&mut self, cx: &mut Context<Self>) {
        let default_space = match self.current_target() {
            Some(TabTarget::Space(sid)) => (sid, None),
            Some(TabTarget::Folder(fid)) => {
                let sid = self
                    .folders
                    .iter()
                    .find(|f| f.id == fid)
                    .map(|f| f.space_id)
                    .unwrap_or_else(|| self.spaces.first().map(|s| s.id).unwrap_or(1));
                (sid, Some(fid))
            }
            _ => (self.spaces.first().map(|s| s.id).unwrap_or(1), None),
        };
        let now = Local::now().timestamp();
        // Start with an empty title so "Untitled meeting" renders as faint placeholder text
        // with the cursor at column 0 until the user types or leaves the title.
        let mid = self.store.create_meeting(
            default_space.0,
            default_space.1,
            "",
            now,
            "Me",
            1,
            "",
            "",
        );
        self.meetings = self.store.meetings();
        self.open_or_focus(TabTarget::Meeting(mid), cx);
        self.focus_target = FocusTarget::Title;
        self.title_cursor = 0;
        self.title_anchor = None;
        self.reset_caret_blink();
        cx.notify();
    }

    pub fn toggle_space_collapsed(&mut self, space_id: i64, cx: &mut Context<Self>) {
        let now_collapsed = if self.collapsed_spaces.contains(&space_id) {
            self.collapsed_spaces.remove(&space_id);
            false
        } else {
            self.collapsed_spaces.insert(space_id);
            true
        };
        let key = format!("sb-space-closed-{space_id}");
        self.animate_fade(&key, if now_collapsed { 1.0 } else { 0.0 }, cx);
        cx.notify();
    }

    pub fn open_create_space_modal(&mut self, cx: &mut Context<Self>) {
        self.close_menu(cx);
        self.close_sidebar_item_menu(cx);
        self.folder_picker_open = false;
        self.icon_picker_open = false;
        self.create_modal = Some(CreateModalState::new_space());
        self.reset_caret_blink();
        self.start_create_modal_fade(cx);
        cx.notify();
    }

    pub fn open_create_folder_modal(&mut self, space_id: i64, cx: &mut Context<Self>) {
        self.close_menu(cx);
        self.close_sidebar_item_menu(cx);
        self.folder_picker_open = false;
        self.icon_picker_open = false;
        self.create_modal = Some(CreateModalState::new_folder(space_id));
        self.reset_caret_blink();
        self.start_create_modal_fade(cx);
        cx.notify();
    }

    pub fn open_rename_space_modal(&mut self, space_id: i64, cx: &mut Context<Self>) {
        let Some(space) = self.spaces.iter().find(|s| s.id == space_id).cloned() else {
            return;
        };
        self.close_menu(cx);
        self.close_sidebar_item_menu(cx);
        self.folder_picker_open = false;
        self.icon_picker_open = false;
        self.create_modal = Some(CreateModalState::edit_space(&space));
        self.reset_caret_blink();
        self.start_create_modal_fade(cx);
        cx.notify();
    }

    pub fn open_rename_folder_modal(&mut self, folder_id: i64, cx: &mut Context<Self>) {
        self.open_rename_folder_modal_with_field(folder_id, CreateModalField::Name, cx);
    }

    pub fn open_rename_folder_modal_on_description(
        &mut self,
        folder_id: i64,
        cx: &mut Context<Self>,
    ) {
        self.open_rename_folder_modal_with_field(folder_id, CreateModalField::Description, cx);
    }

    fn open_rename_folder_modal_with_field(
        &mut self,
        folder_id: i64,
        field: CreateModalField,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.folders.iter().find(|f| f.id == folder_id).cloned() else {
            return;
        };
        self.close_menu(cx);
        self.close_sidebar_item_menu(cx);
        self.folder_picker_open = false;
        self.icon_picker_open = false;
        let mut state = CreateModalState::edit_folder(&folder);
        state.focused_field = field;
        self.create_modal = Some(state);
        self.reset_caret_blink();
        self.start_create_modal_fade(cx);
        cx.notify();
    }

    pub fn toggle_sidebar_item_menu(
        &mut self,
        target: SidebarMenuTarget,
        x: f32,
        y: f32,
        cx: &mut Context<Self>,
    ) {
        if self.sidebar_item_menu.is_some_and(|m| m.target == target) {
            self.close_sidebar_item_menu(cx);
            return;
        }
        self.close_menu(cx);
        self.tab_context_menu = None;
        self.sidebar_item_menu = Some(SidebarItemMenu { target, x, y });
        self.sidebar_item_menu_progress = 0.0;
        // Reset item hover fades for a clean opening state
        for key in ["sb-menu-create-folder", "sb-menu-rename", "sb-menu-delete"] {
            self.fades.insert(key.to_string(), 0.0);
            self.fade_targets.insert(key.to_string(), 0.0);
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let keep_going = this
                    .update(cx, |root, cx| {
                        if root.sidebar_item_menu.is_none() {
                            return false;
                        }
                        root.sidebar_item_menu_progress +=
                            (1.0 - root.sidebar_item_menu_progress) * 0.36;
                        if (1.0 - root.sidebar_item_menu_progress).abs() < 0.01 {
                            root.sidebar_item_menu_progress = 1.0;
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn close_sidebar_item_menu(&mut self, cx: &mut Context<Self>) {
        if self.sidebar_item_menu.take().is_some() {
            self.sidebar_item_menu_progress = 0.0;
            cx.notify();
        }
    }

    pub fn delete_space(&mut self, space_id: i64, cx: &mut Context<Self>) {
        self.store.delete_space(space_id);
        self.spaces = self.store.spaces();
        self.folders = self.store.folders();
        self.meetings = self.store.meetings();
        // Prune open tabs whose meeting was cascaded away
        let valid_ids: std::collections::HashSet<i64> =
            self.meetings.iter().map(|m| m.id).collect();
        let before = self.tabs.len();
        self.tabs.retain(|t| valid_ids.contains(&t.meeting_id));
        if self.tabs.len() != before {
            if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
                self.active_tab = self.tabs.len() - 1;
            }
            self.persist_tabs();
        }
        if matches!(self.active_page, Some(TabTarget::Space(sid)) if sid == space_id)
            || matches!(self.active_page, Some(TabTarget::Folder(fid)) if !self.folders.iter().any(|f| f.id == fid))
        {
            self.active_page = Some(TabTarget::Home);
        }
        self.sync_active_meeting();
        if self.transcript_expanded {
            self.schedule_transcript_scroll_bottom(cx);
        }
        cx.notify();
    }

    pub fn delete_folder(&mut self, folder_id: i64, cx: &mut Context<Self>) {
        self.store.delete_folder(folder_id);
        self.folders = self.store.folders();
        self.meetings = self.store.meetings();
        if matches!(self.active_page, Some(TabTarget::Folder(fid)) if fid == folder_id) {
            self.active_page = Some(TabTarget::Home);
        }
        cx.notify();
    }

    fn start_create_modal_fade(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let keep_going = this
                    .update(cx, |root, cx| {
                        let Some(modal) = root.create_modal.as_mut() else {
                            return false;
                        };
                        let target = if modal.closing { 0.0 } else { 1.0 };
                        modal.progress += (target - modal.progress) * 0.34;
                        if (target - modal.progress).abs() < 0.01 {
                            modal.progress = target;
                            if modal.closing {
                                root.create_modal = None;
                            }
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn close_create_modal(&mut self, cx: &mut Context<Self>) {
        if let Some(modal) = self.create_modal.as_mut() {
            if modal.closing {
                return;
            }
            modal.closing = true;
            modal.picker_open = false;
            modal.space_dropdown_open = false;
            self.start_create_modal_fade(cx);
            cx.notify();
        }
    }

    pub fn close_modal_popovers(&mut self, cx: &mut Context<Self>) {
        if let Some(modal) = self.create_modal.as_mut() {
            if modal.picker_open || modal.space_dropdown_open {
                modal.picker_open = false;
                modal.space_dropdown_open = false;
                cx.notify();
            }
        }
    }

    pub fn set_modal_field(&mut self, field: CreateModalField, cx: &mut Context<Self>) {
        if let Some(modal) = self.create_modal.as_mut() {
            modal.focused_field = field;
            modal.picker_open = false;
            modal.space_dropdown_open = false;
            self.reset_caret_blink();
            cx.notify();
        }
    }

    pub fn toggle_modal_icon_picker(&mut self, cx: &mut Context<Self>) {
        let should_fade = if let Some(modal) = self.create_modal.as_mut() {
            modal.picker_open = !modal.picker_open;
            modal.space_dropdown_open = false;
            if modal.picker_open {
                modal.popover_progress = 0.0;
                true
            } else {
                false
            }
        } else {
            false
        };
        if should_fade {
            self.start_modal_popover_fade(cx);
        }
        cx.notify();
    }

    pub fn toggle_modal_space_dropdown(&mut self, cx: &mut Context<Self>) {
        let should_fade = if let Some(modal) = self.create_modal.as_mut() {
            modal.space_dropdown_open = !modal.space_dropdown_open;
            modal.picker_open = false;
            if modal.space_dropdown_open {
                modal.popover_progress = 0.0;
                true
            } else {
                false
            }
        } else {
            false
        };
        if should_fade {
            self.clear_fades_with_prefix("modal-sp-opt-");
            self.start_modal_popover_fade(cx);
        }
        cx.notify();
    }

    fn start_modal_popover_fade(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let keep_going = this
                    .update(cx, |root, cx| {
                        let Some(modal) = root.create_modal.as_mut() else {
                            return false;
                        };
                        if !modal.picker_open && !modal.space_dropdown_open {
                            return false;
                        }
                        modal.popover_progress += (1.0 - modal.popover_progress) * 0.36;
                        if (1.0 - modal.popover_progress).abs() < 0.01 {
                            modal.popover_progress = 1.0;
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn set_modal_color(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(modal) = self.create_modal.as_mut() {
            modal.color_idx = idx.min(crate::theme::TAG_COLOR_COUNT - 1);
            cx.notify();
        }
    }

    pub fn set_modal_icon(&mut self, icon: &str, cx: &mut Context<Self>) {
        if let Some(modal) = self.create_modal.as_mut() {
            modal.icon = icon.to_string();
            modal.picker_open = false;
            cx.notify();
        }
    }

    pub fn set_modal_space(&mut self, space_id: i64, cx: &mut Context<Self>) {
        if let Some(modal) = self.create_modal.as_mut() {
            modal.kind = CreateModalKind::Folder { space_id };
            modal.space_dropdown_open = false;
            cx.notify();
        }
    }

    pub fn submit_create_modal(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.create_modal.as_ref().cloned() else {
            return;
        };
        if modal.closing {
            return;
        }
        let name = modal.name.trim();
        if name.is_empty() {
            return;
        }
        let desc = modal.description.trim();
        let color = modal.color_idx.min(crate::theme::TAG_COLOR_COUNT - 1) as u32;
        match (modal.editing_id, modal.kind) {
            (Some(sid), CreateModalKind::Space) => {
                self.store.update_space(sid, name, &modal.icon, color, desc);
                self.spaces = self.store.spaces();
            }
            (Some(fid), CreateModalKind::Folder { space_id }) => {
                self.store
                    .update_folder(fid, space_id, name, &modal.icon, color, desc);
                self.folders = self.store.folders();
            }
            (None, CreateModalKind::Space) => {
                let sid = self.store.create_space(name, &modal.icon, color, desc);
                self.spaces = self.store.spaces();
                self.open_or_focus(TabTarget::Space(sid), cx);
            }
            (None, CreateModalKind::Folder { space_id }) => {
                let fid = self
                    .store
                    .create_folder(space_id, name, &modal.icon, color, desc);
                self.folders = self.store.folders();
                self.open_or_focus(TabTarget::Folder(fid), cx);
            }
        }
        self.close_create_modal(cx);
    }

    pub fn set_selected_asr(&mut self, id: &str, cx: &mut Context<Self>) {
        self.selected_asr = id.to_string();
        self.store.set("model.asr", id);
        cx.notify();
    }

    pub fn set_selected_llm(&mut self, id: &str, cx: &mut Context<Self>) {
        self.selected_llm = id.to_string();
        self.store.set("model.llm", id);
        cx.notify();
    }

    // ---------- Meeting Editor & Transcript Controls ----------

    pub fn execute_slash_command(&mut self, cmd: SlashCommand, cx: &mut Context<Self>) {
        if let Some(sm) = self.slash_menu.take() {
            let prev = self.note_doc.to_markdown();
            if self.note_doc.apply_slash_command(sm.block_idx, sm.slash_col, cmd) {
                self.undo_stack.push(prev);
                self.redo_stack.clear();
                self.save_active_notes();
            }
            self.reset_caret_blink();
            cx.notify();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_note_block_select(
        &mut self,
        idx: usize,
        click_x: f32,
        click_y: f32,
        double_click: bool,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.focus_target == FocusTarget::Title {
            self.commit_placeholder_title_if_empty();
        }
        self.focus_target = FocusTarget::Notes;
        self.folder_picker_open = false;
        self.slash_menu = None;
        self.close_menu(cx);
        if double_click {
            self.note_doc.select_block(idx);
            self.note_selecting = false;
        } else {
            let col = if let Some(b) = self.note_doc.blocks.get(idx) {
                let (ox, oy, w, _) = self
                    .block_text_bounds
                    .borrow()
                    .get(&idx)
                    .copied()
                    .unwrap_or((click_x, click_y, 0.0, click_y));
                col_for_pos_in_block(
                    window,
                    &b.text,
                    b.kind.heading_level(),
                    (click_x - ox).max(0.0),
                    (click_y - oy).max(0.0),
                    w,
                )
            } else {
                0
            };
            self.note_doc.set_cursor(idx, col, shift);
            self.note_selecting = true;
        }
        self.reset_caret_blink();
        cx.notify();
    }

    pub fn drag_extend_note_select(
        &mut self,
        idx: usize,
        move_x: f32,
        move_y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.note_selecting || self.focus_target != FocusTarget::Notes {
            return;
        }
        let col = if let Some(b) = self.note_doc.blocks.get(idx) {
            let (ox, oy, w, _) = self
                .block_text_bounds
                .borrow()
                .get(&idx)
                .copied()
                .unwrap_or((move_x, move_y, 0.0, move_y));
            col_for_pos_in_block(
                window,
                &b.text,
                b.kind.heading_level(),
                (move_x - ox).max(0.0),
                (move_y - oy).max(0.0),
                w,
            )
        } else {
            0
        };
        if self.note_doc.cursor_block != idx || self.note_doc.cursor_col != col {
            self.note_doc.set_cursor(idx, col, true);
            cx.notify();
        }
    }

    /// Global drag-select across margins: resolves whichever block is closest to `pos.y`
    /// (clamping to first/last block when above/below) and computes the column from `(pos.x, pos.y)`.
    fn drag_extend_note_from_point(
        &mut self,
        pos: Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.note_selecting || self.focus_target != FocusTarget::Notes {
            return;
        }
        let y = pos.y.as_f32();
        let x = pos.x.as_f32();
        let best_idx = {
            let map = self.block_text_bounds.borrow();
            let mut best: Option<(usize, f32)> = None;
            for (&idx, &(_, top, _, bottom)) in map.iter() {
                if idx >= self.note_doc.blocks.len() {
                    continue;
                }
                let dist = if y < top {
                    top - y
                } else if y > bottom {
                    y - bottom
                } else {
                    0.0
                };
                if best.is_none_or(|(_, bd)| dist < bd) {
                    best = Some((idx, dist));
                }
            }
            best.map(|(i, _)| i)
        };
        if let Some(idx) = best_idx {
            self.drag_extend_note_select(idx, x, y, window, cx);
        }
    }

    pub fn caret_visible(&self) -> bool {
        ((self.caret_blink_epoch.elapsed().as_millis() / 530) % 2) == 0
    }

    pub fn reset_caret_blink(&mut self) {
        self.caret_blink_epoch = Instant::now();
        self.last_caret_visible = true;
    }

    fn ensure_blink_loop(&mut self, cx: &mut Context<Self>) {
        if self.blink_started {
            return;
        }
        self.blink_started = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let alive = this
                    .update(cx, |root, cx| {
                        let vis = root.caret_visible();
                        if vis != root.last_caret_visible {
                            root.last_caret_visible = vis;
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    fn set_view_mode(&mut self, mode: NoteViewMode, cx: &mut Context<Self>) {
        self.view_mode = mode;
        if mode == NoteViewMode::MyNotes {
            self.enhanced_menu_open = false;
            self.focus_target = FocusTarget::Notes;
            self.reset_caret_blink();
        }
        let target = match mode {
            NoteViewMode::MyNotes => 0.0,
            NoteViewMode::Enhanced => 1.0,
        };
        self.view_mode_target = target;
        if (self.view_mode_progress - target).abs() < 0.001 {
            self.view_mode_progress = target;
            cx.notify();
            return;
        }
        if self.view_mode_animating {
            cx.notify();
            return;
        }
        self.view_mode_animating = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        let delta = root.view_mode_target - root.view_mode_progress;
                        if delta.abs() < 0.005 {
                            root.view_mode_progress = root.view_mode_target;
                            root.view_mode_animating = false;
                            done = true;
                        } else {
                            root.view_mode_progress += delta * 0.26;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn toggle_note_checkbox(&mut self, idx: usize, cx: &mut Context<Self>) {
        let prev = self.note_doc.to_markdown();
        if self.note_doc.toggle_checkbox(idx) {
            let now_checked = matches!(
                self.note_doc.blocks.get(idx).map(|b| &b.kind),
                Some(super::note_editor::BlockKind::Checklist { checked: true })
            );
            let val_key = format!("chk-val-{idx}");
            // Seed starting point so the fade smoothly animates 0 -> 1 or 1 -> 0.
            self.fades
                .entry(val_key.clone())
                .or_insert(if now_checked { 0.0 } else { 1.0 });
            self.animate_fade(&val_key, if now_checked { 1.0 } else { 0.0 }, cx);
            self.undo_stack.push(prev);
            self.redo_stack.clear();
            self.save_active_notes();
            cx.notify();
        }
    }

    pub fn toggle_transcript(&mut self, cx: &mut Context<Self>) {
        self.transcript_expanded = !self.transcript_expanded;
        let target = if self.transcript_expanded { 1.0 } else { 0.0 };
        self.animate_transcript(target, cx);
        if self.transcript_expanded {
            self.schedule_transcript_scroll_bottom(cx);
        }
    }

    fn schedule_transcript_scroll_bottom(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            // Scroll once quickly after initial mount, and again after morph settles
            for delay_ms in [28_u64, 140_u64] {
                cx.background_executor()
                    .timer(Duration::from_millis(delay_ms))
                    .await;
                let _ = this.update(cx, |r, cx| {
                    if !r.transcript_expanded {
                        return;
                    }
                    let new_max = r.transcript_scroll.max_offset().y.as_f32().max(0.0);
                    r.transcript_scroll
                        .set_offset(point(px(0.0), px(-new_max)));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn begin_transcript_resize_drag(&mut self, mouse_x: f32, cx: &mut Context<Self>) {
        self.transcript_resize_drag =
            Some((mouse_x, self.note_col_width, self.transcript_rail_width));
        cx.notify();
    }

    fn update_transcript_resize_drag(
        &mut self,
        mouse_x: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some((origin_x, _, origin_rail_w)) = self.transcript_resize_drag else {
            return;
        };
        let scale = (window.rem_size().as_f32() / 16.0).max(0.5);
        // Dragging the left edge of the right-anchored card left widens it; right narrows it.
        let delta_rem = (origin_x - mouse_x) / scale;
        let next_rail =
            (origin_rail_w + delta_rem).clamp(MIN_TRANSCRIPT_RAIL_WIDTH, MAX_TRANSCRIPT_RAIL_WIDTH);
        if (next_rail - self.transcript_rail_width).abs() > 0.5 {
            self.transcript_rail_width = next_rail;
            cx.notify();
        }
    }

    fn animate_transcript(&mut self, target: f32, cx: &mut Context<Self>) {
        self.transcript_target = target;
        if (self.transcript_progress - target).abs() < 0.001 {
            self.transcript_progress = target;
            cx.notify();
            return;
        }
        if self.transcript_animating {
            cx.notify();
            return;
        }
        self.transcript_animating = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        let delta = root.transcript_target - root.transcript_progress;
                        if delta.abs() < 0.006 {
                            root.transcript_progress = root.transcript_target;
                            root.transcript_animating = false;
                            done = true;
                        } else {
                            root.transcript_progress += delta * 0.28;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn start_model_download(&mut self, model_id: &str, cx: &mut Context<Self>) {
        if self.model_download.is_some() {
            return;
        }
        let handle = models::spawn_model_download(model_id);
        let snap = handle.lock().ok().map(|p| p.clone());
        self.model_download = Some(handle);
        self.model_download_snapshot = snap;
        cx.notify();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let keep_going = this
                    .update(cx, |root, cx| {
                        let Some(dl) = &root.model_download else {
                            return false;
                        };
                        let snap = dl.lock().ok().map(|p| p.clone());
                        let done = snap.as_ref().is_some_and(|p| p.done);
                        if let Some(ref p) = snap {
                            if !p.done {
                                let label = if p.model_id == PARAKEET_V3_ID {
                                    "Parakeet v3"
                                } else {
                                    "Qwen3"
                                };
                                let msg = format!(
                                    "Downloading {label} ({:.0}%)...",
                                    p.fraction() * 100.0
                                );
                                if p.model_id == PARAKEET_V3_ID {
                                    root.recording_status = Some(msg);
                                } else {
                                    root.enhance_status = Some(msg);
                                }
                            } else if let Some(ref err) = p.error {
                                if p.model_id == PARAKEET_V3_ID {
                                    root.recording_status = Some(err.clone());
                                } else {
                                    root.enhance_status = Some(err.clone());
                                }
                            } else {
                                if p.model_id == PARAKEET_V3_ID {
                                    root.recording_status = None;
                                } else {
                                    root.enhance_status = Some(
                                        "Model ready — click Enhance notes to synthesize."
                                            .to_string(),
                                    );
                                }
                            }
                        }
                        root.model_download_snapshot = snap;
                        if done {
                            root.model_download = None;
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn toggle_audio_settings(&mut self, cx: &mut Context<Self>) {
        self.audio_settings_open = !self.audio_settings_open;
        if self.audio_settings_open {
            self.model_picker_open = false;
            let (ins, outs) = crate::audio::list_audio_devices();
            self.audio_inputs = ins;
            self.audio_outputs = outs;
            self.start_transcript_popover_fade(cx);
        }
        cx.notify();
    }

    pub fn toggle_model_picker(&mut self, cx: &mut Context<Self>) {
        self.model_picker_open = !self.model_picker_open;
        if self.model_picker_open {
            self.audio_settings_open = false;
            self.start_transcript_popover_fade(cx);
        }
        cx.notify();
    }

    fn start_transcript_popover_fade(&mut self, cx: &mut Context<Self>) {
        self.transcript_popover_progress = 0.0;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let keep_going = this
                    .update(cx, |root, cx| {
                        if !root.audio_settings_open && !root.model_picker_open {
                            return false;
                        }
                        root.transcript_popover_progress +=
                            (1.0 - root.transcript_popover_progress) * 0.36;
                        if (1.0 - root.transcript_popover_progress).abs() < 0.01 {
                            root.transcript_popover_progress = 1.0;
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn close_transcript_popovers(&mut self, cx: &mut Context<Self>) {
        if self.audio_settings_open || self.model_picker_open {
            self.audio_settings_open = false;
            self.model_picker_open = false;
            cx.notify();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_transcript_scrollbar_drag(
        &mut self,
        click_y: f32,
        local_y: f32,
        on_thumb: bool,
        thumb_h: f32,
        track_h: f32,
        max_y: f32,
        cx: &mut Context<Self>,
    ) {
        let travel = (track_h - thumb_h).max(1.0);
        let cur_scroll_y = (-self.transcript_scroll.offset().y.as_f32()).clamp(0.0, max_y);
        let start_scroll_y = if on_thumb {
            cur_scroll_y
        } else {
            let desired_thumb_top = (local_y - 4.0 - thumb_h * 0.5).clamp(0.0, travel);
            let target_y = (desired_thumb_top / travel) * max_y;
            self.transcript_scroll
                .set_offset(point(px(0.0), px(-target_y)));
            target_y
        };
        self.transcript_scrollbar_drag = Some((click_y, start_scroll_y, travel, max_y));
        cx.notify();
    }

    fn update_transcript_scrollbar_drag(&mut self, mouse_y: f32, cx: &mut Context<Self>) {
        let Some((origin_y, origin_scroll, travel, max_y)) = self.transcript_scrollbar_drag else {
            return;
        };
        let delta = mouse_y - origin_y;
        let next_y = (origin_scroll + (delta / travel) * max_y).clamp(0.0, max_y);
        self.transcript_scroll
            .set_offset(point(px(0.0), px(-next_y)));
        cx.notify();
    }

    pub fn handle_transcript_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.transcript_resize_drag.is_some() {
            if ev.pressed_button == Some(MouseButton::Left) {
                self.update_transcript_resize_drag(ev.position.x.as_f32(), window, cx);
            } else {
                self.transcript_resize_drag = None;
                cx.notify();
            }
        }
        if self.transcript_scrollbar_drag.is_some() {
            if ev.pressed_button == Some(MouseButton::Left) {
                self.update_transcript_scrollbar_drag(ev.position.y.as_f32(), cx);
            } else {
                self.transcript_scrollbar_drag = None;
                cx.notify();
            }
        }
    }

    pub fn handle_transcript_mouse_up(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        if self.transcript_resize_drag.take().is_some() {
            changed = true;
        }
        if self.transcript_scrollbar_drag.take().is_some() {
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    pub fn set_input_device(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.store
            .set("audio.input_device", name.as_deref().unwrap_or(""));
        self.selected_input_device = name;
        self.audio_settings_open = false;
        cx.notify();
    }

    pub fn set_output_device(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.store
            .set("audio.output_device", name.as_deref().unwrap_or(""));
        self.selected_output_device = name;
        self.audio_settings_open = false;
        cx.notify();
    }

    pub fn set_hovered_enhanced_bullet(&mut self, idx: Option<usize>, cx: &mut Context<Self>) {
        if self.hovered_enhanced_bullet != idx {
            self.hovered_enhanced_bullet = idx;
            cx.notify();
        }
    }

    pub fn copy_transcript(&mut self, cx: &mut Context<Self>) {
        if self.segments.is_empty() {
            return;
        }
        let mut out = String::new();
        for seg in &self.segments {
            let who = match seg.channel {
                SpeakerChannel::Mic => "Me",
                SpeakerChannel::Desktop => {
                    if seg.speaker_label.trim().is_empty() {
                        "Others"
                    } else {
                        seg.speaker_label.as_str()
                    }
                }
            };
            out.push_str(&format!(
                "[{}] {}: {}\n",
                crate::enhance::format_timestamp_ms(seg.start_ms),
                who,
                seg.text.trim()
            ));
        }
        cx.write_to_clipboard(ClipboardItem::new_string(out.trim_end().to_string()));
    }

    pub fn copy_enhanced_notes(&mut self, cx: &mut Context<Self>) {
        if let Some(sel) = self.enhanced_doc.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(sel));
            return;
        }
        if let Some(mid) = self.active_meeting_id {
            if let Some(m) = self.meetings.iter().find(|m| m.id == mid) {
                if !m.enhanced_notes.trim().is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(m.enhanced_notes.clone()));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_enhanced_block_select(
        &mut self,
        idx: usize,
        click_x: f32,
        click_y: f32,
        double_click: bool,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.focus_target == FocusTarget::Title {
            self.commit_placeholder_title_if_empty();
        }
        self.focus_target = FocusTarget::Notes;
        self.folder_picker_open = false;
        self.close_menu(cx);
        if double_click {
            self.enhanced_doc.select_block(idx);
            self.enhanced_selecting = false;
        } else {
            let col = if let Some(b) = self.enhanced_doc.blocks.get(idx) {
                let (ox, oy, w, _) = self
                    .enhanced_text_bounds
                    .borrow()
                    .get(&idx)
                    .copied()
                    .unwrap_or((click_x, click_y, 0.0, click_y));
                col_for_pos_in_block(
                    window,
                    &b.text,
                    b.kind.heading_level(),
                    (click_x - ox).max(0.0),
                    (click_y - oy).max(0.0),
                    w,
                )
            } else {
                0
            };
            self.enhanced_doc.set_cursor(idx, col, shift);
            self.enhanced_selecting = true;
        }
        cx.notify();
    }

    pub fn drag_extend_enhanced_select(
        &mut self,
        idx: usize,
        move_x: f32,
        move_y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.enhanced_selecting || self.view_mode != NoteViewMode::Enhanced {
            return;
        }
        let col = if let Some(b) = self.enhanced_doc.blocks.get(idx) {
            let (ox, oy, w, _) = self
                .enhanced_text_bounds
                .borrow()
                .get(&idx)
                .copied()
                .unwrap_or((move_x, move_y, 0.0, move_y));
            col_for_pos_in_block(
                window,
                &b.text,
                b.kind.heading_level(),
                (move_x - ox).max(0.0),
                (move_y - oy).max(0.0),
                w,
            )
        } else {
            0
        };
        if self.enhanced_doc.cursor_block != idx || self.enhanced_doc.cursor_col != col {
            self.enhanced_doc.set_cursor(idx, col, true);
            cx.notify();
        }
    }

    fn drag_extend_enhanced_from_point(
        &mut self,
        pos: Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.enhanced_selecting || self.view_mode != NoteViewMode::Enhanced {
            return;
        }
        let y = pos.y.as_f32();
        let x = pos.x.as_f32();
        let best_idx = {
            let map = self.enhanced_text_bounds.borrow();
            let mut best: Option<(usize, f32)> = None;
            for (&idx, &(_, top, _, bottom)) in map.iter() {
                if idx >= self.enhanced_doc.blocks.len() {
                    continue;
                }
                let dist = if y < top {
                    top - y
                } else if y > bottom {
                    y - bottom
                } else {
                    0.0
                };
                if best.is_none_or(|(_, d)| dist < d) {
                    best = Some((idx, dist));
                }
            }
            best.map(|(i, _)| i)
        };
        if let Some(idx) = best_idx {
            self.drag_extend_enhanced_select(idx, x, y, window, cx);
        }
    }

    pub fn cancel_enhancement(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &self.enhance_session {
            session.stop();
            self.enhance_status = Some("Stopping & unloading model…".to_string());
            cx.notify();
        }
    }

    pub fn start_enhancement(&mut self, cx: &mut Context<Self>) {
        let Some(mid) = self.active_meeting_id else {
            return;
        };
        if self.enhance_session.is_some() {
            return;
        }

        // Sequential memory lifecycle: stop & unload Parakeet before loading Qwen3
        if let Some(rec) = self.recording_session.take() {
            rec.stop();
            self.recording_meeting_id = None;
            self.audio_level = 0.0;
        }

        let llm_id = self.selected_llm.clone();
        if !models::is_model_downloaded(&llm_id) {
            if self.model_download.is_none() {
                self.start_model_download(&llm_id, cx);
            }
            self.enhance_status =
                Some("Downloading Qwen3 model… click Enhance notes once ready.".to_string());
            cx.notify();
            return;
        }

        let Some(gguf_path) = models::llm_gguf_path(&llm_id) else {
            self.enhance_status = Some("Selected enhancement model is unavailable.".to_string());
            cx.notify();
            return;
        };

        let Some(meeting) = self.meetings.iter().find(|m| m.id == mid).cloned() else {
            return;
        };
        let raw_notes = self.note_doc.to_markdown();
        let segments = self.segments.clone();

        // Clear existing enhanced_notes so streamed tokens appear live from token 1
        if let Some(m) = self.meetings.iter_mut().find(|m| m.id == mid) {
            m.enhanced_notes.clear();
        }
        self.enhanced_doc = NoteDoc::from_markdown("");
        self.enhanced_from_user.clear();
        self.enhanced_grounded.clear();
        self.enhanced_text_bounds.borrow_mut().clear();
        self.enhanced_selecting = false;
        self.hovered_enhanced_bullet = None;
        self.enhance_status = Some("Loading local model…".to_string());
        self.enhance_session = Some(EnhanceSession::start(
            mid,
            gguf_path,
            meeting.title,
            meeting.created_at,
            raw_notes,
            segments,
        ));
        cx.notify();

        // Poll streamed tokens & lifecycle events without blocking GPUI
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
                let keep_going = this
                    .update(cx, |root, cx| {
                        let Some(session) = root.enhance_session.as_ref() else {
                            return false;
                        };
                        let target_mid = session.meeting_id;
                        let events = session.drain_events();
                        if events.is_empty() {
                            return true;
                        }
                        let mut finished = false;
                        for ev in events {
                            match ev {
                                EnhanceEvent::Status(msg) => {
                                    root.enhance_status =
                                        if msg.is_empty() { None } else { Some(msg) };
                                }
                                EnhanceEvent::Token(tok) => {
                                    if let Some(m) =
                                        root.meetings.iter_mut().find(|m| m.id == target_mid)
                                    {
                                        m.enhanced_notes.push_str(&tok);
                                        if root.active_meeting_id == Some(target_mid) {
                                            let preview =
                                                crate::enhance::normalize_enhanced_markdown(
                                                    &m.enhanced_notes,
                                                    &m.title,
                                                );
                                            root.enhanced_doc =
                                                NoteDoc::from_enhanced_markdown(&preview);
                                        }
                                    }
                                }
                                EnhanceEvent::Finished(final_md) => {
                                    if !final_md.is_empty() {
                                        root.store
                                            .update_meeting_enhanced_notes(target_mid, &final_md);
                                        if let Some(m) =
                                            root.meetings.iter_mut().find(|m| m.id == target_mid)
                                        {
                                            m.enhanced_notes = final_md.clone();
                                        }
                                        if root.active_meeting_id == Some(target_mid) {
                                            root.enhanced_doc =
                                                NoteDoc::from_enhanced_markdown(&final_md);
                                            root.refresh_enhanced_caches();
                                            root.enhanced_text_bounds.borrow_mut().clear();
                                        }
                                    }
                                    root.enhance_status = None;
                                    finished = true;
                                }
                                EnhanceEvent::Error(err) => {
                                    root.enhance_status = Some(err);
                                    finished = true;
                                }
                            }
                        }
                        if finished {
                            root.enhance_session = None;
                        }
                        cx.notify();
                        !finished
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn stop_active_recording(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &self.recording_session {
            session.stop();
            self.recording_status = Some("Stopping & unloading model...".to_string());
            cx.notify();
        }
    }

    pub fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        let Some(mid) = self.active_meeting_id else {
            return;
        };

        // Stopping an active recording session
        if self.recording_meeting_id == Some(mid) {
            if let Some(session) = &self.recording_session {
                session.stop();
            }
            self.recording_status = Some("Stopping & unloading model...".to_string());
            cx.notify();
            return;
        }

        // Stop any other meeting's recording first
        if let Some(session) = self.recording_session.take() {
            session.stop();
        }

        // Ensure Parakeet TDT 0.6B v3 is downloaded locally
        if !models::is_model_downloaded(PARAKEET_V3_ID) {
            if self.model_download.is_none() {
                self.start_model_download(PARAKEET_V3_ID, cx);
            }
            self.recording_status =
                Some("Downloading Parakeet TDT 0.6B v3... press Play once ready.".to_string());
            if !self.transcript_expanded {
                self.transcript_expanded = true;
                self.animate_transcript(1.0, cx);
            }
            cx.notify();
            return;
        }

        // Start real dual-channel capture + Parakeet TDT 0.6B v3 (GGUF / Vulkan) worker
        let Some(model_path) = models::asr_gguf_path(PARAKEET_V3_ID) else {
            return;
        };
        let session = RecordingSession::start(
            mid,
            model_path,
            self.selected_input_device.clone(),
            self.selected_output_device.clone(),
        );
        self.recording_meeting_id = Some(mid);
        self.recording_session = Some(session);
        self.recording_status = Some("Loading Parakeet TDT 0.6B v3...".to_string());
        self.recording_active_channel = None;
        self.recording_partial = None;
        self.recording_anim_epoch = Instant::now();
        self.audio_level = 0.0;
        cx.notify();

        // Poll live audio levels & transcription events at ~15 FPS (low CPU, smooth animations)
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(65))
                    .await;
                let keep_going = this
                    .update(cx, |root, cx| {
                        let Some(session) = root.recording_session.as_ref() else {
                            root.recording_meeting_id = None;
                            root.recording_active_channel = None;
                            root.recording_partial = None;
                            root.audio_level = 0.0;
                            cx.notify();
                            return false;
                        };
                        let rec_mid = session.meeting_id;
                        let (mic_lvl, desk_lvl) = session.levels();
                        let new_lvl = mic_lvl.max(desk_lvl);
                        let new_active_ch = session.active_channel();
                        let active_changed = new_active_ch != root.recording_active_channel;
                        let level_changed =
                            (new_lvl - root.audio_level).abs() > 0.025 || new_lvl > 0.04;
                        root.audio_level = new_lvl;
                        root.recording_active_channel = new_active_ch;

                        let events = session.drain_events();
                        let mut stopped = false;
                        let mut any_event = !events.is_empty();

                        for ev in events {
                            match ev {
                                TranscriptEvent::Status(msg) => {
                                    root.recording_status = Some(msg);
                                }
                                TranscriptEvent::Ready => {
                                    root.recording_status = None;
                                }
                                TranscriptEvent::Partial { channel, text } => {
                                    if root.active_meeting_id == Some(rec_mid) {
                                        let cur_y =
                                            (-root.transcript_scroll.offset().y.as_f32()).max(0.0);
                                        let max_y =
                                            root.transcript_scroll.max_offset().y.as_f32().max(0.0);
                                        let was_at_bottom =
                                            max_y <= 1.0 || (max_y - cur_y) <= 28.0;
                                        root.recording_partial = Some((channel, text));
                                        if was_at_bottom {
                                            cx.spawn(async move |this, cx| {
                                                cx.background_executor()
                                                    .timer(Duration::from_millis(24))
                                                    .await;
                                                let _ = this.update(cx, |r, cx| {
                                                    let new_max = r
                                                        .transcript_scroll
                                                        .max_offset()
                                                        .y
                                                        .as_f32()
                                                        .max(0.0);
                                                    r.transcript_scroll
                                                        .set_offset(point(px(0.0), px(-new_max)));
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }
                                    }
                                }
                                TranscriptEvent::Segment {
                                    channel,
                                    start_ms,
                                    text,
                                } => {
                                    if root
                                        .recording_partial
                                        .as_ref()
                                        .is_some_and(|(ch, _)| *ch == channel)
                                    {
                                        root.recording_partial = None;
                                    }
                                    let speaker = match channel {
                                        SpeakerChannel::Mic => "Me",
                                        SpeakerChannel::Desktop => "Others",
                                    };
                                    let seg_id = root.store.add_segment(
                                        rec_mid, channel, speaker, start_ms, &text,
                                    );
                                    if root.active_meeting_id == Some(rec_mid) {
                                        let cur_y =
                                            (-root.transcript_scroll.offset().y.as_f32()).max(0.0);
                                        let max_y =
                                            root.transcript_scroll.max_offset().y.as_f32().max(0.0);
                                        let was_at_bottom =
                                            max_y <= 1.0 || (max_y - cur_y) <= 28.0;
                                        root.segments.push(TranscriptSegment {
                                            id: seg_id,
                                            meeting_id: rec_mid,
                                            channel,
                                            speaker_label: speaker.to_string(),
                                            start_ms,
                                            text,
                                        });
                                        if was_at_bottom {
                                            cx.spawn(async move |this, cx| {
                                                cx.background_executor()
                                                    .timer(Duration::from_millis(24))
                                                    .await;
                                                let _ = this.update(cx, |r, cx| {
                                                    let new_max = r
                                                        .transcript_scroll
                                                        .max_offset()
                                                        .y
                                                        .as_f32()
                                                        .max(0.0);
                                                    r.transcript_scroll
                                                        .set_offset(point(px(0.0), px(-new_max)));
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }
                                    }
                                }
                                TranscriptEvent::Error(err) => {
                                    root.recording_status = Some(err);
                                }
                                TranscriptEvent::Stopped => {
                                    stopped = true;
                                }
                            }
                        }

                        if stopped {
                            root.recording_session = None;
                            root.recording_meeting_id = None;
                            root.recording_active_channel = None;
                            root.recording_partial = None;
                            root.audio_level = 0.0;
                            // Keep error text visible if one occurred, otherwise clear status
                            if root
                                .recording_status
                                .as_deref()
                                .is_some_and(|s| s.starts_with("Stopping"))
                            {
                                root.recording_status = None;
                            }
                            any_event = true;
                        }

                        if any_event
                            || level_changed
                            || active_changed
                            || root.recording_active_channel.is_some()
                            || root.recording_partial.is_some()
                        {
                            cx.notify();
                        }
                        !stopped
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn toggle_transcript_search(&mut self, cx: &mut Context<Self>) {
        self.transcript_search_open = !self.transcript_search_open;
        let target = if self.transcript_search_open {
            self.focus_target = FocusTarget::TranscriptSearch;
            1.0
        } else {
            self.transcript_search_query.clear();
            self.focus_target = FocusTarget::Notes;
            0.0
        };
        self.reset_caret_blink();
        self.animate_transcript_search(target, cx);
    }

    pub fn focus_transcript_search(&mut self, cx: &mut Context<Self>) {
        if self.transcript_search_open {
            self.focus_target = FocusTarget::TranscriptSearch;
            self.reset_caret_blink();
            cx.notify();
        }
    }

    fn animate_transcript_search(&mut self, target: f32, cx: &mut Context<Self>) {
        self.transcript_search_target = target;
        if (self.transcript_search_progress - target).abs() < 0.001 {
            self.transcript_search_progress = target;
            cx.notify();
            return;
        }
        if self.transcript_search_animating {
            cx.notify();
            return;
        }
        self.transcript_search_animating = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let mut done = false;
                let alive = this
                    .update(cx, |root, cx| {
                        let delta = root.transcript_search_target - root.transcript_search_progress;
                        if delta.abs() < 0.008 {
                            root.transcript_search_progress = root.transcript_search_target;
                            root.transcript_search_animating = false;
                            done = true;
                        } else {
                            root.transcript_search_progress += delta * 0.24;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive || done {
                    break;
                }
            }
        })
        .detach();
    }

    fn save_active_notes(&mut self) {
        if let Some(mid) = self.active_meeting_id {
            let md = self.note_doc.to_markdown();
            self.store.update_meeting_raw_notes(mid, &md);
            if let Some(m) = self.meetings.iter_mut().find(|m| m.id == mid) {
                m.raw_notes = md;
            }
        }
    }

    fn sync_tab_title_for(&mut self, mid: i64, title: &str) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meeting_id == mid) {
            tab.title = if title.trim().is_empty() {
                "Untitled meeting".into()
            } else {
                title.to_string()
            };
        }
    }

    fn title_byte_at(s: &str, char_idx: usize) -> usize {
        s.char_indices()
            .nth(char_idx)
            .map(|(i, _)| i)
            .unwrap_or(s.len())
    }

    fn title_selection_range(&self) -> Option<(usize, usize)> {
        let a = self.title_anchor?;
        if a == self.title_cursor {
            None
        } else if a < self.title_cursor {
            Some((a, self.title_cursor))
        } else {
            Some((self.title_cursor, a))
        }
    }

    fn title_col_for_x(&self, title: &str, click_x: f32, window: &mut Window) -> usize {
        if title.is_empty() {
            return 0;
        }
        let origin_x = self.title_origin_x.get();
        let local_x = (click_x - origin_x).max(0.0);
        if local_x <= 0.0 {
            return 0;
        }
        let scale = window.rem_size().as_f32() / 16.0;
        let shaped = shape_text_line(
            window,
            title,
            rgba(0xffffffff).into(),
            30.0 * scale,
            FontWeight::BOLD,
            FONT_SERIF,
        );
        let byte_idx = shaped.closest_index_for_x(px(local_x)).min(title.len());
        title[..byte_idx].chars().count()
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let mods = ev.keystroke.modifiers;
        let key = ev.keystroke.key.as_str();
        let key_char = ev.keystroke.key_char.as_deref();

        // Modal keyboard capture (Name & Description inputs, Escape, Tab, Enter, Paste)
        if self.create_modal.is_some() {
            if key == "escape" {
                let had_popover = self
                    .create_modal
                    .as_ref()
                    .is_some_and(|m| m.picker_open || m.space_dropdown_open);
                if had_popover {
                    self.close_modal_popovers(cx);
                } else {
                    self.close_create_modal(cx);
                }
                return;
            }
            if key == "tab" {
                if let Some(modal) = self.create_modal.as_mut() {
                    modal.focused_field = match modal.focused_field {
                        CreateModalField::Name => CreateModalField::Description,
                        CreateModalField::Description => CreateModalField::Name,
                    };
                    modal.picker_open = false;
                    modal.space_dropdown_open = false;
                    self.reset_caret_blink();
                    cx.notify();
                }
                return;
            }
            if key == "enter" {
                let is_name = self
                    .create_modal
                    .as_ref()
                    .is_some_and(|m| m.focused_field == CreateModalField::Name);
                let can_submit = self
                    .create_modal
                    .as_ref()
                    .is_some_and(|m| !m.name.trim().is_empty());
                if is_name && can_submit {
                    self.submit_create_modal(cx);
                } else if !is_name {
                    if let Some(modal) = self.create_modal.as_mut() {
                        modal.description.push(' ');
                        self.reset_caret_blink();
                        cx.notify();
                    }
                }
                return;
            }
            if (mods.control || mods.platform) && !mods.alt {
                if key == "v" {
                    if let Some(raw) = cx
                        .read_from_clipboard()
                        .and_then(|item| item.text().map(|s| s.to_string()))
                    {
                        let clean = raw.replace(['\r', '\n'], " ");
                        if let Some(modal) = self.create_modal.as_mut() {
                            match modal.focused_field {
                                CreateModalField::Name => modal.name.push_str(&clean),
                                CreateModalField::Description => modal.description.push_str(&clean),
                            }
                            self.reset_caret_blink();
                            cx.notify();
                        }
                    }
                }
                return;
            }
            if key == "backspace" {
                if let Some(modal) = self.create_modal.as_mut() {
                    match modal.focused_field {
                        CreateModalField::Name => {
                            modal.name.pop();
                        }
                        CreateModalField::Description => {
                            modal.description.pop();
                        }
                    }
                    self.reset_caret_blink();
                    cx.notify();
                }
                return;
            }
            if !mods.control && !mods.alt && !mods.platform {
                let insert_str: Option<&str> = if key == "space" {
                    Some(" ")
                } else if let Some(s) = key_char.filter(|s| !s.chars().any(|c| c.is_control())) {
                    Some(s)
                } else if key.chars().count() == 1 {
                    Some(key)
                } else {
                    None
                };
                if let Some(text) = insert_str {
                    if let Some(modal) = self.create_modal.as_mut() {
                        match modal.focused_field {
                            CreateModalField::Name => modal.name.push_str(text),
                            CreateModalField::Description => modal.description.push_str(text),
                        }
                        self.reset_caret_blink();
                        cx.notify();
                    }
                }
            }
            return;
        }

        // Dismiss transcript popovers or sidebar item dropdown on Escape
        if (self.audio_settings_open || self.model_picker_open) && key == "escape" {
            self.close_transcript_popovers(cx);
            return;
        }
        if self.sidebar_item_menu.is_some() && key == "escape" {
            self.close_sidebar_item_menu(cx);
            return;
        }

        if self.active_meeting_id.is_none() {
            return;
        }

        // Clipboard & Select-All shortcuts in Title or Notes
        if (mods.control || mods.platform) && !mods.alt {
            if self.focus_target == FocusTarget::Title {
                let Some(mid) = self.active_meeting_id else {
                    return;
                };
                match key {
                    "a" => {
                        if let Some(m) = self.meetings.iter().find(|m| m.id == mid) {
                            self.title_anchor = Some(0);
                            self.title_cursor = m.title.chars().count();
                            self.reset_caret_blink();
                            cx.notify();
                        }
                        return;
                    }
                    "c" => {
                        if let Some((s, e)) = self.title_selection_range() {
                            if let Some(m) = self.meetings.iter().find(|m| m.id == mid) {
                                let sb = Self::title_byte_at(&m.title, s);
                                let eb = Self::title_byte_at(&m.title, e);
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    m.title[sb..eb].to_string(),
                                ));
                            }
                        }
                        return;
                    }
                    "x" => {
                        if let Some((s, e)) = self.title_selection_range() {
                            let mut updated = None;
                            if let Some(m) = self.meetings.iter_mut().find(|m| m.id == mid) {
                                let sb = Self::title_byte_at(&m.title, s);
                                let eb = Self::title_byte_at(&m.title, e);
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    m.title[sb..eb].to_string(),
                                ));
                                m.title.drain(sb..eb);
                                self.title_cursor = s;
                                self.title_anchor = None;
                                updated = Some(m.title.clone());
                            }
                            if let Some(t) = updated {
                                self.store.update_meeting_title(mid, &t);
                                self.sync_tab_title_for(mid, &t);
                                self.reset_caret_blink();
                                cx.notify();
                            }
                        }
                        return;
                    }
                    "v" => {
                        if let Some(raw) = cx
                            .read_from_clipboard()
                            .and_then(|item| item.text().map(|s| s.to_string()))
                        {
                            let clean = raw.replace(['\r', '\n'], " ");
                            let sel = self.title_selection_range();
                            let mut updated = None;
                            if let Some(m) = self.meetings.iter_mut().find(|m| m.id == mid) {
                                if let Some((s, e)) = sel {
                                    let sb = Self::title_byte_at(&m.title, s);
                                    let eb = Self::title_byte_at(&m.title, e);
                                    m.title.drain(sb..eb);
                                    self.title_cursor = s;
                                    self.title_anchor = None;
                                }
                                let bi = Self::title_byte_at(&m.title, self.title_cursor);
                                m.title.insert_str(bi, &clean);
                                self.title_cursor += clean.chars().count();
                                updated = Some(m.title.clone());
                            }
                            if let Some(t) = updated {
                                self.store.update_meeting_title(mid, &t);
                                self.sync_tab_title_for(mid, &t);
                                self.reset_caret_blink();
                                cx.notify();
                            }
                        }
                        return;
                    }
                    _ => {}
                }
                return;
            }
            if self.view_mode == NoteViewMode::Enhanced && self.focus_target != FocusTarget::Title {
                match key {
                    "a" => {
                        self.enhanced_doc.select_all();
                        cx.notify();
                        return;
                    }
                    "c" => {
                        self.copy_enhanced_notes(cx);
                        return;
                    }
                    _ => return,
                }
            }
            if self.focus_target == FocusTarget::Notes && self.view_mode == NoteViewMode::MyNotes {
                match key {
                    "a" => {
                        self.note_doc.select_all();
                        self.reset_caret_blink();
                        cx.notify();
                        return;
                    }
                    "c" => {
                        if let Some(sel) = self.note_doc.selected_text() {
                            cx.write_to_clipboard(ClipboardItem::new_string(sel));
                        }
                        return;
                    }
                    "x" => {
                        if let Some(sel) = self.note_doc.selected_text() {
                            cx.write_to_clipboard(ClipboardItem::new_string(sel));
                            let prev = self.note_doc.to_markdown();
                            if self.note_doc.delete_selection() {
                                self.undo_stack.push(prev);
                                self.redo_stack.clear();
                                self.save_active_notes();
                                self.reset_caret_blink();
                                cx.notify();
                            }
                        }
                        return;
                    }
                    "v" => {
                        if let Some(text) = cx
                            .read_from_clipboard()
                            .and_then(|item| item.text().map(|s| s.to_string()))
                        {
                            let prev = self.note_doc.to_markdown();
                            if self.note_doc.insert_str(&text) {
                                self.undo_stack.push(prev);
                                self.redo_stack.clear();
                                self.save_active_notes();
                                self.reset_caret_blink();
                                cx.notify();
                            }
                        }
                        return;
                    }
                    _ => {}
                }
            }
            return;
        }
        if mods.alt {
            return;
        }

        self.reset_caret_blink();

        match self.focus_target {
            FocusTarget::Title => {
                let Some(mid) = self.active_meeting_id else {
                    return;
                };
                let extend = mods.shift;
                let sel = self.title_selection_range();
                let mut updated_title = None;
                if let Some(m) = self.meetings.iter_mut().find(|m| m.id == mid) {
                    let len = m.title.chars().count();
                    self.title_cursor = self.title_cursor.min(len);
                    match key {
                        "left" => {
                            if !extend {
                                if let Some((s, _)) = sel {
                                    self.title_cursor = s;
                                    self.title_anchor = None;
                                } else {
                                    self.title_cursor = self.title_cursor.saturating_sub(1);
                                }
                            } else {
                                if self.title_anchor.is_none() {
                                    self.title_anchor = Some(self.title_cursor);
                                }
                                self.title_cursor = self.title_cursor.saturating_sub(1);
                            }
                            cx.notify();
                            return;
                        }
                        "right" => {
                            if !extend {
                                if let Some((_, e)) = sel {
                                    self.title_cursor = e;
                                    self.title_anchor = None;
                                } else if self.title_cursor < len {
                                    self.title_cursor += 1;
                                }
                            } else {
                                if self.title_anchor.is_none() {
                                    self.title_anchor = Some(self.title_cursor);
                                }
                                if self.title_cursor < len {
                                    self.title_cursor += 1;
                                }
                            }
                            cx.notify();
                            return;
                        }
                        "home" => {
                            if extend {
                                if self.title_anchor.is_none() {
                                    self.title_anchor = Some(self.title_cursor);
                                }
                            } else {
                                self.title_anchor = None;
                            }
                            self.title_cursor = 0;
                            cx.notify();
                            return;
                        }
                        "end" => {
                            if extend {
                                if self.title_anchor.is_none() {
                                    self.title_anchor = Some(self.title_cursor);
                                }
                            } else {
                                self.title_anchor = None;
                            }
                            self.title_cursor = len;
                            cx.notify();
                            return;
                        }
                        "backspace" => {
                            if let Some((s, e)) = sel {
                                let sb = Self::title_byte_at(&m.title, s);
                                let eb = Self::title_byte_at(&m.title, e);
                                m.title.drain(sb..eb);
                                self.title_cursor = s;
                                self.title_anchor = None;
                                updated_title = Some(m.title.clone());
                            } else if self.title_cursor > 0 {
                                let eb = Self::title_byte_at(&m.title, self.title_cursor);
                                let sb = Self::title_byte_at(&m.title, self.title_cursor - 1);
                                m.title.drain(sb..eb);
                                self.title_cursor -= 1;
                                updated_title = Some(m.title.clone());
                            }
                        }
                        "enter" | "down" => {
                            self.commit_placeholder_title_if_empty();
                            self.title_anchor = None;
                            self.focus_target = FocusTarget::Notes;
                            cx.notify();
                            return;
                        }
                        "space" => {
                            if let Some((s, e)) = sel {
                                let sb = Self::title_byte_at(&m.title, s);
                                let eb = Self::title_byte_at(&m.title, e);
                                m.title.drain(sb..eb);
                                self.title_cursor = s;
                                self.title_anchor = None;
                            }
                            let bi = Self::title_byte_at(&m.title, self.title_cursor);
                            m.title.insert(bi, ' ');
                            self.title_cursor += 1;
                            updated_title = Some(m.title.clone());
                        }
                        _ => {
                            if let Some(ch) =
                                key_char.filter(|s| !s.chars().any(|c| c.is_control()))
                            {
                                if let Some((s, e)) = sel {
                                    let sb = Self::title_byte_at(&m.title, s);
                                    let eb = Self::title_byte_at(&m.title, e);
                                    m.title.drain(sb..eb);
                                    self.title_cursor = s;
                                    self.title_anchor = None;
                                }
                                let bi = Self::title_byte_at(&m.title, self.title_cursor);
                                m.title.insert_str(bi, ch);
                                self.title_cursor += ch.chars().count();
                                updated_title = Some(m.title.clone());
                            }
                        }
                    }
                }
                if let Some(t) = updated_title {
                    self.store.update_meeting_title(mid, &t);
                    self.sync_tab_title_for(mid, &t);
                    cx.notify();
                }
            }
            FocusTarget::TranscriptSearch => match key {
                "backspace" => {
                    self.transcript_search_query.pop();
                    cx.notify();
                }
                "escape" => {
                    self.transcript_search_open = false;
                    self.transcript_search_query.clear();
                    self.focus_target = FocusTarget::Notes;
                    cx.notify();
                }
                "space" => {
                    self.transcript_search_query.push(' ');
                    cx.notify();
                }
                _ => {
                    if let Some(ch) = key_char.filter(|s| !s.chars().any(|c| c.is_control())) {
                        self.transcript_search_query.push_str(ch);
                        cx.notify();
                    }
                }
            },
            FocusTarget::Notes => {
                if self.view_mode != NoteViewMode::MyNotes {
                    return;
                }
                // Intercept navigation & Enter/Escape while the `/` slash menu is open.
                if let Some(sm) = self.slash_menu.clone() {
                    if let Some(query) = self.note_doc.slash_query(sm.block_idx, sm.slash_col) {
                        let items = SlashCommand::filtered(&query);
                        match key {
                            "escape" => {
                                self.slash_menu = None;
                                cx.notify();
                                return;
                            }
                            "up" if !items.is_empty() => {
                                if let Some(s) = self.slash_menu.as_mut() {
                                    s.selected = if s.selected == 0 {
                                        items.len() - 1
                                    } else {
                                        s.selected - 1
                                    };
                                }
                                cx.notify();
                                return;
                            }
                            "down" if !items.is_empty() => {
                                if let Some(s) = self.slash_menu.as_mut() {
                                    s.selected = (s.selected + 1) % items.len();
                                }
                                cx.notify();
                                return;
                            }
                            "enter" if !items.is_empty() => {
                                let cmd = items[sm.selected.min(items.len() - 1)];
                                self.execute_slash_command(cmd, cx);
                                return;
                            }
                            _ => {}
                        }
                    } else {
                        self.slash_menu = None;
                    }
                }

                let prev = self.note_doc.to_markdown();
                let extend = mods.shift;
                let typed_slash = key_char == Some("/");
                let col_before = self.note_doc.cursor_col;
                let block_before = self.note_doc.cursor_block;

                let changed = match key {
                    "tab" => self.note_doc.indent_current(mods.shift),
                    "enter" => self.note_doc.enter(),
                    "backspace" => self.note_doc.backspace(),
                    "left" => {
                        self.note_doc.move_left(extend);
                        false
                    }
                    "right" => {
                        self.note_doc.move_right(extend);
                        false
                    }
                    "up" => {
                        self.note_doc.move_up(extend);
                        false
                    }
                    "down" => {
                        self.note_doc.move_down(extend);
                        false
                    }
                    "home" => {
                        self.note_doc.move_home(extend);
                        false
                    }
                    "end" => {
                        self.note_doc.move_end(extend);
                        false
                    }
                    "space" => {
                        self.slash_menu = None;
                        self.note_doc.insert_str(" ")
                    }
                    _ => {
                        if let Some(ch) = key_char.filter(|s| !s.chars().any(|c| c.is_control())) {
                            self.note_doc.insert_str(ch)
                        } else {
                            false
                        }
                    }
                };

                if typed_slash && changed {
                    self.slash_menu = Some(SlashMenuState {
                        block_idx: block_before,
                        slash_col: col_before,
                        selected: 0,
                    });
                } else if let Some(sm) = self.slash_menu.as_mut() {
                    match self.note_doc.slash_query(sm.block_idx, sm.slash_col) {
                        Some(q) => {
                            let items = SlashCommand::filtered(&q);
                            if items.is_empty() {
                                self.slash_menu = None;
                            } else {
                                sm.selected = sm.selected.min(items.len() - 1);
                            }
                        }
                        None => self.slash_menu = None,
                    }
                }

                if changed {
                    self.undo_stack.push(prev);
                    self.redo_stack.clear();
                    self.save_active_notes();
                }
                cx.notify();
            }
        }
    }

    // ---------- Meeting View Renderer ----------

    fn render_meeting_view(
        &self,
        t: &Theme,
        meeting: &MeetingRecord,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let root = cx.entity().downgrade();
        let active_folder = meeting
            .folder_id
            .and_then(|fid| self.folders.iter().find(|f| f.id == fid));
        let folder_label = active_folder
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "Add to folder".into());
        let folder_icon = active_folder
            .map(|f| icon_by_name(&f.icon))
            .unwrap_or(ICON_FOLDER);
        let folder_icon_color = active_folder
            .map(|f| t.tag_color(f.color).fg)
            .unwrap_or(t.text_muted);

        let is_recording = self.recording_meeting_id == Some(meeting.id);
        let t_copy = *t;
        let mid = meeting.id;

        let vm_p = self.view_mode_progress.clamp(0.0, 1.0);
        let vm_eased = vm_p * vm_p * (3.0 - 2.0 * vm_p);
        let left_w = 94.0 - 60.0 * vm_eased;
        let right_w = 34.0 + 80.0 * vm_eased;
        let ind_left = left_w * vm_eased;
        let ind_w = left_w * (1.0 - vm_eased) + right_w * vm_eased;
        let my_notes_op = (1.0 - vm_eased * 1.8).clamp(0.0, 1.0);
        let enhanced_op = ((vm_eased - 0.35) / 0.65).clamp(0.0, 1.0);

        let tr_p = self.transcript_progress.clamp(0.0, 1.0);
        let tr_eased = tr_p * tr_p * (3.0 - 2.0 * tr_p);

        // Keep notes dead-center whenever there's room; smoothly glide left (and back right!)
        // proportionally with `tr_eased` if the right-side transcript card would overlap the notes.
        let scale = (window.rem_size().as_f32() / 16.0).max(0.5);
        let vp_rem = window.viewport_size().width.as_f32() / scale;
        let canvas_rem = (vp_rem - SIDEBAR_WIDTH * self.sidebar_progress).max(0.0);
        let center_margin = ((canvas_rem - self.note_col_width) * 0.5).max(0.0);
        let full_card_reserve = self.transcript_rail_width + 32.0;
        let full_overlap = (full_card_reserve - center_margin).max(0.0);
        let avail_left = (center_margin - 24.0).max(0.0);
        let note_shift_left = full_overlap.min(avail_left) * tr_eased;

        let show_tt = |id: &str| {
            self.toolbar_tooltip_display.as_deref() == Some(id)
                && self.toolbar_tooltip_progress > 0.005
        };
        let tr_btn_fade = if self.transcript_expanded {
            1.0
        } else {
            self.fade("tb-transcript")
        };
        let play_btn_fade = self.fade("tb-play-stop");
        let my_notes_hov = if self.view_mode == NoteViewMode::Enhanced {
            self.fade("tb-my-notes-hov")
        } else {
            0.0
        };
        let enhanced_hov = if self.view_mode == NoteViewMode::MyNotes {
            self.fade("tb-enhanced-hov")
        } else {
            0.0
        };
        let folder_btn_fade = if self.folder_picker_open {
            1.0
        } else {
            self.fade("tb-folder-btn")
        };
        let folder_btn_bg = crate::theme::lerp_rgb(t.bg_canvas, t.bg_hover, folder_btn_fade);

        // Top Note Toolbar directly below the TopBar tabs (exact 4px padding on all sides)
        let note_toolbar = div()
            .id("note-toolbar")
            .w_full()
            .p(rem(4.))
            .flex_shrink_0()
            .bg(rgba(t.bg_canvas))
            .border_b_1()
            .border_color(rgba(t.border_color))
            .flex()
            .flex_row()
            .items_center()
            // Left group: [My notes | Enhanced] toggle + Folder dropdown
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(6.))
                    // Segmented toggle with bg_canvas, border_subtle, hover fade on inactive side, and Enhanced dropdown
                    .child(
                        div()
                            .relative()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .relative()
                                    .h(rem(28.))
                                    .rounded(rem(9.))
                                    .bg(rgba(t.bg_canvas))
                                    .border_1()
                                    .border_color(rgba(t.border_subtle))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .overflow_hidden()
                                    // Sliding active highlight
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom_0()
                                            .left(rem(ind_left))
                                            .w(rem(ind_w))
                                            .rounded(rem(8.))
                                            .bg(rgba(t.bg_elevated))
                                            .shadow(vec![t.shadow_sm()]),
                                    )
                                    // Left segment: My notes (collapses to icon-only when Enhanced)
                                    .child(
                                        div()
                                            .id("pill-my-notes")
                                            .relative()
                                            .w(rem(left_w))
                                            .h_full()
                                            .bg(rgba(with_alpha(t.bg_sunken, my_notes_hov)))
                                            .cursor_pointer()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_center()
                                            .gap(rem(6.0 * (1.0 - vm_eased)))
                                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                                this.animate_fade(
                                                    "tb-my-notes-hov",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            }))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.set_view_mode(NoteViewMode::MyNotes, cx);
                                                    cx.stop_propagation();
                                                }),
                                            )
                                            .child(
                                                svg()
                                                    .data(ICON_LINES)
                                                    .w(rem(14.))
                                                    .h(rem(14.))
                                                    .flex_shrink_0()
                                                    .text_color(rgba(t.text_secondary)),
                                            )
                                            .when(my_notes_op > 0.01, |el| {
                                                el.child(
                                                    div()
                                                        .w(rem(56.0 * (1.0 - vm_eased)))
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .opacity(my_notes_op)
                                                        .font_family(FONT_UI)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(rem(12.))
                                                        .text_color(rgba(t.text_primary))
                                                        .child("My notes"),
                                                )
                                            }),
                                    )
                                    // Right segment: Enhanced (expands smoothly with label + small chevron)
                                    .child(
                                        div()
                                            .id("pill-enhanced")
                                            .relative()
                                            .w(rem(right_w))
                                            .h_full()
                                            .bg(rgba(with_alpha(t.bg_sunken, enhanced_hov)))
                                            .cursor_pointer()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_center()
                                            .gap(rem(4.0 * vm_eased))
                                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                                this.animate_fade(
                                                    "tb-enhanced-hov",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            }))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    if this.view_mode == NoteViewMode::Enhanced {
                                                        this.enhanced_menu_open =
                                                            !this.enhanced_menu_open;
                                                        this.folder_picker_open = false;
                                                        cx.notify();
                                                    } else {
                                                        this.set_view_mode(
                                                            NoteViewMode::Enhanced,
                                                            cx,
                                                        );
                                                    }
                                                    cx.stop_propagation();
                                                }),
                                            )
                                            .child(
                                                svg()
                                                    .data(ICON_SPARK)
                                                    .w(rem(14.))
                                                    .h(rem(14.))
                                                    .flex_shrink_0()
                                                    .text_color(rgba(crate::theme::lerp_rgb(
                                                        t.text_secondary,
                                                        t.text_muted,
                                                        vm_eased,
                                                    ))),
                                            )
                                            .when(enhanced_op > 0.01, |el| {
                                                el.child(
                                                    div()
                                                        .w(rem(58.0 * vm_eased))
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .opacity(enhanced_op)
                                                        .font_family(FONT_UI)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(rem(12.))
                                                        .text_color(rgba(t.text_primary))
                                                        .child("Enhanced"),
                                                )
                                                .child(
                                                    div()
                                                        .w(rem(11.0 * vm_eased))
                                                        .h(rem(11.))
                                                        .overflow_hidden()
                                                        .opacity(enhanced_op)
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            svg()
                                                                .data(ICON_CHEVRON_DOWN)
                                                                .w(rem(10.))
                                                                .h(rem(10.))
                                                                .text_color(rgba(t.text_muted)),
                                                        ),
                                                )
                                            }),
                                    ),
                            )
                            .when(self.enhanced_menu_open, |el| {
                                el.child(self.render_enhanced_menu(&t_copy, cx))
                            }),
                    )
                    // Folder dropdown directly to the right of the notes toggle (bg_canvas + border_subtle + hover fade)
                    .child(
                        div()
                            .relative()
                            .child(
                                div()
                                    .id("pill-add-folder")
                                    .h(rem(28.))
                                    .px(rem(9.))
                                    .rounded(rem(9.))
                                    .bg(rgba(folder_btn_bg))
                                    .border_1()
                                    .border_color(rgba(t.border_subtle))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(6.))
                                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                        this.animate_fade(
                                            "tb-folder-btn",
                                            if *hovered { 1.0 } else { 0.0 },
                                            cx,
                                        );
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.folder_picker_open = !this.folder_picker_open;
                                            this.enhanced_menu_open = false;
                                            cx.notify();
                                            cx.stop_propagation();
                                        }),
                                    )
                                    .child(
                                        svg()
                                            .data(folder_icon)
                                            .w(rem(14.))
                                            .h(rem(14.))
                                            .flex_shrink_0()
                                            .text_color(rgba(folder_icon_color)),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_UI)
                                            .text_size(rem(12.))
                                            .whitespace_nowrap()
                                            .text_color(rgba(t.text_secondary))
                                            .child(folder_label),
                                    ),
                            )
                            .when(self.folder_picker_open, |el| {
                                el.child(self.render_folder_picker(
                                    &t_copy,
                                    mid,
                                    meeting.space_id,
                                    cx,
                                ))
                            }),
                    ),
            )
            // Dead center: square Transcript button (left) + square Play/Stop button (right)
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(4.))
                    // Square Transcript button (morphs into reactive waveform while recording;
                    // pastel red when silent/flat)
                    .child(
                        div()
                            .id("toolbar-transcript-btn")
                            .relative()
                            .w(rem(28.))
                            .h(rem(28.))
                            .rounded(rem(8.))
                            .bg(rgba(with_alpha(t.bg_active, tr_btn_fade)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                this.animate_fade(
                                    "tb-transcript",
                                    if *hovered { 1.0 } else { 0.0 },
                                    cx,
                                );
                                if *hovered {
                                    this.set_toolbar_tooltip_hover(Some("tb-transcript"), cx);
                                } else {
                                    this.clear_toolbar_tooltip_hover("tb-transcript", cx);
                                }
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.dismiss_toolbar_tooltip("tb-transcript", cx);
                                    this.toggle_transcript(cx);
                                    cx.stop_propagation();
                                }),
                            )
                            .child(if is_recording {
                                render_live_waveform(
                                    self.audio_level,
                                    t.success,
                                    t.error,
                                    self.recording_anim_epoch.elapsed().as_secs_f32(),
                                )
                            } else {
                                svg()
                                    .data(ICON_TRANSCRIPT)
                                    .w(rem(19.))
                                    .h(rem(19.))
                                    .text_color(rgba(crate::theme::lerp_rgb(
                                        t.text_secondary,
                                        t.text_primary,
                                        tr_btn_fade,
                                    )))
                                    .into_any_element()
                            })
                            .when(show_tt("tb-transcript"), |el| {
                                el.child(render_anchored_tooltip(
                                    if self.transcript_expanded {
                                        "Hide Transcript"
                                    } else {
                                        "Show Transcript"
                                    },
                                    None,
                                    self.toolbar_tooltip_progress,
                                    t,
                                ))
                            }),
                    )
                    // Square Play / Stop transcription button (same normal colors & 20px icon size)
                    .child(
                        div()
                            .id("toolbar-play-stop-btn")
                            .relative()
                            .w(rem(28.))
                            .h(rem(28.))
                            .rounded(rem(8.))
                            .bg(rgba(with_alpha(t.bg_active, play_btn_fade)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                this.animate_fade(
                                    "tb-play-stop",
                                    if *hovered { 1.0 } else { 0.0 },
                                    cx,
                                );
                                if *hovered {
                                    this.set_toolbar_tooltip_hover(Some("tb-play-stop"), cx);
                                } else {
                                    this.clear_toolbar_tooltip_hover("tb-play-stop", cx);
                                }
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.dismiss_toolbar_tooltip("tb-play-stop", cx);
                                    this.toggle_recording(cx);
                                    cx.stop_propagation();
                                }),
                            )
                            .child(
                                svg()
                                    .data(if is_recording { ICON_STOP } else { ICON_PLAY })
                                    .w(rem(20.))
                                    .h(rem(20.))
                                    .text_color(rgba(crate::theme::lerp_rgb(
                                        t.text_secondary,
                                        t.text_primary,
                                        play_btn_fade,
                                    ))),
                            )
                            .when(show_tt("tb-play-stop"), |el| {
                                el.child(render_anchored_tooltip(
                                    if is_recording {
                                        "Stop Transcription"
                                    } else {
                                        "Start Transcription"
                                    },
                                    None,
                                    self.toolbar_tooltip_progress,
                                    t,
                                ))
                            }),
                    ),
            )
            // Right spacer to keep center buttons dead-center
            .child(div().flex_1().min_w(px(0.)));

        div()
            .id("meeting-canvas-shell")
            .relative()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .bg(rgba(t.bg_canvas))
            .flex()
            .flex_col()
            .child(note_toolbar)
            // Centered notes canvas + vertically centered right-side Transcript card overlay
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("meeting-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .items_center()
                            .pl(rem(32.))
                            .pr(rem(32.0 + 2.0 * note_shift_left))
                            .pt(rem(30.))
                            .pb(rem(88.))
                            .child(
                                div()
                                    .w_full()
                                    .max_w(rem(self.note_col_width))
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_col()
                                    // Editable Libre Baskerville Serif Title with ShapedLine click-to-cursor & highlight
                                    .child({
                                        let title_str = meeting.title.clone();
                                let title_focused = self.focus_target == FocusTarget::Title;
                                let title_sel = if title_focused {
                                    self.title_selection_range().map(|(s, e)| {
                                        (
                                            Self::title_byte_at(&title_str, s),
                                            Self::title_byte_at(&title_str, e),
                                        )
                                    })
                                } else {
                                    None
                                };
                                let title_caret_byte = if title_focused
                                    && title_sel.is_none()
                                    && self.caret_visible()
                                {
                                    Some(Self::title_byte_at(&title_str, self.title_cursor))
                                } else {
                                    None
                                };
                                let origin_ref = self.title_origin_x.clone();
                                let title_for_down = title_str.clone();
                                let title_for_move = title_str.clone();
                                let sel_color = t.selection;
                                let caret_color = t.text_primary;

                                div()
                                    .id("meeting-title")
                                    .relative()
                                    .w_full()
                                    .min_h(rem(38.))
                                    .cursor_text()
                                    .flex()
                                    .items_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                                            this.focus_target = FocusTarget::Title;
                                            this.folder_picker_open = false;
                                            this.close_menu(cx);
                                            if ev.click_count >= 2 {
                                                this.title_anchor = Some(0);
                                                this.title_cursor = title_for_down.chars().count();
                                                this.title_selecting = false;
                                            } else {
                                                let col = this.title_col_for_x(
                                                    &title_for_down,
                                                    ev.position.x.as_f32(),
                                                    window,
                                                );
                                                if ev.modifiers.shift {
                                                    if this.title_anchor.is_none() {
                                                        this.title_anchor = Some(this.title_cursor);
                                                    }
                                                } else {
                                                    this.title_anchor = None;
                                                }
                                                this.title_cursor = col;
                                                this.title_selecting = true;
                                            }
                                            this.reset_caret_blink();
                                            cx.notify();
                                            cx.stop_propagation();
                                        }),
                                    )
                                    .on_mouse_move(cx.listener(
                                        move |this, ev: &MouseMoveEvent, window, cx| {
                                            if this.title_selecting
                                                && ev.pressed_button == Some(MouseButton::Left)
                                            {
                                                let col = this.title_col_for_x(
                                                    &title_for_move,
                                                    ev.position.x.as_f32(),
                                                    window,
                                                );
                                                if this.title_anchor.is_none() {
                                                    this.title_anchor = Some(this.title_cursor);
                                                }
                                                if this.title_cursor != col {
                                                    this.title_cursor = col;
                                                    cx.notify();
                                                }
                                            }
                                        },
                                    ))
                                    // Record title origin.x
                                    .child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, _, _| {
                                                origin_ref.set(bounds.origin.x.as_f32());
                                            },
                                        )
                                        .absolute()
                                        .inset_0(),
                                    )
                                    // Title selection highlight behind uninterrupted text
                                    .when_some(title_sel, |el, (s_byte, e_byte)| {
                                        let text_for_sel = title_str.clone();
                                        el.child(
                                            canvas(
                                                |_, _, _| {},
                                                move |bounds, _, window, _| {
                                                    let scale = window.rem_size().as_f32() / 16.0;
                                                    let shaped = shape_text_line(
                                                        window,
                                                        &text_for_sel,
                                                        rgba(0xffffffff).into(),
                                                        30.0 * scale,
                                                        FontWeight::BOLD,
                                                        FONT_SERIF,
                                                    );
                                                    let x0 = shaped.x_for_index(s_byte);
                                                    let x1 = shaped.x_for_index(e_byte);
                                                    let w = (x1 - x0).max(px(6.0 * scale));
                                                    let rect = Bounds::new(
                                                        point(
                                                            bounds.origin.x + x0,
                                                            bounds.origin.y + px(2.0 * scale),
                                                        ),
                                                        gpui_size(
                                                            w,
                                                            (bounds.size.height - px(4.0 * scale))
                                                                .max(px(8.0)),
                                                        ),
                                                    );
                                                    window.paint_quad(
                                                        fill(rect, rgba(sel_color))
                                                            .corner_radii(px(4.0 * scale)),
                                                    );
                                                },
                                            )
                                            .absolute()
                                            .inset_0(),
                                        )
                                    })
                                    // Uninterrupted title text
                                    .child(
                                        div()
                                            .w_full()
                                            .font_family(FONT_SERIF)
                                            .font_weight(FontWeight::BOLD)
                                            .text_size(rem(30.))
                                            .line_height(rem(38.))
                                            .text_color(rgba(if title_str.is_empty() {
                                                t.text_faint
                                            } else {
                                                t.text_primary
                                            }))
                                            .child(if title_str.is_empty() {
                                                "Untitled meeting".to_string()
                                            } else {
                                                title_str.clone()
                                            }),
                                    )
                                    // DPI-snapped blinking caret on top
                                    .when_some(title_caret_byte, |el, c_byte| {
                                        let text_for_caret = title_str;
                                        el.child(
                                            canvas(
                                                |_, _, _| {},
                                                move |bounds, _, window, _| {
                                                    let scale = window.rem_size().as_f32() / 16.0;
                                                    let x = if text_for_caret.is_empty() || c_byte == 0 {
                                                        px(0.0)
                                                    } else {
                                                        let shaped = shape_text_line(
                                                            window,
                                                            &text_for_caret,
                                                            rgba(0xffffffff).into(),
                                                            30.0 * scale,
                                                            FontWeight::BOLD,
                                                            FONT_SERIF,
                                                        );
                                                        shaped.x_for_index(c_byte)
                                                    };
                                                    let sf = window.scale_factor();
                                                    let cx_pos = ((bounds.origin.x + x).as_f32() * sf)
                                                        .round()
                                                        / sf;
                                                    let cw = (1.0 * sf).round().max(1.0) / sf;
                                                    let ch = px(30.0 * scale);
                                                    let cy = bounds.origin.y
                                                        + (bounds.size.height - ch) * 0.5;
                                                    let rect = Bounds::new(
                                                        point(px(cx_pos), cy),
                                                        gpui_size(px(cw), ch),
                                                    );
                                                    window.paint_quad(fill(rect, rgba(caret_color)));
                                                },
                                            )
                                            .absolute()
                                            .inset_0(),
                                        )
                                    })
                            })
                            // Note body
                            .child(div().mt(rem(18.)).w_full().min_w(px(0.)).child(
                                match self.view_mode {
                                    NoteViewMode::MyNotes => render_block_editor(
                                        t,
                                        root.clone(),
                                        &self.note_doc,
                                        self.focus_target == FocusTarget::Notes,
                                        self.caret_visible(),
                                        &self.fades,
                                        self.block_text_bounds.clone(),
                                        self.slash_menu.as_ref(),
                                    ),
                                    NoteViewMode::Enhanced => render_enhanced_view(
                                        t,
                                        root.clone(),
                                        &meeting.enhanced_notes,
                                        &self.enhanced_doc,
                                        &self.enhanced_from_user,
                                        &self.enhanced_grounded,
                                        self.enhanced_text_bounds.clone(),
                                        self.enhance_session
                                            .as_ref()
                                            .is_some_and(|s| s.meeting_id == mid),
                                        self.enhance_status.as_deref(),
                                        self.hovered_enhanced_bullet,
                                    ),
                                },
                            )),
                    ),
                    )
                    // Vertically centered right-side Transcript card with max height
                    .when(tr_p > 0.005, |el| {
                        let slide_right = 16.0 - 20.0 * (1.0 - tr_eased);
                        el.child(
                            div()
                                .absolute()
                                .top(rem(16.))
                                .bottom(rem(16.))
                                .right(rem(slide_right))
                                .opacity(tr_eased)
                                .flex()
                                .flex_col()
                                .justify_center()
                                .child(
                                    div()
                                        .w(rem(self.transcript_rail_width))
                                        .h_full()
                                        .max_h(rem(520.))
                                        .child(render_transcript_rail(
                                            t,
                                            root,
                                            &self.segments,
                                            self.transcript_rail_width,
                                            is_recording,
                                            if is_recording {
                                                self.recording_active_channel
                                            } else {
                                                None
                                            },
                                            if is_recording {
                                                self.recording_partial
                                                    .as_ref()
                                                    .map(|(ch, s)| (*ch, s.as_str()))
                                            } else {
                                                None
                                            },
                                            self.recording_anim_epoch.elapsed().as_secs_f32(),
                                            self.recording_status.as_deref(),
                                            &self.transcript_scroll,
                                            self.transcript_scrollbar_drag.is_some(),
                                            self.audio_settings_open,
                                            self.model_picker_open,
                                            self.transcript_popover_progress,
                                            &self.selected_asr,
                                            &self.audio_inputs,
                                            &self.audio_outputs,
                                            self.selected_input_device.as_deref(),
                                            self.selected_output_device.as_deref(),
                                            &self.fades,
                                            self.toolbar_tooltip_display.as_deref(),
                                            self.toolbar_tooltip_progress,
                                            &self.transcript_search_query,
                                            self.transcript_search_open,
                                            self.transcript_search_progress,
                                            self.focus_target == FocusTarget::TranscriptSearch
                                                && self.caret_visible(),
                                        )),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }

    /// Enhanced template dropdown anchored right below the Enhanced segment of the toggle.
    fn render_enhanced_menu(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let regen_fade = self.fade("enh-menu-regen");
        let show_regen_tt = self.toolbar_tooltip_display.as_deref() == Some("enh-regen")
            && self.toolbar_tooltip_progress > 0.005;

        deferred(
            div()
                .id("enhanced-template-menu")
                .occlude()
                .absolute()
                .top(rem(32.))
                .left(rem(34.))
                .w(rem(196.))
                .px(rem(PANEL_PADDING_X))
                .py(rem(PANEL_PADDING_Y))
                .gap(rem(2.))
                .rounded(rem(10.))
                .bg(rgba(t.bg_canvas))
                .border_1()
                .border_color(rgba(t.border_color))
                .shadow(vec![t.shadow_lg()])
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("enh-tpl-enhanced")
                        .h(rem(ENTRY_HEIGHT))
                        .pl(rem(7.))
                        .pr(rem(3.))
                        .rounded(rem(8.))
                        .bg(rgba(t.bg_active))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(rem(6.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(7.))
                                .child(
                                    svg()
                                        .data(ICON_SPARK)
                                        .w(rem(13.))
                                        .h(rem(13.))
                                        .flex_shrink_0()
                                        .text_color(rgba(t.text_muted)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_family(FONT_UI)
                                        .font_weight(WEIGHT_MEDIUM)
                                        .text_color(rgba(t.text_primary))
                                        .child("Enhanced"),
                                ),
                        )
                        .child(
                            div()
                                .id("enh-menu-regen-btn")
                                .relative()
                                .w(rem(22.))
                                .h(rem(22.))
                                .rounded(rem(6.))
                                .bg(rgba(with_alpha(t.bg_hover, regen_fade)))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                    this.animate_fade(
                                        "enh-menu-regen",
                                        if *hovered { 1.0 } else { 0.0 },
                                        cx,
                                    );
                                    if *hovered {
                                        this.set_toolbar_tooltip_hover(Some("enh-regen"), cx);
                                    } else {
                                        this.clear_toolbar_tooltip_hover("enh-regen", cx);
                                    }
                                }))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.dismiss_toolbar_tooltip("enh-regen", cx);
                                        this.enhanced_menu_open = false;
                                        this.start_enhancement(cx);
                                        cx.stop_propagation();
                                    }),
                                )
                                .child(
                                    svg()
                                        .data(ICON_REGENERATE)
                                        .w(rem(13.))
                                        .h(rem(13.))
                                        .text_color(rgba(crate::theme::lerp_rgb(
                                            t.text_muted,
                                            t.text_primary,
                                            regen_fade,
                                        ))),
                                )
                                .when(show_regen_tt, |el| {
                                    el.child(render_anchored_tooltip(
                                        "Regenerate",
                                        None,
                                        self.toolbar_tooltip_progress,
                                        t,
                                    ))
                                }),
                        ),
                ),
        )
        .with_priority(950)
        .into_any_element()
    }

    /// Folder picker styled identically to Peeklet's `dropdown.rs`
    /// (`bg_canvas`, `border_subtle`, `rounded(10)`, `shadow_lg`, `ENTRY_HEIGHT`, `rounded(8)` items).
    fn render_folder_picker(
        &self,
        t: &Theme,
        meeting_id: i64,
        current_space_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t_copy = *t;
        deferred(
            div()
                .id("folder-picker-menu")
                .occlude()
                .absolute()
                .top(rem(34.))
                .left_0()
                .w(rem(200.))
                .px(rem(PANEL_PADDING_X))
                .py(rem(PANEL_PADDING_Y))
                .gap(rem(2.))
                .rounded(rem(10.))
                .bg(rgba(t.bg_canvas))
                .border_1()
                .border_color(rgba(t.border_color))
                .shadow(vec![t.shadow_lg()])
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("fp-none")
                        .h(rem(ENTRY_HEIGHT))
                        .px(rem(6.))
                        .rounded(rem(8.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(t.bg_hover)))
                        .flex()
                        .items_center()
                        .text_sm()
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(rgba(t.text_muted))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.store
                                    .update_meeting_folder(meeting_id, current_space_id, None);
                                this.meetings = this.store.meetings();
                                this.folder_picker_open = false;
                                cx.notify();
                                cx.stop_propagation();
                            }),
                        )
                        .child("No folder (Space root)"),
                )
                .children(self.folders.iter().map(|f| {
                    let fid = f.id;
                    let sid = f.space_id;
                    let col = t_copy.tag_color(f.color).fg;
                    div()
                        .id(format!("fp-folder-{fid}"))
                        .h(rem(ENTRY_HEIGHT))
                        .px(rem(6.))
                        .rounded(rem(8.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(7.))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.store.update_meeting_folder(meeting_id, sid, Some(fid));
                                this.meetings = this.store.meetings();
                                this.folder_picker_open = false;
                                cx.notify();
                                cx.stop_propagation();
                            }),
                        )
                        .child(
                            svg()
                                .data(icon_by_name(&f.icon))
                                .w(rem(13.))
                                .h(rem(13.))
                                .text_color(rgba(col)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(WEIGHT_MEDIUM)
                                .text_color(rgba(t_copy.text_primary))
                                .child(f.name.clone()),
                        )
                })),
        )
        .with_priority(950)
        .into_any_element()
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_blink_loop(cx);
        let t = *theme::active(cx);
        let root = cx.entity().downgrade();
        let active_target = self.current_target();

        // Smooth fade + slide transition for the bottom-middle recording pill
        let show_sticky_rec = self
            .recording_meeting_id
            .filter(|&rec_id| active_target != Some(TabTarget::Meeting(rec_id)));
        if let Some(rec_id) = show_sticky_rec {
            self.sticky_pill_meeting_id = Some(rec_id);
        }
        let sticky_target = if show_sticky_rec.is_some() { 1.0 } else { 0.0 };
        let cur_sticky_target = self
            .fade_targets
            .get("sticky-rec-visible")
            .copied()
            .unwrap_or_else(|| self.fade("sticky-rec-visible"));
        if (cur_sticky_target - sticky_target).abs() > 0.001 {
            self.animate_fade("sticky-rec-visible", sticky_target, cx);
        }
        let sticky_vis = self.fade("sticky-rec-visible");
        if sticky_target == 0.0 && sticky_vis <= 0.005 {
            self.sticky_pill_meeting_id = None;
        }

        // Smooth fade-in / fade-out for the Space/Folder floating icon picker popover
        let icon_picker_target = if self.icon_picker_open { 1.0 } else { 0.0 };
        let cur_icon_picker_target = self
            .fade_targets
            .get("col-icon-picker")
            .copied()
            .unwrap_or_else(|| self.fade("col-icon-picker"));
        if (cur_icon_picker_target - icon_picker_target).abs() > 0.001 {
            self.animate_fade("col-icon-picker", icon_picker_target, cx);
        }
        let icon_picker_progress = self.fade("col-icon-picker");

        let main_content: AnyElement = match active_target {
            Some(TabTarget::Home) | None => render_collection_page(
                &t,
                root.clone(),
                CollectionKind::Home,
                &self.meetings,
                0.0,
                &self.fades,
            ),
            Some(TabTarget::Models) => render_models_page(
                &t,
                root.clone(),
                &self.selected_asr,
                &self.selected_llm,
                self.model_download_snapshot.as_ref(),
                &self.fades,
            ),
            Some(TabTarget::Space(sid)) => {
                if let Some(sp) = self.spaces.iter().find(|s| s.id == sid) {
                    let folder_count = self.folders.iter().filter(|f| f.space_id == sid).count();
                    let items: Vec<MeetingRecord> = self
                        .meetings
                        .iter()
                        .filter(|m| m.space_id == sid)
                        .cloned()
                        .collect();
                    render_collection_page(
                        &t,
                        root.clone(),
                        CollectionKind::Space(sp, folder_count),
                        &items,
                        icon_picker_progress,
                        &self.fades,
                    )
                } else {
                    render_collection_page(
                        &t,
                        root.clone(),
                        CollectionKind::Home,
                        &self.meetings,
                        0.0,
                        &self.fades,
                    )
                }
            }
            Some(TabTarget::Folder(fid)) => {
                if let Some(fl) = self.folders.iter().find(|f| f.id == fid) {
                    let space_name = self
                        .spaces
                        .iter()
                        .find(|s| s.id == fl.space_id)
                        .map(|s| s.name.as_str())
                        .unwrap_or("Space");
                    let items: Vec<MeetingRecord> = self
                        .meetings
                        .iter()
                        .filter(|m| m.folder_id == Some(fid))
                        .cloned()
                        .collect();
                    render_collection_page(
                        &t,
                        root.clone(),
                        CollectionKind::Folder(fl, space_name),
                        &items,
                        icon_picker_progress,
                        &self.fades,
                    )
                } else {
                    render_collection_page(
                        &t,
                        root.clone(),
                        CollectionKind::Home,
                        &self.meetings,
                        0.0,
                        &self.fades,
                    )
                }
            }
            Some(TabTarget::Meeting(mid)) => {
                if let Some(m) = self.meetings.iter().find(|m| m.id == mid).cloned() {
                    self.render_meeting_view(&t, &m, window, cx)
                } else {
                    render_collection_page(
                        &t,
                        root.clone(),
                        CollectionKind::Home,
                        &self.meetings,
                        0.0,
                        &self.fades,
                    )
                }
            }
        };

        // Tab right-click context menu (Peeklet's `context_menu.rs`)
        let tab_ctx_overlay = self.tab_context_menu.map(|(tab_id, x, y)| {
            let is_pinned = self
                .tabs
                .iter()
                .find(|tab| tab.meeting_id == tab_id)
                .map(|tab| tab.pinned)
                .unwrap_or(false);
            let other_closable = self
                .tabs
                .iter()
                .any(|tab| tab.meeting_id != tab_id && !tab.pinned);

            let r_pin = root.clone();
            let r_close = root.clone();
            let r_others = root.clone();
            let r_new = root.clone();
            let r_dismiss = root.clone();

            let entries = vec![
                ContextMenuEntry::Item(ContextMenuItem {
                    id: "tab-pin-toggle",
                    label: if is_pinned { "Unpin Tab" } else { "Pin Tab" },
                    disabled: false,
                    hover_fade: self.fade("ctx-item-tab-pin-toggle"),
                    on_click: Box::new(move |_, cx| {
                        let _ = r_pin.update(cx, |root, cx| {
                            root.close_tab_context_menu(cx);
                            root.toggle_pin_tab(tab_id, cx);
                        });
                    }),
                }),
                ContextMenuEntry::Item(ContextMenuItem {
                    id: "tab-new-meeting",
                    label: "New Meeting Tab",
                    disabled: false,
                    hover_fade: self.fade("ctx-item-tab-new-meeting"),
                    on_click: Box::new(move |_, cx| {
                        let _ = r_new.update(cx, |root, cx| {
                            root.close_tab_context_menu(cx);
                            root.create_and_open_meeting(cx);
                        });
                    }),
                }),
                ContextMenuEntry::Separator,
                ContextMenuEntry::Item(ContextMenuItem {
                    id: "tab-close",
                    label: "Close Tab",
                    disabled: false,
                    hover_fade: self.fade("ctx-item-tab-close"),
                    on_click: Box::new(move |_, cx| {
                        let _ = r_close.update(cx, |root, cx| {
                            root.close_tab_context_menu(cx);
                            root.close_tab_by_id(tab_id, cx);
                        });
                    }),
                }),
                ContextMenuEntry::Item(ContextMenuItem {
                    id: "tab-close-others",
                    label: "Close Other Tabs",
                    disabled: !other_closable,
                    hover_fade: self.fade("ctx-item-tab-close-others"),
                    on_click: Box::new(move |_, cx| {
                        let _ = r_others.update(cx, |root, cx| {
                            root.close_tab_context_menu(cx);
                            root.close_other_tabs(tab_id, cx);
                        });
                    }),
                }),
            ];

            deferred(render_context_menu(
                root.clone(),
                x,
                y,
                176.0,
                self.tab_context_menu_progress,
                entries,
                move |_, cx| {
                    let _ = r_dismiss.update(cx, |root, cx| root.close_tab_context_menu(cx));
                },
                window,
                &t,
            ))
            .with_priority(1050)
        });

        let active_tab_opt = if self.active_page.is_none() && !self.tabs.is_empty() {
            Some(self.active_tab)
        } else {
            None
        };

        let scale = window.rem_size().as_f32() / 16.0;
        let animated_sidebar_w = SIDEBAR_WIDTH * self.sidebar_progress;

        div()
            .id("blurb-root")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                if this.transcript_resize_drag.is_some() {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.update_transcript_resize_drag(ev.position.x.as_f32(), window, cx);
                    } else {
                        this.transcript_resize_drag = None;
                        cx.notify();
                    }
                }
                if this.transcript_scrollbar_drag.is_some() {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.update_transcript_scrollbar_drag(ev.position.y.as_f32(), cx);
                    } else {
                        this.transcript_scrollbar_drag = None;
                        cx.notify();
                    }
                }
                if this.tab_reorder.is_some() {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.update_tab_reorder(ev.position.x.as_f32(), cx);
                    } else {
                        this.end_tab_reorder(cx);
                    }
                }
                if this.note_selecting {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.drag_extend_note_from_point(ev.position, window, cx);
                    } else {
                        this.note_selecting = false;
                    }
                }
                if this.enhanced_selecting {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.drag_extend_enhanced_from_point(ev.position, window, cx);
                    } else {
                        this.enhanced_selecting = false;
                    }
                }
                if this.title_selecting {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        if let Some(mid) = this.active_meeting_id {
                            if let Some(title) = this
                                .meetings
                                .iter()
                                .find(|m| m.id == mid)
                                .map(|m| m.title.clone())
                            {
                                let col = this.title_col_for_x(
                                    &title,
                                    ev.position.x.as_f32(),
                                    window,
                                );
                                if this.title_anchor.is_none() {
                                    this.title_anchor = Some(this.title_cursor);
                                }
                                if this.title_cursor != col {
                                    this.title_cursor = col;
                                    cx.notify();
                                }
                            }
                        }
                    } else {
                        this.title_selecting = false;
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.note_selecting = false;
                    this.enhanced_selecting = false;
                    this.title_selecting = false;
                    if this.transcript_resize_drag.take().is_some() {
                        cx.notify();
                    }
                    if this.transcript_scrollbar_drag.take().is_some() {
                        cx.notify();
                    }
                    this.end_tab_reorder(cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.menu_open
                        || this.folder_picker_open
                        || this.enhanced_menu_open
                        || this.icon_picker_open
                        || this.audio_settings_open
                        || this.model_picker_open
                        || this.slash_menu.is_some()
                    {
                        this.close_menu(cx);
                        this.folder_picker_open = false;
                        this.enhanced_menu_open = false;
                        this.icon_picker_open = false;
                        this.audio_settings_open = false;
                        this.model_picker_open = false;
                        this.slash_menu = None;
                        cx.notify();
                    }
                }),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(rgba(t.bg_canvas))
            .text_color(rgba(t.text_primary))
            .font_family(FONT_UI)
            // Peeklet-identical TopBar + draggable note TabBar (smoothly synced with sidebar slide)
            .child(TopBar {
                root: root.clone(),
                menu_open: self.menu_open,
                icon_animation: self.menu_animation,
                tabs: self.tabs.clone(),
                active: active_tab_opt,
                hovered: self.hovered_tab,
                recording_id: self.recording_meeting_id,
                sidebar_progress: self.sidebar_progress,
                sidebar_width: animated_sidebar_w * scale,
            })
            // Body: smoothly sliding left sidebar + main page/meeting canvas
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .flex()
                    .flex_row()
                    .when(self.sidebar_progress > 0.001, |el| {
                        let slide_x = -SIDEBAR_WIDTH * (1.0 - self.sidebar_progress);
                        el.child(
                            div()
                                .relative()
                                .w(rem(animated_sidebar_w))
                                .h_full()
                                .flex_shrink_0()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .bottom_0()
                                        .left(rem(slide_x))
                                        .w(rem(SIDEBAR_WIDTH))
                                        .child(render_sidebar(
                                            &t,
                                            root.clone(),
                                            active_target,
                                            self.sidebar_item_menu.map(|m| m.target),
                                            &self.spaces,
                                            &self.folders,
                                            &self.fades,
                                            self.toolbar_tooltip_display.as_deref(),
                                            self.toolbar_tooltip_progress,
                                        )),
                                ),
                        )
                    })
                    .child(main_content),
            )
            // Peeklet's `dropdown.rs` AppMenu overlay
            .when(self.menu_open, |el| {
                el.child(
                    deferred(AppMenu {
                        root: root.clone(),
                        active: self.active_menu,
                        animation: self.menu_animation,
                    })
                    .with_priority(1000),
                )
            })
            // Peeklet's `context_menu.rs` tab right-click menu
            .children(tab_ctx_overlay)
            // Sidebar Space / Folder `...` & right-click dropdown menu
            .when_some(self.sidebar_item_menu, |el, menu| {
                el.child(render_sidebar_item_menu(
                    &t,
                    root.clone(),
                    menu,
                    self.sidebar_item_menu_progress,
                    &self.fades,
                    window,
                ))
            })
            // Centered fade-in Create / Rename Space & Folder modal
            .when_some(self.create_modal.as_ref(), |el, modal| {
                el.child(render_create_modal(
                    &t,
                    root.clone(),
                    modal,
                    &self.spaces,
                    self.caret_visible(),
                    &self.fades,
                ))
            })
            // Sticky bottom-middle recording pill with smooth fade + slide-up/down transition
            .when_some(
                self.sticky_pill_meeting_id.filter(|_| sticky_vis > 0.005),
                |el, rec_id| {
                    let eased = sticky_vis * sticky_vis * (3.0 - 2.0 * sticky_vis);
                    let rec_title = self
                        .meetings
                        .iter()
                        .find(|m| m.id == rec_id)
                        .map(|m| {
                            if m.title.trim().is_empty() {
                                "Untitled meeting".to_string()
                            } else {
                                m.title.clone()
                            }
                        })
                        .unwrap_or_else(|| "Recording".to_string());
                    let pill_fade = self.fade("sticky-rec-pill");
                    let pill_bg = crate::theme::lerp_rgb(t.bg_elevated, t.bg_hover, pill_fade);
                    let pill_border =
                        crate::theme::lerp_rgb(t.border_color, t.border_strong, pill_fade);
                    let stop_fade = self.fade("sticky-rec-stop");
                    let stop_bg = crate::theme::lerp_rgb(pill_bg, t.bg_active, stop_fade);
                    let show_stop_tt = self.toolbar_tooltip_display.as_deref()
                        == Some("sticky-rec-stop")
                        && self.toolbar_tooltip_progress > 0.005;
                    let anim_secs = self.recording_anim_epoch.elapsed().as_secs_f32();

                    const STICKY_CLOSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="m18 6l-6 6m0 0l-6 6m6-6l6 6m-6-6L6 6" />
</svg>"#;

                    el.child(
                        deferred(
                            div()
                                .absolute()
                                .bottom(rem(8.0 + 10.0 * eased))
                                .left_0()
                                .right_0()
                                .opacity(eased)
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .id("sticky-recording-pill")
                                        .occlude()
                                        .h(rem(34.))
                                        .pl(rem(10.))
                                        .pr(rem(6.))
                                        .rounded(rem(11.))
                                        .bg(rgba(pill_bg))
                                        .border_1()
                                        .border_color(rgba(pill_border))
                                        .shadow(vec![t.shadow_md()])
                                        .cursor_pointer()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(rem(8.))
                                        .on_hover(cx.listener(
                                            |this, hovered: &bool, _, cx| {
                                                this.animate_fade(
                                                    "sticky-rec-pill",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                            },
                                        ))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.open_or_focus(TabTarget::Meeting(rec_id), cx);
                                                cx.stop_propagation();
                                            }),
                                        )
                                        .child(render_live_waveform(
                                            self.audio_level,
                                            t.success,
                                            t.error,
                                            anim_secs,
                                        ))
                                        .child(
                                            div()
                                                .max_w(rem(180.))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .font_family(FONT_UI)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(rem(12.5))
                                                .text_color(rgba(t.text_primary))
                                                .child(rec_title),
                                        )
                                        .child(
                                            div()
                                                .id("sticky-recording-stop-btn")
                                                .relative()
                                                .w(rem(22.))
                                                .h(rem(22.))
                                                .rounded(rem(6.))
                                                .bg(rgba(stop_bg))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .on_hover(cx.listener(
                                                    |this, hovered: &bool, _, cx| {
                                                        this.animate_fade(
                                                            "sticky-rec-stop",
                                                            if *hovered { 1.0 } else { 0.0 },
                                                            cx,
                                                        );
                                                        if *hovered {
                                                            this.set_toolbar_tooltip_hover(
                                                                Some("sticky-rec-stop"),
                                                                cx,
                                                            );
                                                        } else {
                                                            this.clear_toolbar_tooltip_hover(
                                                                "sticky-rec-stop",
                                                                cx,
                                                            );
                                                        }
                                                    },
                                                ))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.dismiss_toolbar_tooltip(
                                                            "sticky-rec-stop",
                                                            cx,
                                                        );
                                                        this.stop_active_recording(cx);
                                                        cx.stop_propagation();
                                                    }),
                                                )
                                                .child(
                                                    svg()
                                                        .data(STICKY_CLOSE_SVG)
                                                        .w(rem(12.))
                                                        .h(rem(12.))
                                                        .text_color(rgba(crate::theme::lerp_rgb(
                                                            t.text_muted,
                                                            t.text_primary,
                                                            stop_fade,
                                                        ))),
                                                )
                                                .when(show_stop_tt, |tt| {
                                                    tt.child(render_anchored_tooltip(
                                                        "Stop Transcription",
                                                        None,
                                                        self.toolbar_tooltip_progress,
                                                        &t,
                                                    ))
                                                }),
                                        ),
                                ),
                        )
                        .with_priority(980),
                    )
                },
            )
    }
}
