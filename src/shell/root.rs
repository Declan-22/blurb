//! RootView: coordinates Peeklet-identical TopBar + draggable/pinnable note TabBar,
//! Peeklet `dropdown.rs` AppMenu & `context_menu.rs` tab right-click menu,
//! collapsible sidebar (Home, Models, Spaces -> Folders), meeting view with live block editor,
//! and floating collapsible transcript card.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use chrono::{Local, TimeZone};
use gpui::{
    AnyElement, Context, FocusHandle, FontWeight, KeyDownEvent, MouseButton, MouseMoveEvent,
    Point, Render, Window, deferred, div, prelude::*, px, rgba, svg,
};

use super::chrome::{TOP_BAR_CONTROL_CLUSTER_WIDTH, TopBar};
use super::context_menu::{ContextMenuEntry, ContextMenuItem, render_context_menu};
use super::dropdown::{AppMenu, ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::note_editor::{NoteDoc, render_block_editor, render_enhanced_view};
use super::pages::{CollectionKind, render_collection_page, render_models_page};
use super::sidebar::{SIDEBAR_WIDTH, render_sidebar};
use super::transcript_card::render_transcript_overlay;
use crate::icons::{ICON_CALENDAR, ICON_FOLDER, ICON_LINES, ICON_SPARK, ICON_USERS, icon_by_name};
use crate::persist::{
    FolderRecord, MeetingRecord, SpaceRecord, Store, TabRecord, TabTarget, TranscriptSegment,
};
use crate::theme::{self, FONT_SERIF, FONT_UI, Theme, ThemeMode, WEIGHT_MEDIUM, rem, with_alpha};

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
    pub hovered_close_tab: Option<i64>,
    pub tab_scroll_offset: f32,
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
    folder_picker_open: bool,
    icon_picker_open: bool,

    // Peeklet-identical delayed + fade-in tooltip state
    toolbar_tooltip_hover: Option<&'static str>,
    toolbar_tooltip_display: Option<&'static str>,
    toolbar_tooltip_visible: Option<&'static str>,
    toolbar_tooltip_suppressed: Option<&'static str>,
    toolbar_tooltip_warm: bool,
    toolbar_tooltip_gen: u64,
    toolbar_tooltip_cool_gen: u64,
    toolbar_tooltip_progress: f32,
    toolbar_tooltip_animating: bool,

    // Active meeting state
    active_meeting_id: Option<i64>,
    note_doc: NoteDoc,
    undo_stack: Vec<String>,
    redo_stack: Vec<String>,
    view_mode: NoteViewMode,
    focus_target: FocusTarget,
    segments: Vec<TranscriptSegment>,
    transcript_expanded: bool,
    transcript_progress: f32,
    transcript_target: f32,
    transcript_animating: bool,
    recording_meeting_id: Option<i64>,
    transcript_search_open: bool,
    transcript_search_query: String,

    // Persisted model selections
    selected_asr: String,
    selected_llm: String,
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
            .unwrap_or_else(|| "moonshine-base".to_string());
        let selected_llm = store
            .get("model.llm")
            .unwrap_or_else(|| "qwen3-0.6b-q4".to_string());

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
            hovered_close_tab: None,
            tab_scroll_offset: 0.0,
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
            folder_picker_open: false,
            icon_picker_open: false,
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
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            view_mode: NoteViewMode::MyNotes,
            focus_target: FocusTarget::Notes,
            segments: Vec::new(),
            transcript_expanded: true,
            transcript_progress: 1.0,
            transcript_target: 1.0,
            transcript_animating: false,
            recording_meeting_id: None,
            transcript_search_open: false,
            transcript_search_query: String::new(),
            selected_asr,
            selected_llm,
        };
        view.sync_active_meeting();
        view
    }

    fn current_target(&self) -> Option<TabTarget> {
        self.active_page
            .or_else(|| self.tabs.get(self.active_tab).map(|t| TabTarget::Meeting(t.meeting_id)))
    }

    fn sync_active_meeting(&mut self) {
        let target = self.current_target();
        if let Some(TabTarget::Meeting(mid)) = target {
            if self.active_meeting_id != Some(mid) {
                self.active_meeting_id = Some(mid);
                if let Some(m) = self.meetings.iter().find(|m| m.id == mid) {
                    self.note_doc = NoteDoc::from_markdown(&m.raw_notes);
                } else {
                    self.note_doc = NoteDoc::from_markdown("");
                }
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.clear_fades_with_prefix("chk-");
                self.segments = self.store.segments_for_meeting(mid);
                self.view_mode = NoteViewMode::MyNotes;
                self.focus_target = FocusTarget::Notes;
                self.transcript_search_open = false;
                self.transcript_search_query.clear();
                self.folder_picker_open = false;
            }
        } else {
            self.active_meeting_id = None;
            self.folder_picker_open = false;
        }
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
                            if diff.abs() < 0.015 {
                                if target == 0.0 {
                                    root.fades.remove(&k);
                                    root.fade_targets.remove(&k);
                                } else {
                                    root.fades.insert(k.clone(), target);
                                    root.fade_targets.remove(&k);
                                }
                            } else {
                                root.fades.insert(k.clone(), cur + diff * 0.32);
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
        let max = self.max_tab_scroll(viewport_w);
        let next = (self.tab_scroll_offset + delta).clamp(0.0, max);
        if (next - self.tab_scroll_offset).abs() > 0.01 {
            self.tab_scroll_offset = next;
            cx.notify();
        }
    }

    pub fn begin_tab_scroll(&mut self, x: f32) {
        self.tab_scroll_drag = Some((x, self.tab_scroll_offset));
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
        id: Option<&'static str>,
        cx: &mut Context<Self>,
    ) {
        if let Some(target_id) = id {
            if self.toolbar_tooltip_suppressed == Some(target_id)
                || self.toolbar_tooltip_hover == Some(target_id)
            {
                return;
            }
            self.toolbar_tooltip_suppressed = None;
            self.toolbar_tooltip_hover = Some(target_id);
            self.toolbar_tooltip_gen = self.toolbar_tooltip_gen.wrapping_add(1);
            self.toolbar_tooltip_cool_gen = self.toolbar_tooltip_cool_gen.wrapping_add(1);
            let epoch = self.toolbar_tooltip_gen;

            if self.toolbar_tooltip_warm {
                self.toolbar_tooltip_display = Some(target_id);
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
                    .timer(Duration::from_millis(750))
                    .await;
                let _ = this.update(cx, |root, cx| {
                    if root.toolbar_tooltip_gen == epoch
                        && root.toolbar_tooltip_hover == Some(target_id)
                        && root.toolbar_tooltip_suppressed != Some(target_id)
                    {
                        root.toolbar_tooltip_warm = true;
                        if root.toolbar_tooltip_display != Some(target_id) {
                            root.toolbar_tooltip_display = Some(target_id);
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

    pub fn clear_toolbar_tooltip_hover(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if self.toolbar_tooltip_suppressed == Some(id) {
            self.toolbar_tooltip_suppressed = None;
        }
        if self.toolbar_tooltip_hover == Some(id) {
            self.set_toolbar_tooltip_hover(None, cx);
        }
    }

    pub fn dismiss_toolbar_tooltip(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.toolbar_tooltip_hover = None;
        self.toolbar_tooltip_suppressed = Some(id);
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
            }
            page => {
                self.active_page = Some(page);
            }
        }
        self.sync_active_meeting();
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
        let mid = self.store.create_meeting(
            default_space.0,
            default_space.1,
            "Untitled meeting",
            now,
            "Me",
            1,
            "",
            "",
        );
        self.meetings = self.store.meetings();
        self.open_or_focus(TabTarget::Meeting(mid), cx);
        self.focus_target = FocusTarget::Title;
        cx.notify();
    }

    pub fn create_space_quick(&mut self, cx: &mut Context<Self>) {
        let n = self.spaces.len() + 1;
        let sid = self.store.create_space(
            &format!("Space {n}"),
            "spark",
            0x5377a6ff,
            "Custom local space.",
        );
        self.spaces = self.store.spaces();
        self.open_or_focus(TabTarget::Space(sid), cx);
    }

    pub fn create_folder_quick(&mut self, space_id: i64, cx: &mut Context<Self>) {
        let count = self
            .folders
            .iter()
            .filter(|f| f.space_id == space_id)
            .count()
            + 1;
        let fid = self
            .store
            .create_folder(space_id, &format!("Folder {count}"), "folder", 0x5d8758ff);
        self.folders = self.store.folders();
        self.open_or_focus(TabTarget::Folder(fid), cx);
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

    pub fn focus_note_block(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.focus_target = FocusTarget::Notes;
        self.folder_picker_open = false;
        self.close_menu(cx);
        self.note_doc.focus_block_end(idx);
        cx.notify();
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

    pub fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        if let Some(mid) = self.active_meeting_id {
            if self.recording_meeting_id == Some(mid) {
                self.recording_meeting_id = None;
            } else {
                self.recording_meeting_id = Some(mid);
            }
            cx.notify();
        }
    }

    pub fn toggle_transcript_search(&mut self, cx: &mut Context<Self>) {
        self.transcript_search_open = !self.transcript_search_open;
        if self.transcript_search_open {
            self.focus_target = FocusTarget::TranscriptSearch;
        } else {
            self.transcript_search_query.clear();
            self.focus_target = FocusTarget::Notes;
        }
        cx.notify();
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

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.active_meeting_id.is_none() {
            return;
        }
        let mods = ev.keystroke.modifiers;
        if mods.control || mods.alt || mods.platform {
            return;
        }

        let key = ev.keystroke.key.as_str();
        let key_char = ev.keystroke.key_char.as_deref();

        match self.focus_target {
            FocusTarget::Title => {
                let Some(mid) = self.active_meeting_id else {
                    return;
                };
                let mut updated_title = None;
                if let Some(m) = self.meetings.iter_mut().find(|m| m.id == mid) {
                    match key {
                        "backspace" => {
                            m.title.pop();
                            updated_title = Some(m.title.clone());
                        }
                        "enter" | "down" => {
                            self.focus_target = FocusTarget::Notes;
                            cx.notify();
                            return;
                        }
                        "space" => {
                            m.title.push(' ');
                            updated_title = Some(m.title.clone());
                        }
                        _ => {
                            if let Some(ch) =
                                key_char.filter(|s| !s.chars().any(|c| c.is_control()))
                            {
                                m.title.push_str(ch);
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
                let prev = self.note_doc.to_markdown();
                let changed = match key {
                    "enter" => self.note_doc.enter(),
                    "backspace" => self.note_doc.backspace(),
                    "left" => {
                        self.note_doc.move_left();
                        false
                    }
                    "right" => {
                        self.note_doc.move_right();
                        false
                    }
                    "up" => {
                        self.note_doc.move_up();
                        false
                    }
                    "down" => {
                        self.note_doc.move_down();
                        false
                    }
                    "home" => {
                        self.note_doc.move_home();
                        false
                    }
                    "end" => {
                        self.note_doc.move_end();
                        false
                    }
                    "space" => self.note_doc.insert_str(" "),
                    _ => {
                        if let Some(ch) = key_char.filter(|s| !s.chars().any(|c| c.is_control())) {
                            self.note_doc.insert_str(ch)
                        } else {
                            false
                        }
                    }
                };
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
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let root = cx.entity().downgrade();
        let dt = Local
            .timestamp_opt(meeting.created_at, 0)
            .single()
            .unwrap_or_else(Local::now);
        let date_label = if dt.date_naive() == Local::now().date_naive() {
            "Today".to_string()
        } else {
            dt.format("%b %-d").to_string()
        };
        let folder_label = meeting
            .folder_id
            .and_then(|fid| self.folders.iter().find(|f| f.id == fid))
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "Add to folder".into());

        let is_recording = self.recording_meeting_id == Some(meeting.id);
        let t_copy = *t;
        let mid = meeting.id;

        div()
            .id("meeting-canvas-shell")
            .relative()
            .flex_1()
            .h_full()
            .bg(rgba(t.bg_canvas))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("meeting-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .px(rem(40.))
                    .pt(rem(36.))
                    .pb(if self.transcript_expanded {
                        rem(430.)
                    } else {
                        rem(110.)
                    })
                    .child(
                        div()
                            .w_full()
                            .max_w(rem(660.))
                            .flex()
                            .flex_col()
                            // Editable Libre Baskerville Serif Title
                            .child(
                                div()
                                    .id("meeting-title")
                                    .cursor_text()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .font_family(FONT_SERIF)
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(rem(30.))
                                    .line_height(rem(38.))
                                    .text_color(rgba(if meeting.title.is_empty() {
                                        t.text_faint
                                    } else {
                                        t.text_primary
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.focus_target = FocusTarget::Title;
                                            this.folder_picker_open = false;
                                            this.close_menu(cx);
                                            cx.notify();
                                            cx.stop_propagation();
                                        }),
                                    )
                                    .child(if meeting.title.is_empty() {
                                        "Untitled meeting".to_string()
                                    } else {
                                        meeting.title.clone()
                                    })
                                    .when(self.focus_target == FocusTarget::Title, |el| {
                                        el.child(
                                            div()
                                                .ml(px(2.))
                                                .w(px(2.))
                                                .h(rem(28.))
                                                .bg(rgba(t.text_primary)),
                                        )
                                    }),
                            )
                            // Pill row: [My notes | ✨] [📅 Today 👥 2] [📁 Add to folder]
                            .child(
                                div()
                                    .mt(rem(14.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .flex_wrap()
                                    .gap(rem(8.))
                                    .child(
                                        div()
                                            .p(rem(3.))
                                            .rounded(rem(14.))
                                            .bg(rgba(t.bg_sunken))
                                            .border_1()
                                            .border_color(rgba(t.border_color))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .child(
                                                div()
                                                    .id("pill-my-notes")
                                                    .px(rem(10.))
                                                    .py(rem(4.))
                                                    .rounded(rem(11.))
                                                    .cursor_pointer()
                                                    .bg(rgba(
                                                        if self.view_mode == NoteViewMode::MyNotes {
                                                            t.bg_elevated
                                                        } else {
                                                            0x00000000
                                                        },
                                                    ))
                                                    .when(
                                                        self.view_mode == NoteViewMode::MyNotes,
                                                        |el| el.shadow(vec![t.shadow_sm()]),
                                                    )
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(6.))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.view_mode = NoteViewMode::MyNotes;
                                                            this.focus_target = FocusTarget::Notes;
                                                            cx.notify();
                                                            cx.stop_propagation();
                                                        }),
                                                    )
                                                    .child(
                                                        svg()
                                                            .data(ICON_LINES)
                                                            .w(rem(13.))
                                                            .h(rem(13.))
                                                            .text_color(rgba(t.text_secondary)),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_UI)
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_size(rem(12.5))
                                                            .text_color(rgba(t.text_primary))
                                                            .child("My notes"),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id("pill-enhanced")
                                                    .px(rem(10.))
                                                    .py(rem(4.))
                                                    .rounded(rem(11.))
                                                    .cursor_pointer()
                                                    .bg(rgba(
                                                        if self.view_mode == NoteViewMode::Enhanced {
                                                            t.bg_elevated
                                                        } else {
                                                            0x00000000
                                                        },
                                                    ))
                                                    .when(
                                                        self.view_mode == NoteViewMode::Enhanced,
                                                        |el| el.shadow(vec![t.shadow_sm()]),
                                                    )
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(5.))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.view_mode = NoteViewMode::Enhanced;
                                                            cx.notify();
                                                            cx.stop_propagation();
                                                        }),
                                                    )
                                                    .child(
                                                        svg()
                                                            .data(ICON_SPARK)
                                                            .w(rem(13.))
                                                            .h(rem(13.))
                                                            .text_color(rgba(
                                                                if self.view_mode
                                                                    == NoteViewMode::Enhanced
                                                                {
                                                                    t.accent
                                                                } else {
                                                                    t.text_secondary
                                                                },
                                                            )),
                                                    )
                                                    .when(
                                                        self.view_mode == NoteViewMode::Enhanced,
                                                        |el| {
                                                            el.child(
                                                                div()
                                                                    .font_family(FONT_UI)
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_size(rem(12.5))
                                                                    .text_color(rgba(t.text_primary))
                                                                    .child("Enhanced"),
                                                            )
                                                        },
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px(rem(10.))
                                            .py(rem(5.))
                                            .rounded(rem(14.))
                                            .bg(rgba(t.bg_sunken))
                                            .border_1()
                                            .border_color(rgba(t.border_color))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rem(8.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(5.))
                                                    .child(
                                                        svg()
                                                            .data(ICON_CALENDAR)
                                                            .w(rem(13.))
                                                            .h(rem(13.))
                                                            .text_color(rgba(t.text_muted)),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(12.5))
                                                            .text_color(rgba(t.text_secondary))
                                                            .child(date_label),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(4.))
                                                    .child(
                                                        svg()
                                                            .data(ICON_USERS)
                                                            .w(rem(13.))
                                                            .h(rem(13.))
                                                            .text_color(rgba(t.text_muted)),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(12.5))
                                                            .text_color(rgba(t.text_secondary))
                                                            .child(format!(
                                                                "{}",
                                                                meeting.participant_count
                                                            )),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .child(
                                                div()
                                                    .id("pill-add-folder")
                                                    .px(rem(10.))
                                                    .py(rem(5.))
                                                    .rounded(rem(14.))
                                                    .bg(rgba(t.bg_sunken))
                                                    .border_1()
                                                    .border_color(rgba(t.border_color))
                                                    .hover(|s| s.bg(rgba(t.bg_hover)))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rem(6.))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.folder_picker_open =
                                                                !this.folder_picker_open;
                                                            cx.notify();
                                                            cx.stop_propagation();
                                                        }),
                                                    )
                                                    .child(
                                                        svg()
                                                            .data(ICON_FOLDER)
                                                            .w(rem(13.))
                                                            .h(rem(13.))
                                                            .text_color(rgba(t.text_muted)),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_UI)
                                                            .text_size(rem(12.5))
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
                            // Note body
                            .child(div().mt(rem(24.)).w_full().child(match self.view_mode {
                                NoteViewMode::MyNotes => render_block_editor(
                                    t,
                                    root.clone(),
                                    &self.note_doc,
                                    self.focus_target == FocusTarget::Notes,
                                    &self.fades,
                                ),
                                NoteViewMode::Enhanced => {
                                    render_enhanced_view(t, &meeting.enhanced_notes)
                                }
                            })),
                    ),
            )
            // Floating bottom transcript card / minimized waveform pill (smooth morph)
            .child(render_transcript_overlay(
                t,
                root,
                &self.segments,
                self.transcript_progress,
                is_recording,
                self.toolbar_tooltip_display,
                self.toolbar_tooltip_progress,
                &self.transcript_search_query,
                self.transcript_search_open,
            ))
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
                    let col = if f.color == 0 {
                        t_copy.text_secondary
                    } else {
                        f.color
                    };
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
        let t = *theme::active(cx);
        let root = cx.entity().downgrade();
        let active_target = self.current_target();

        let main_content: AnyElement = match active_target {
            Some(TabTarget::Home) | None => render_collection_page(
                &t,
                root.clone(),
                CollectionKind::Home,
                &self.meetings,
                false,
            ),
            Some(TabTarget::Models) => {
                render_models_page(&t, root.clone(), &self.selected_asr, &self.selected_llm)
            }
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
                        self.icon_picker_open,
                    )
                } else {
                    render_collection_page(
                        &t,
                        root.clone(),
                        CollectionKind::Home,
                        &self.meetings,
                        false,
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
                        self.icon_picker_open,
                    )
                } else {
                    render_collection_page(
                        &t,
                        root.clone(),
                        CollectionKind::Home,
                        &self.meetings,
                        false,
                    )
                }
            }
            Some(TabTarget::Meeting(mid)) => {
                if let Some(m) = self.meetings.iter().find(|m| m.id == mid).cloned() {
                    self.render_meeting_view(&t, &m, cx)
                } else {
                    render_collection_page(
                        &t,
                        root.clone(),
                        CollectionKind::Home,
                        &self.meetings,
                        false,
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
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.tab_reorder.is_some() {
                    this.update_tab_reorder(ev.position.x.as_f32(), cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.end_tab_reorder(cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.menu_open || this.folder_picker_open || this.icon_picker_open {
                        this.close_menu(cx);
                        this.folder_picker_open = false;
                        this.icon_picker_open = false;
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
                                            &self.spaces,
                                            &self.folders,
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
            // Subtle recording bar under top bar
            .when(self.recording_meeting_id.is_some(), |el| {
                el.child(
                    div()
                        .absolute()
                        .top(rem(35.))
                        .left_0()
                        .right_0()
                        .h(px(2.))
                        .bg(rgba(with_alpha(t.accent, 0.75))),
                )
            })
    }
}
