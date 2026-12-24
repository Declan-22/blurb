//! Home, Space, Folder, and Models pages.
//! - Home: clean, header-less compact list of notes grouped by Today / Yesterday / Weekly ranges.
//! - Folder: Granola-style left-aligned icon + serif title, description, [Notes] + [+ Add notes] bar, compact note list.
//! - Space: centered icon + serif title + subtitle, [Notes] + [+ Add notes] bar, compact note list.

use std::cell::Cell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone};
use gpui::{
    AnyElement, FontWeight, MouseButton, ScrollHandle, WeakEntity, canvas, deferred, div,
    prelude::*, px, rgba, svg,
};

use super::root::RootView;
use super::smooth_scroll::{SmoothScrollId, smooth_scroll_wrapper};
use super::tooltip::render_anchored_tooltip;
use crate::icons::{
    FILLED_ICONS, ICON_DOWNLOAD, ICON_LOGO_COHERE, ICON_LOGO_KOMMA, ICON_LOGO_MOONSHINE,
    ICON_LOGO_PARAKEET, ICON_LOGO_PYANNOTE, ICON_LOGO_WHISPER, ICON_MODEL_FOLDER, ICON_NOTE,
    ICON_PLUS, ICON_TRASH, ICON_UNINSTALL_MODEL, icon_by_name,
};
use crate::models::{
    COHERE_NANO_Q4_ID, COHERE_NANO_Q8_ID, DownloadProgress, KOMMA_BRIEF_1_7B_ID,
    KOMMA_JOT_0_6B_ID, PARAKEET_V3_ID, WESPEAKER_RESNET34_ID, files_for_model,
};
use crate::persist::{FolderRecord, MeetingRecord, SpaceRecord, TabTarget};
use crate::theme::{
    FONT_MONO, FONT_SERIF, FONT_UI, TAG_COLOR_COUNT, Theme, color_index_from_stored, lerp_rgb, rem,
    with_alpha,
};

const PICKER_CHECK_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="m5 13.26l2.586 2.697C8.252 16.652 8.586 17 9 17s.748-.348 1.414-1.043L19 7" />
</svg>"#;

const EDIT_BADGE_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 36 36">
	<path d="M0 0h36v36H0z" fill="none" />
	<path fill="currentColor" d="m4.22 23.2l-1.9 8.2a2.06 2.06 0 0 0 2 2.5a2 2 0 0 0 .43 0L13 32l15.84-15.78L20 7.4Z" />
	<path fill="currentColor" d="m33.82 8.32l-5.9-5.9a2.07 2.07 0 0 0-2.92 0L21.72 5.7l8.83 8.83l3.28-3.28a2.07 2.07 0 0 0-.01-2.93" />
</svg>"#;

fn date_bucket_label_for_today(timestamp_secs: i64, today: NaiveDate) -> String {
    let dt = Local
        .timestamp_opt(timestamp_secs, 0)
        .single()
        .unwrap_or_else(Local::now);
    let date = dt.date_naive();
    if date == today {
        return "Today".into();
    }
    if date == today - Duration::days(1) {
        return "Yesterday".into();
    }
    let days_from_mon = date.weekday().num_days_from_monday() as i64;
    let week_start = date - Duration::days(days_from_mon);
    let week_end = week_start + Duration::days(6);
    format!(
        "{} – {}",
        week_start.format("%b %-d"),
        week_end.format("%b %-d")
    )
}

fn format_meeting_time_for_today(timestamp_secs: i64, today: NaiveDate) -> String {
    let dt = Local
        .timestamp_opt(timestamp_secs, 0)
        .single()
        .unwrap_or_else(Local::now);
    if dt.date_naive() == today {
        dt.format("%-I:%M %p").to_string()
    } else {
        dt.format("%b %-d").to_string()
    }
}

fn strip_event_tokens(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find("@[") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 2..];
        if let Some(end) = after.find(']') {
            rest = &after[end + 1..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn extract_first_snippet(text: &str) -> Option<String> {
    for raw_line in text.lines() {
        let mut line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        // Strip common markdown/checklist/event prefixes
        loop {
            let before = line;
            if let Some(s) = line.strip_prefix("@event") {
                line = s.trim_start();
            } else if let Some(s) = line.strip_prefix("- [ ]") {
                line = s.trim_start();
            } else if let Some(s) = line.strip_prefix("- [x]").or_else(|| line.strip_prefix("- [X]")) {
                line = s.trim_start();
            } else if let Some(s) = line.strip_prefix("[ ]")
                .or_else(|| line.strip_prefix("[]"))
                .or_else(|| line.strip_prefix("[x]"))
                .or_else(|| line.strip_prefix("[X]"))
            {
                line = s.trim_start();
            } else if let Some(s) = line.strip_prefix("- ")
                .or_else(|| line.strip_prefix("* "))
                .or_else(|| line.strip_prefix("• "))
                .or_else(|| line.strip_prefix("> "))
            {
                line = s.trim_start();
            } else if line.starts_with('#') {
                line = line.trim_start_matches('#').trim_start();
            }
            if line == before {
                break;
            }
        }
        let cleaned = strip_event_tokens(line).replace("**", "");
        let collapsed: String = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        let trimmed = collapsed.trim();
        if trimmed.is_empty() || trimmed.chars().all(|c| c == '-' || c == '_' || c == '=') {
            continue;
        }
        return Some(trimmed.to_string());
    }
    None
}

fn truncate_snippet(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", prefix.trim_end())
    } else {
        prefix
    }
}

fn note_row_subtitle(m: &MeetingRecord) -> String {
    if !m.speaker_names.is_empty() {
        return m.speaker_names.join(", ");
    }
    if let Some(snippet) = extract_first_snippet(&m.raw_notes)
        .or_else(|| extract_first_snippet(&m.enhanced_notes))
        .or_else(|| extract_first_snippet(&m.first_transcript_text))
    {
        return truncate_snippet(&snippet, 30);
    }
    String::new()
}

pub enum CollectionKind<'a> {
    Home {
        header: Option<AnyElement>,
        spaces: &'a [SpaceRecord],
        folders: &'a [FolderRecord],
    },
    Space(&'a SpaceRecord, usize),
    Folder(&'a FolderRecord, &'a str),
}

pub(crate) fn build_home_badge_maps(
    t: &Theme,
    home_folders: &[FolderRecord],
    home_spaces: &[SpaceRecord],
) -> (
    HashMap<i64, (&'static [u8], u32)>,
    HashMap<i64, (&'static [u8], u32)>,
) {
    let folder_badges = home_folders
        .iter()
        .map(|f| (f.id, (icon_by_name(&f.icon), t.tag_color(f.color).fg)))
        .collect();
    let space_badges = home_spaces
        .iter()
        .map(|s| (s.id, (icon_by_name(&s.icon), t.tag_color(s.color).fg)))
        .collect();
    (folder_badges, space_badges)
}

pub(crate) fn resolve_home_note_badge(
    meeting: &MeetingRecord,
    folder_badges: &HashMap<i64, (&'static [u8], u32)>,
    space_badges: &HashMap<i64, (&'static [u8], u32)>,
) -> Option<(&'static [u8], u32)> {
    meeting
        .folder_id
        .and_then(|fid| folder_badges.get(&fid).copied())
        .or_else(|| space_badges.get(&meeting.space_id).copied())
}

const COLLECTION_ROW_GAP_REM: f32 = 2.0;
const COLLECTION_GROUP_EXTRA_TOP_REM: f32 = 12.0;
const COLLECTION_HEADER_HEIGHT_REM: f32 = 19.0;
const COLLECTION_ROW_HEIGHT_WITH_SUBTITLE_REM: f32 = 44.0;
const COLLECTION_ROW_HEIGHT_NO_SUBTITLE_REM: f32 = 40.0;
const COLLECTION_OVERSCAN_REM: f32 = 450.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CollectionCacheKey {
    Home,
    Space(i64),
    Folder(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedMeetingDisplay {
    pub fingerprint: u64,
    pub date_bucket: String,
    pub time_str: String,
    pub subtitle: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CollectionRowKind {
    BucketHeader {
        label: String,
        is_first_group: bool,
    },
    Meeting {
        meeting_idx: usize,
        meeting_id: i64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct CollectionRow {
    pub kind: CollectionRowKind,
    pub top_rem: f32,
    pub height_rem: f32,
}

fn meeting_display_fingerprint(m: &MeetingRecord) -> u64 {
    let mut h = DefaultHasher::new();
    m.created_at.hash(&mut h);
    m.speaker_names.hash(&mut h);
    m.raw_notes.hash(&mut h);
    m.enhanced_notes.hash(&mut h);
    m.first_transcript_text.hash(&mut h);
    h.finish()
}

pub struct CollectionDisplayCache {
    cached_today: Option<NaiveDate>,
    entries: HashMap<i64, CachedMeetingDisplay>,
    last_collection_key: Option<CollectionCacheKey>,
    last_meetings_rev: u64,
    last_meeting_count: usize,
    pub rows: Vec<CollectionRow>,
    pub total_list_h: f32,
    pub list_top_rem: Rc<Cell<f32>>,
    #[cfg(test)]
    pub layout_rebuilds: usize,
    #[cfg(test)]
    pub entry_recomputes: usize,
}

impl Default for CollectionDisplayCache {
    fn default() -> Self {
        Self::new()
    }
}

impl CollectionDisplayCache {
    pub fn new() -> Self {
        Self {
            cached_today: None,
            entries: HashMap::new(),
            last_collection_key: None,
            last_meetings_rev: u64::MAX,
            last_meeting_count: 0,
            rows: Vec::new(),
            total_list_h: 0.0,
            list_top_rem: Rc::new(Cell::new(0.0)),
            #[cfg(test)]
            layout_rebuilds: 0,
            #[cfg(test)]
            entry_recomputes: 0,
        }
    }

    pub fn ensure_fresh(
        &mut self,
        key: CollectionCacheKey,
        meetings: &[&MeetingRecord],
        meetings_rev: u64,
        today: NaiveDate,
    ) {
        let day_changed = self.cached_today != Some(today);
        if day_changed {
            self.entries.clear();
            self.cached_today = Some(today);
        }

        if !day_changed
            && self.last_collection_key == Some(key)
            && self.last_meetings_rev == meetings_rev
            && self.last_meeting_count == meetings.len()
        {
            return;
        }

        if self.last_collection_key != Some(key) {
            self.list_top_rem.set(0.0);
        }

        let rev_changed = day_changed || self.last_meetings_rev != meetings_rev;

        // Refresh per-meeting derived display strings only for new or modified meetings.
        for &m in meetings {
            let needs_update = match self.entries.get(&m.id) {
                None => true,
                Some(existing) => {
                    rev_changed && existing.fingerprint != meeting_display_fingerprint(m)
                }
            };
            if needs_update {
                let fp = meeting_display_fingerprint(m);
                let display = CachedMeetingDisplay {
                    fingerprint: fp,
                    date_bucket: date_bucket_label_for_today(m.created_at, today),
                    time_str: format_meeting_time_for_today(m.created_at, today),
                    subtitle: note_row_subtitle(m),
                };
                self.entries.insert(m.id, display);
                #[cfg(test)]
                {
                    self.entry_recomputes += 1;
                }
            }
        }

        // Prune stale deleted meeting IDs when viewing Home (full meeting set) if map grew large.
        if key == CollectionCacheKey::Home && self.entries.len() > meetings.len().saturating_mul(2) + 64 {
            let live_ids: std::collections::HashSet<i64> = meetings.iter().map(|m| m.id).collect();
            self.entries.retain(|id, _| live_ids.contains(id));
        }

        // Flatten grouped bucket headers + meeting rows into cumulative rem offsets.
        self.rows.clear();
        let mut cum_y_rem = 0.0_f32;
        let mut last_bucket: Option<&str> = None;
        let mut group_count = 0usize;

        for (meeting_idx, &m) in meetings.iter().enumerate() {
            let entry = &self.entries[&m.id];
            if last_bucket != Some(entry.date_bucket.as_str()) {
                let is_first_group = group_count == 0;
                let header_h = if is_first_group {
                    COLLECTION_HEADER_HEIGHT_REM
                } else {
                    COLLECTION_HEADER_HEIGHT_REM + COLLECTION_GROUP_EXTRA_TOP_REM
                };
                self.rows.push(CollectionRow {
                    kind: CollectionRowKind::BucketHeader {
                        label: entry.date_bucket.clone(),
                        is_first_group,
                    },
                    top_rem: cum_y_rem,
                    height_rem: header_h,
                });
                cum_y_rem += header_h + COLLECTION_ROW_GAP_REM;
                last_bucket = Some(entry.date_bucket.as_str());
                group_count += 1;
            }

            let row_h = if entry.subtitle.is_empty() {
                COLLECTION_ROW_HEIGHT_NO_SUBTITLE_REM
            } else {
                COLLECTION_ROW_HEIGHT_WITH_SUBTITLE_REM
            };
            self.rows.push(CollectionRow {
                kind: CollectionRowKind::Meeting {
                    meeting_idx,
                    meeting_id: m.id,
                },
                top_rem: cum_y_rem,
                height_rem: row_h,
            });
            cum_y_rem += row_h + COLLECTION_ROW_GAP_REM;
        }

        self.total_list_h = (cum_y_rem - COLLECTION_ROW_GAP_REM).max(0.0);
        self.last_collection_key = Some(key);
        self.last_meetings_rev = meetings_rev;
        self.last_meeting_count = meetings.len();
        #[cfg(test)]
        {
            self.layout_rebuilds += 1;
        }
    }

    pub fn entry(&self, meeting_id: i64) -> Option<&CachedMeetingDisplay> {
        self.entries.get(&meeting_id)
    }
}

/// Computes `(vis_range, top_spacer_rem, bottom_spacer_rem)` for a virtualized collection list.
pub fn visible_collection_range(
    rows: &[CollectionRow],
    total_list_h: f32,
    scroll_y_rem: f32,
    list_top_rem: f32,
    vp_h_rem: f32,
    overscan_rem: f32,
) -> (Range<usize>, f32, f32) {
    if rows.is_empty() {
        return (0..0, 0.0, 0.0);
    }
    let list_scroll_y = (scroll_y_rem - list_top_rem).max(0.0);
    let min_vis_y = (list_scroll_y - overscan_rem).max(0.0);
    let max_vis_y = list_scroll_y + vp_h_rem + overscan_rem;

    let vis_start = rows
        .partition_point(|r| r.top_rem + r.height_rem < min_vis_y)
        .min(rows.len());
    let vis_end = rows
        .partition_point(|r| r.top_rem <= max_vis_y)
        .max(vis_start)
        .min(rows.len());

    let top_spacer_rem = if vis_start == 0 {
        0.0
    } else if vis_start < rows.len() {
        (rows[vis_start].top_rem - COLLECTION_ROW_GAP_REM).max(0.0)
    } else {
        total_list_h
    };
    let bottom_spacer_rem = if vis_end < rows.len() {
        let rendered_end_y = if vis_end > 0 {
            rows[vis_end - 1].top_rem + rows[vis_end - 1].height_rem
        } else {
            0.0
        };
        (total_list_h - rendered_end_y - COLLECTION_ROW_GAP_REM).max(0.0)
    } else {
        0.0
    };

    (vis_start..vis_end, top_spacer_rem, bottom_spacer_rem)
}

#[allow(clippy::too_many_arguments)]
pub fn render_collection_page(
    t: &Theme,
    root: WeakEntity<RootView>,
    kind: CollectionKind<'_>,
    meetings: &[&MeetingRecord],
    meetings_rev: u64,
    cache: &mut CollectionDisplayCache,
    scroll_handle: &ScrollHandle,
    scale: f32,
    icon_picker_progress: f32,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let scale = scale.max(0.5);
    let cache_key = match &kind {
        CollectionKind::Home { .. } => CollectionCacheKey::Home,
        CollectionKind::Space(sp, _) => CollectionCacheKey::Space(sp.id),
        CollectionKind::Folder(fl, _) => CollectionCacheKey::Folder(fl.id),
    };
    let today = Local::now().date_naive();
    cache.ensure_fresh(cache_key, meetings, meetings_rev, today);

    let mut inner = div()
        .w_full()
        .min_w(px(0.))
        .max_w(rem(680.))
        .flex()
        .flex_col();

    let is_home = matches!(kind, CollectionKind::Home { .. });
    let (home_spaces, home_folders): (&[SpaceRecord], &[FolderRecord]) = match &kind {
        CollectionKind::Home {
            spaces, folders, ..
        } => (spaces, folders),
        _ => (&[], &[]),
    };
    let (folder_badges, space_badges) = if is_home {
        build_home_badge_maps(&t_copy, home_folders, home_spaces)
    } else {
        (HashMap::new(), HashMap::new())
    };
    match kind {
        CollectionKind::Home {
            header: coming_up, ..
        } => {
            if let Some(el) = coming_up {
                inner = inner.child(el);
            }
            inner = inner.child(
                div()
                    .w_full()
                    .mt(rem(18.))
                    .px(rem(26.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(rem(12.))
                    .child(
                        div()
                            .font_family(FONT_SERIF)
                            .font_weight(FontWeight::NORMAL)
                            .text_size(rem(24.))
                            .line_height(rem(28.))
                            .text_color(rgba(t.text_primary))
                            .child("Notes"),
                    )
                    .child(render_new_note_button(t, root.clone(), fades)),
            );
        }
        CollectionKind::Folder(fl, _space_name) => {
            let tag = t.tag_color(fl.color);
            let folder_id = fl.id;
            let desc_fade = fades.get("col-desc-btn").copied().unwrap_or(0.0);
            inner = inner
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(rem(12.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(10.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .relative()
                                        .child(
                                            div()
                                                .id("collection-icon-badge")
                                                .relative()
                                                .w(rem(32.))
                                                .h(rem(32.))
                                                .rounded(rem(8.))
                                                .bg(rgba(tag.bg))
                                                .border(px(2.))
                                                .border_color(rgba(tag.border))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(rgba(t.border_strong)))
                                                .on_mouse_down(MouseButton::Left, {
                                                    let root = root.clone();
                                                    move |_, _, cx| {
                                                        let _ = root.update(cx, |r, cx| {
                                                            r.toggle_icon_picker(cx)
                                                        });
                                                        cx.stop_propagation();
                                                    }
                                                })
                                                .child(
                                                    svg()
                                                        .data(icon_by_name(&fl.icon))
                                                        .w(rem(16.))
                                                        .h(rem(16.))
                                                        .text_color(rgba(tag.fg)),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("collection-icon-edit-badge")
                                                .absolute()
                                                .right(rem(-4.5))
                                                .bottom(rem(-4.5))
                                                .w(rem(16.))
                                                .h(rem(16.))
                                                .p(px(2.5))
                                                .rounded_full()
                                                .bg(rgba(t.bg_canvas))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .on_mouse_down(MouseButton::Left, {
                                                    let root = root.clone();
                                                    move |_, _, cx| {
                                                        let _ = root.update(cx, |r, cx| {
                                                            r.toggle_icon_picker(cx)
                                                        });
                                                        cx.stop_propagation();
                                                    }
                                                })
                                                .child(
                                                    div()
                                                        .size_full()
                                                        .rounded_full()
                                                        .bg(rgba(lerp_rgb(
                                                            tag.fg,
                                                            t.bg_elevated,
                                                            0.10,
                                                        )))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            div()
                                                                .relative()
                                                                .left(px(1.))
                                                                .top(px(-1.))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .child(
                                                                    svg()
                                                                        .data(EDIT_BADGE_ICON)
                                                                        .w(rem(7.))
                                                                        .h(rem(7.))
                                                                        .text_color(rgba(
                                                                            0xffffffff,
                                                                        )),
                                                                ),
                                                        ),
                                                ),
                                        )
                                        .when(icon_picker_progress > 0.005, |el| {
                                            el.child(render_icon_customizer(
                                                &t_copy,
                                                root.clone(),
                                                false,
                                                fl.id,
                                                &fl.icon,
                                                fl.color,
                                                icon_picker_progress,
                                                fades,
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .font_family(FONT_SERIF)
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(rem(26.))
                                        .text_color(rgba(t.text_primary))
                                        .child(fl.name.clone()),
                                ),
                        )
                        .child(render_new_note_button(t, root.clone(), fades)),
                )
                .child(
                    div()
                        .mt(rem(4.))
                        .flex()
                        .flex_row()
                        .items_center()
                        .child(
                            div()
                                .id("folder-description-btn")
                                .ml(rem(-8.))
                                .px(rem(8.))
                                .py(rem(4.))
                                .rounded(rem(8.))
                                .bg(rgba(with_alpha(t.bg_hover, desc_fade)))
                                .cursor_pointer()
                                .font_family(FONT_UI)
                                .text_size(rem(13.))
                                .text_color(rgba(if fl.description.trim().is_empty() {
                                    with_alpha(t.text_secondary, desc_fade)
                                } else {
                                    lerp_rgb(t.text_secondary, t.text_primary, desc_fade)
                                }))
                                .on_hover({
                                    let root = root.clone();
                                    move |hovered, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.animate_fade(
                                                "col-desc-btn",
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
                                            r.open_rename_folder_modal_on_description(
                                                folder_id, cx,
                                            )
                                        });
                                        cx.stop_propagation();
                                    }
                                })
                                .child(if fl.description.trim().is_empty() {
                                    "Add description".to_string()
                                } else {
                                    fl.description.clone()
                                }),
                        ),
                );
        }
        CollectionKind::Space(sp, folder_count) => {
            let tag = t.tag_color(sp.color);
            inner = inner
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(rem(12.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(10.))
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .relative()
                                        .child(
                                            div()
                                                .id("collection-icon-badge")
                                                .relative()
                                                .w(rem(32.))
                                                .h(rem(32.))
                                                .rounded(rem(8.))
                                                .bg(rgba(tag.bg))
                                                .border(px(2.))
                                                .border_color(rgba(tag.border))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(rgba(t.border_strong)))
                                                .on_mouse_down(MouseButton::Left, {
                                                    let root = root.clone();
                                                    move |_, _, cx| {
                                                        let _ = root.update(cx, |r, cx| {
                                                            r.toggle_icon_picker(cx)
                                                        });
                                                        cx.stop_propagation();
                                                    }
                                                })
                                                .child(
                                                    svg()
                                                        .data(icon_by_name(&sp.icon))
                                                        .w(rem(16.))
                                                        .h(rem(16.))
                                                        .text_color(rgba(tag.fg)),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("collection-icon-edit-badge")
                                                .absolute()
                                                .right(rem(-4.5))
                                                .bottom(rem(-4.5))
                                                .w(rem(16.))
                                                .h(rem(16.))
                                                .p(px(2.5))
                                                .rounded_full()
                                                .bg(rgba(t.bg_canvas))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .on_mouse_down(MouseButton::Left, {
                                                    let root = root.clone();
                                                    move |_, _, cx| {
                                                        let _ = root.update(cx, |r, cx| {
                                                            r.toggle_icon_picker(cx)
                                                        });
                                                        cx.stop_propagation();
                                                    }
                                                })
                                                .child(
                                                    div()
                                                        .size_full()
                                                        .rounded_full()
                                                        .bg(rgba(lerp_rgb(
                                                            tag.fg,
                                                            t.bg_elevated,
                                                            0.10,
                                                        )))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            div()
                                                                .relative()
                                                                .left(px(1.))
                                                                .top(px(-1.))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .child(
                                                                    svg()
                                                                        .data(EDIT_BADGE_ICON)
                                                                        .w(rem(7.))
                                                                        .h(rem(7.))
                                                                        .text_color(rgba(
                                                                            0xffffffff,
                                                                        )),
                                                                ),
                                                        ),
                                                ),
                                        )
                                        .when(icon_picker_progress > 0.005, |el| {
                                            el.child(render_icon_customizer(
                                                &t_copy,
                                                root.clone(),
                                                true,
                                                sp.id,
                                                &sp.icon,
                                                sp.color,
                                                icon_picker_progress,
                                                fades,
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .font_family(FONT_SERIF)
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(rem(26.))
                                        .text_color(rgba(t.text_primary))
                                        .child(sp.name.clone()),
                                ),
                        )
                        .child(render_new_note_button(t, root.clone(), fades)),
                )
                .child(
                    div()
                        .mt(rem(6.))
                        .font_family(FONT_UI)
                        .text_size(rem(12.5))
                        .text_color(rgba(t.text_muted))
                        .child(format!(
                            "{} · {} {}",
                            if sp.description.is_empty() {
                                "Private space"
                            } else {
                                &sp.description
                            },
                            folder_count,
                            if folder_count == 1 { "folder" } else { "folders" }
                        )),
                );
        }
    }

    let allow_row_delete = !is_home;

    let vp_h_rem = (scroll_handle.bounds().size.height.as_f32() / scale).max(700.0);
    let scroll_y_rem = (-scroll_handle.offset().y.as_f32() / scale).max(0.0);
    let list_top_rem = cache.list_top_rem.get();
    let (vis_range, top_spacer_rem, bottom_spacer_rem) = visible_collection_range(
        &cache.rows,
        cache.total_list_h,
        scroll_y_rem,
        list_top_rem,
        vp_h_rem,
        COLLECTION_OVERSCAN_REM,
    );

    let list_top_cell = cache.list_top_rem.clone();
    let scroll_for_measure = scroll_handle.clone();

    // Compact grouped notes list (virtualized to visible rows + overscan):
    // - On Home: inset by 18px + inner 8px = 26px to align with "Upcoming" / "Notes" headers.
    // - On Folder/Space: bleed -8px on both sides so row px(8) aligns icons/dates flush with the header & New note button.
    let list = div()
        .relative()
        .mt(rem(12.))
        .when(is_home, |el| el.w_full().px(rem(18.)))
        .when(!is_home, |el| el.mx(rem(-8.)))
        .flex()
        .flex_col()
        .gap(rem(COLLECTION_ROW_GAP_REM))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let s = (window.rem_size().as_f32() / 16.0).max(0.5);
                    let scroll_origin_y = scroll_for_measure.bounds().origin.y.as_f32();
                    let scroll_offset_y = scroll_for_measure.offset().y.as_f32();
                    let top_rem =
                        ((bounds.origin.y.as_f32() - scroll_origin_y - scroll_offset_y) / s)
                            .max(0.0);
                    list_top_cell.set(top_rem);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .w(px(1.))
            .h(px(1.)),
        )
        .when(cache.rows.is_empty(), |el| {
            el.child(
                div()
                    .when(!is_home, |e| e.px(rem(8.)))
                    .py(rem(24.))
                    .font_family(FONT_UI)
                    .text_size(rem(13.))
                    .text_color(rgba(t.text_muted))
                    .child("No notes yet."),
            )
        })
        .when(top_spacer_rem > 0.5, |el| {
            el.child(div().w_full().h(rem(top_spacer_rem)).flex_shrink_0())
        })
        .children(cache.rows[vis_range].iter().map(|row| match &row.kind {
            CollectionRowKind::BucketHeader {
                label,
                is_first_group,
            } => div()
                .w_full()
                .px(rem(8.))
                .when(!*is_first_group, |el| {
                    el.pt(rem(COLLECTION_GROUP_EXTRA_TOP_REM))
                })
                .pb(rem(3.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_size(rem(12.))
                .text_color(rgba(t_copy.text_muted))
                .child(label.clone())
                .into_any_element(),
            CollectionRowKind::Meeting {
                meeting_idx,
                meeting_id,
            } => {
                let m = meetings[*meeting_idx];
                let mid = *meeting_id;
                let (subtitle, time_str) = cache
                    .entry(mid)
                    .map(|e| (e.subtitle.as_str(), e.time_str.as_str()))
                    .unwrap_or(("", ""));
                let row_hov_key = format!("row-hov-{mid}");
                let row_del_key = format!("row-del-{mid}");
                let row_fade = if allow_row_delete {
                    fades.get(&row_hov_key).copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                let del_fade = if allow_row_delete {
                    fades.get(&row_del_key).copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                let note_badge: Option<(&'static [u8], u32)> = if is_home {
                    resolve_home_note_badge(m, &folder_badges, &space_badges)
                } else {
                    None
                };

                div()
                    .id(format!("meeting-row-{mid}"))
                    .w_full()
                    .px(rem(8.))
                    .py(rem(5.))
                    .rounded(rem(12.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(10.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                    .when(allow_row_delete, |el| {
                        let root = root.clone();
                        let key = row_hov_key.clone();
                        el.on_hover(move |hovered, _, cx| {
                            let _ = root.update(cx, |r, cx| {
                                r.animate_fade(&key, if *hovered { 1.0 } else { 0.0 }, cx);
                            });
                        })
                    })
                    .on_mouse_down(MouseButton::Left, {
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| {
                                r.open_or_focus(TabTarget::Meeting(mid), cx)
                            });
                            cx.stop_propagation();
                        }
                    })
                    .child(
                        div()
                            .w(rem(30.))
                            .h(rem(30.))
                            .rounded(rem(8.))
                            .bg(rgba(t_copy.bg_sunken))
                            .border_1()
                            .border_color(rgba(t_copy.border_subtle))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(
                                svg()
                                    .data(ICON_NOTE)
                                    .w(rem(16.))
                                    .h(rem(16.))
                                    .text_color(rgba(t_copy.text_secondary)),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_size(rem(13.5))
                                    .line_height(rem(18.))
                                    .text_color(rgba(t_copy.text_primary))
                                    .child(m.title.clone()),
                            )
                            .when(!subtitle.is_empty(), |el| {
                                el.child(
                                    div()
                                        .font_family(FONT_UI)
                                        .text_size(rem(12.))
                                        .line_height(rem(16.))
                                        .text_color(rgba(t_copy.text_muted))
                                        .child(subtitle.to_string()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_shrink_0()
                            .h(rem(26.))
                            .flex()
                            .items_center()
                            .justify_end()
                            .child(
                                div()
                                    .opacity((1.0 - row_fade).clamp(0.0, 1.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(6.))
                                    .when_some(note_badge, |el, (ic, col)| {
                                        el.child(
                                            svg()
                                                .data(ic)
                                                .w(rem(13.))
                                                .h(rem(13.))
                                                .flex_shrink_0()
                                                .text_color(rgba(col)),
                                        )
                                    })
                                    .child(
                                        div()
                                            .font_family(FONT_UI)
                                            .text_size(rem(12.))
                                            .text_color(rgba(t_copy.text_muted))
                                            .child(time_str.to_string()),
                                    ),
                            )
                            .when(allow_row_delete && row_fade > 0.01, |el| {
                                let root_h = root.clone();
                                let root_c = root.clone();
                                let key = row_del_key.clone();
                                let del_bg = with_alpha(t_copy.bg_active, del_fade);
                                let del_fg =
                                    lerp_rgb(t_copy.text_muted, t_copy.error, del_fade);
                                el.child(
                                    div()
                                        .id(format!("meeting-row-del-{mid}"))
                                        .absolute()
                                        .right_0()
                                        .w(rem(26.))
                                        .h(rem(26.))
                                        .rounded(rem(7.))
                                        .bg(rgba(del_bg))
                                        .opacity(row_fade.clamp(0.0, 1.0))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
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
                                                r.open_delete_meeting_modal(mid, cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_TRASH)
                                                .w(rem(17.))
                                                .h(rem(17.))
                                                .text_color(rgba(del_fg)),
                                        ),
                                )
                            }),
                    )
                    .into_any_element()
            }
        }))
        .when(bottom_spacer_rem > 0.5, |el| {
            el.child(div().w_full().h(rem(bottom_spacer_rem)).flex_shrink_0())
        });

    let root_as = root.clone();
    let scroll_as = scroll_handle.clone();
    div()
        .id("collection-page")
        .track_scroll(scroll_handle)
        .on_mouse_down(MouseButton::Middle, move |ev, _, cx| {
            let _ = root_as.update(cx, |r, cx| {
                r.start_autoscroll(scroll_as.clone(), ev.position, cx);
            });
            cx.stop_propagation();
        })
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .overflow_y_scroll()
        .overflow_x_hidden()
        .bg(rgba(t.bg_canvas))
        .child(
            smooth_scroll_wrapper(SmoothScrollId::Page, scroll_handle.clone(), root.clone())
                .flex()
                .flex_col()
                .items_center()
                .px(rem(32.))
                .py(rem(24.))
                .child(inner.child(list)),
        )
        .into_any_element()
}

fn render_new_note_button(
    t: &Theme,
    root: WeakEntity<RootView>,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let add_fade = fades.get("col-add-notes").copied().unwrap_or(0.0);
    let root_h = root.clone();
    let bg = lerp_rgb(t.bg_canvas, t.bg_hover, add_fade);
    let bd = lerp_rgb(t.border_subtle, t.border_color, add_fade);

    div()
        .id("collection-new-meeting")
        .flex_shrink_0()
        .h(rem(30.))
        .px(rem(10.))
        .rounded(rem(8.))
        .bg(rgba(bg))
        .border_1()
        .border_color(rgba(bd))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(6.))
        .on_hover(move |hovered, _, cx| {
            let _ = root_h.update(cx, |r, cx| {
                r.animate_fade("col-add-notes", if *hovered { 1.0 } else { 0.0 }, cx);
            });
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = root.update(cx, |r, cx| r.create_and_open_meeting(cx));
            cx.stop_propagation();
        })
        .child(
            svg()
                .data(ICON_PLUS)
                .w(rem(15.))
                .h(rem(15.))
                .text_color(rgba(t.text_primary)),
        )
        .child(
            div()
                .font_family(FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_size(rem(12.5))
                .text_color(rgba(t.text_primary))
                .child("New note"),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_icon_customizer(
    t: &Theme,
    root: WeakEntity<RootView>,
    is_space: bool,
    entity_id: i64,
    cur_icon: &str,
    cur_color: u32,
    progress: f32,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;
    let is_dark = t.is_dark();
    let cur_icon_owned = cur_icon.to_string();
    let cur_idx = color_index_from_stored(cur_color);
    let active_tag = t.tag_colors[cur_idx];
    let chip_check_color = |rgb: u32| -> u32 {
        let r = ((rgb >> 24) & 0xff) as f32;
        let g = ((rgb >> 16) & 0xff) as f32;
        let b = ((rgb >> 8) & 0xff) as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        if luma > 165.0 { 0x201f1cff } else { 0xffffffff }
    };

    // Floating deferred popover — identical to Rename modal's icon picker, shifts nothing on page
    deferred(
        div()
            .id("collection-icon-popover")
            .occlude()
            .absolute()
            .top(rem(40.))
            .left(rem(if is_space { -110.0 } else { 0.0 }))
            .w(rem(254.))
            .p(rem(7.))
            .rounded(rem(11.))
            .bg(rgba(t.bg_canvas))
            .border_1()
            .border_color(rgba(t.border_color))
            .shadow(vec![t.shadow_lg()])
            .opacity(progress.clamp(0.0, 1.0))
            .flex()
            .flex_col()
            .gap(rem(7.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // 20 compact squircle color chips (2 rows x 10) identical to Rename modal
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
                                .id(format!("pick-col-row-{row_i}"))
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .children(range.map(|idx| {
                                    let tc = t_copy.tag_colors[idx];
                                    let icon_keep = cur_icon_owned.clone();
                                    let is_sel = cur_idx == idx;
                                    let key = format!("col-chip-{idx}");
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
                                        .id(format!("pick-col-{idx}"))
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
                                                r.set_custom_icon(
                                                    is_space,
                                                    entity_id,
                                                    &icon_keep,
                                                    idx as u32,
                                                    cx,
                                                )
                                            });
                                            cx.stop_propagation();
                                        })
                                        .when(is_sel, |el| {
                                            el.child(
                                                svg()
                                                    .data(PICKER_CHECK_ICON)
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
            // 70 compact solid filled icons in 7 rows x 10 columns (all tinted by selected color)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(rem(1.))
                    .children(FILLED_ICONS.chunks(10).enumerate().map(|(row_i, row)| {
                        div()
                            .id(format!("cust-row-{row_i}"))
                            .w_full()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .gap(rem(1.))
                            .children(row.iter().map(|(key, svg_bytes)| {
                                let key_s = (*key).to_string();
                                let active = cur_icon_owned == *key;
                                let root = root.clone();
                                div()
                                    .id(format!("pick-icon-{key}"))
                                    .w(rem(23.))
                                    .h(rem(23.))
                                    .rounded(rem(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(rgba(if active {
                                        t_copy.bg_active
                                    } else {
                                        0x00000000
                                    }))
                                    .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.set_custom_icon(
                                                is_space,
                                                entity_id,
                                                &key_s,
                                                cur_idx as u32,
                                                cx,
                                            )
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
    .with_priority(960)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub fn render_models_page(
    t: &Theme,
    root: WeakEntity<RootView>,
    scroll_handle: &ScrollHandle,
    selected_asr: &str,
    selected_llm: &str,
    download: Option<&DownloadProgress>,
    model_readiness: &HashMap<String, bool>,
    fades: &HashMap<String, f32>,
    tooltip_display: Option<&str>,
    tooltip_progress: f32,
) -> AnyElement {
    let asr_options: [ModelRowSpec; 5] = [
        ModelRowSpec {
            id: PARAKEET_V3_ID,
            name: "Parakeet TDT 0.6B v3",
            size: "710 MB",
            desc: "Fast multilingual speech recognition.",
            logo: ICON_LOGO_PARAKEET,
        },
        ModelRowSpec {
            id: COHERE_NANO_Q8_ID,
            name: "Cohere Transcribe 2.0 Nano",
            size: "504 MB",
            desc: "High-accuracy 14-language transcription.",
            logo: ICON_LOGO_COHERE,
        },
        ModelRowSpec {
            id: COHERE_NANO_Q4_ID,
            name: "Cohere Transcribe 2.0 Nano Lite",
            size: "367 MB",
            desc: "Lighter build for lower RAM usage.",
            logo: ICON_LOGO_COHERE,
        },
        ModelRowSpec {
            id: "moonshine-base",
            name: "Moonshine Base",
            size: "140 MB",
            desc: "Lightweight model for short clips. Coming soon.",
            logo: ICON_LOGO_MOONSHINE,
        },
        ModelRowSpec {
            id: "whisper-base-en",
            name: "Whisper base.en",
            size: "180 MB",
            desc: "Balanced English transcription. Coming soon.",
            logo: ICON_LOGO_WHISPER,
        },
    ];

    let diarize_options: [ModelRowSpec; 1] = [ModelRowSpec {
        id: WESPEAKER_RESNET34_ID,
        name: "PyAnnote + WeSpeaker",
        size: "32 MB",
        desc: "Splits speakers and recognizes saved voices.",
        logo: ICON_LOGO_PYANNOTE,
    }];

    let llm_options: [ModelRowSpec; 2] = [
        ModelRowSpec {
            id: KOMMA_BRIEF_1_7B_ID,
            name: "Komma Brief 1.7B",
            size: "1.85 GB",
            desc: "Best detail retention for long notes.",
            logo: ICON_LOGO_KOMMA,
        },
        ModelRowSpec {
            id: KOMMA_JOT_0_6B_ID,
            name: "Komma Jot 0.6B",
            size: "400 MB",
            desc: "Fastest local note enhancement.",
            logo: ICON_LOGO_KOMMA,
        },
    ];

    let root_as = root.clone();
    let scroll_as = scroll_handle.clone();
    div()
        .id("models-page")
        .track_scroll(scroll_handle)
        .on_mouse_down(MouseButton::Middle, move |ev, _, cx| {
            let _ = root_as.update(cx, |r, cx| {
                r.start_autoscroll(scroll_as.clone(), ev.position, cx);
            });
            cx.stop_propagation();
        })
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .overflow_y_scroll()
        .overflow_x_hidden()
        .bg(rgba(t.bg_canvas))
        .child(
            smooth_scroll_wrapper(SmoothScrollId::Page, scroll_handle.clone(), root.clone())
                .flex()
                .flex_col()
                .items_center()
                .px(rem(32.))
                .py(rem(32.))
                .child(
                    div()
                        .w_full()
                        .max_w(rem(640.))
                        .flex()
                        .flex_col()
                        .gap(rem(24.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(rem(4.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(10.))
                                .child(
                                    div()
                                        .font_family(FONT_SERIF)
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(rem(26.))
                                        .line_height(rem(29.))
                                        .text_color(rgba(t.text_primary))
                                        .child("Models"),
                                )
                                .child({
                                    let mf_fade =
                                        fades.get("models-folder-btn").copied().unwrap_or(0.0);
                                    let mf_bg = lerp_rgb(t.bg_canvas, t.bg_hover, mf_fade);
                                    let mf_fg = lerp_rgb(t.text_muted, t.text_primary, mf_fade);
                                    let show_mf_tt = tooltip_display == Some("models-folder-btn")
                                        && tooltip_progress > 0.005;
                                    let root_mf = root.clone();
                                    let root_mf_c = root.clone();
                                    div()
                                        .id("open-models-folder-btn")
                                        .relative()
                                        .w(rem(27.))
                                        .h(rem(27.))
                                        .rounded(rem(8.))
                                        .bg(rgba(mf_bg))
                                        .border(px(1.5))
                                        .border_color(rgba(t.border_color))
                                        .cursor_pointer()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_mf.update(cx, |r, cx| {
                                                r.animate_fade(
                                                    "models-folder-btn",
                                                    if *hovered { 1.0 } else { 0.0 },
                                                    cx,
                                                );
                                                if *hovered {
                                                    r.set_toolbar_tooltip_hover(
                                                        Some("models-folder-btn"),
                                                        cx,
                                                    );
                                                } else {
                                                    r.clear_toolbar_tooltip_hover(
                                                        "models-folder-btn",
                                                        cx,
                                                    );
                                                }
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = root_mf_c.update(cx, |r, cx| {
                                                r.dismiss_toolbar_tooltip("models-folder-btn", cx);
                                                r.open_models_folder(cx);
                                            });
                                            cx.stop_propagation();
                                        })
                                        .child(
                                            svg()
                                                .data(ICON_MODEL_FOLDER)
                                                .w(rem(17.))
                                                .h(rem(17.))
                                                .flex_shrink_0()
                                                .text_color(rgba(mf_fg)),
                                        )
                                        .when(show_mf_tt, |el| {
                                            el.child(render_anchored_tooltip(
                                                "Open Models Folder",
                                                None,
                                                tooltip_progress,
                                                t,
                                            ))
                                        })
                                }),
                        )
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .text_size(rem(14.))
                                .line_height(rem(18.))
                                .text_color(rgba(t.text_muted))
                                .child("Models run locally and unload automatically when idle."),
                        ),
                )
                .child(render_model_section(
                    t,
                    root.clone(),
                    "Transcription",
                    ModelSectionKind::Asr,
                    &asr_options,
                    selected_asr,
                    download,
                    model_readiness,
                    fades,
                    tooltip_display,
                    tooltip_progress,
                ))
                .child(render_model_section(
                    t,
                    root.clone(),
                    "Speaker Diarization",
                    ModelSectionKind::Diarize,
                    &diarize_options,
                    WESPEAKER_RESNET34_ID,
                    download,
                    model_readiness,
                    fades,
                    tooltip_display,
                    tooltip_progress,
                ))
                .child(render_model_section(
                    t,
                    root,
                    "Note Enhancement",
                    ModelSectionKind::Llm,
                    &llm_options,
                    selected_llm,
                    download,
                    model_readiness,
                    fades,
                    tooltip_display,
                    tooltip_progress,
                )),
                ),
        )
        .into_any_element()
}

struct ModelRowSpec {
    id: &'static str,
    name: &'static str,
    size: &'static str,
    desc: &'static str,
    logo: &'static [u8],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelSectionKind {
    Asr,
    Diarize,
    Llm,
}

fn render_dashed_divider(color: u32) -> AnyElement {
    super::render_dashed_divider(color, 16.0, 0.0)
}

#[allow(clippy::too_many_arguments)]
fn render_model_section(
    t: &Theme,
    root: WeakEntity<RootView>,
    title: &'static str,
    kind: ModelSectionKind,
    options: &[ModelRowSpec],
    selected_id: &str,
    download: Option<&DownloadProgress>,
    model_readiness: &HashMap<String, bool>,
    fades: &HashMap<String, f32>,
    tooltip_display: Option<&str>,
    tooltip_progress: f32,
) -> AnyElement {
    let t_copy = *t;
    let count = options.len();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(rem(8.))
        .child(
            div()
                .pl(rem(16.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::NORMAL)
                .text_size(rem(14.))
                .text_color(rgba(t.text_muted))
                .child(title),
        )
        .child(
            div()
                .w_full()
                .rounded(rem(18.))
                .bg(rgba(t.bg_elevated))
                .border_1()
                .border_color(rgba(t.border_color))
                .overflow_hidden()
                .flex()
                .flex_col()
                .children(options.iter().enumerate().flat_map(|(i, opt)| {
                    let selected = selected_id == opt.id;
                    let is_last = i + 1 == count;
                    let id_str = opt.id;
                    let root_row = root.clone();
                    let root_hov = root.clone();
                    let root_act_h = root.clone();
                    let root_act_c = root.clone();
                    let is_downloadable = !files_for_model(id_str).is_empty();
                    let downloaded = model_readiness.get(id_str).copied().unwrap_or(false);
                    let dl_state = download.filter(|d| d.model_id == id_str);
                    let is_downloading = dl_state.is_some_and(|d| !d.done);
                    let dl_error = dl_state.and_then(|d| d.error.as_deref());
                    let dl_frac = dl_state.map(|d| d.fraction()).unwrap_or(0.0);
                    let dl_label = dl_state.map(|d| {
                        let mb_done = d.bytes_downloaded as f64 / (1024.0 * 1024.0);
                        let mb_tot = d.total_bytes as f64 / (1024.0 * 1024.0);
                        format!(
                            "{:.0}% · {:.0} / {:.0} MB",
                            d.fraction() * 100.0,
                            mb_done,
                            mb_tot
                        )
                    });

                    let hov_key = format!("model-row-hov-{id_str}");
                    let act_key = format!("model-act-hov-{id_str}");
                    let hov = fades.get(&hov_key).copied().unwrap_or(0.0);
                    let act_hov = fades.get(&act_key).copied().unwrap_or(0.0);
                    let k = if selected { 1.0 } else { hov };
                    let row_bg = lerp_rgb(t_copy.bg_elevated, t_copy.bg_canvas, k);
                    let badge_bg = lerp_rgb(t_copy.bg_canvas, t_copy.bg_hover, k);
                    let badge_bd = lerp_rgb(t_copy.border_subtle, t_copy.border_color, k);
                    let act_bg = lerp_rgb(badge_bg, t_copy.bg_active, act_hov);
                    let act_bd = lerp_rgb(badge_bd, t_copy.border_color, act_hov);
                    let act_fg = if downloaded {
                        lerp_rgb(t_copy.text_muted, t_copy.error, act_hov)
                    } else {
                        lerp_rgb(t_copy.text_muted, t_copy.text_primary, act_hov)
                    };
                    let show_action_btn =
                        !is_downloading && (downloaded || is_downloadable);
                    let show_act_tt =
                        tooltip_display == Some(act_key.as_str()) && tooltip_progress > 0.005;

                    let row = div()
                        .id(format!("model-row-{id_str}"))
                        .w_full()
                        .px(rem(16.))
                        .py(rem(13.))
                        .when(i == 0, |el| el.rounded_t(rem(17.)))
                        .when(is_last, |el| el.rounded_b(rem(17.)))
                        .bg(rgba(row_bg))
                        .when(downloaded, |el| el.cursor_pointer())
                        .on_hover(move |hovered, _, cx| {
                            let _ = root_hov.update(cx, |r, cx| {
                                r.animate_fade(&hov_key, if *hovered { 1.0 } else { 0.0 }, cx);
                            });
                        })
                        .when(downloaded, |el| {
                            el.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = root_row.update(cx, |r, cx| match kind {
                                    ModelSectionKind::Asr => r.set_selected_asr(id_str, cx),
                                    ModelSectionKind::Llm => r.set_selected_llm(id_str, cx),
                                    ModelSectionKind::Diarize => {}
                                });
                                cx.stop_propagation();
                            })
                        })
                        .flex()
                        .flex_col()
                        .gap(rem(8.))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(rem(12.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(rem(12.))
                                        // Soft rounded logo container on the left
                                        .child(
                                            div()
                                                .w(rem(30.))
                                                .h(rem(30.))
                                                .rounded(rem(8.))
                                                .bg(rgba(badge_bg))
                                                .border_1()
                                                .border_color(rgba(badge_bd))
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    svg()
                                                        .data(opt.logo)
                                                        .w(rem(16.))
                                                        .h(rem(16.))
                                                        .text_color(rgba(if selected && downloaded {
                                                            t_copy.accent
                                                        } else {
                                                            t_copy.text_secondary
                                                        })),
                                                ),
                                        )
                                        // Name + short description
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.))
                                                .flex()
                                                .flex_col()
                                                .gap(rem(1.5))
                                                .child(
                                                    div()
                                                        .whitespace_nowrap()
                                                        .overflow_hidden()
                                                        .text_ellipsis()
                                                        .font_family(FONT_UI)
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(rem(13.5))
                                                        .text_color(rgba(t_copy.text_primary))
                                                        .child(opt.name),
                                                )
                                                .child(
                                                    div()
                                                        .whitespace_nowrap()
                                                        .overflow_hidden()
                                                        .text_ellipsis()
                                                        .font_family(FONT_UI)
                                                        .text_size(rem(12.5))
                                                        .text_color(rgba(t_copy.text_muted))
                                                        .child(opt.desc),
                                                ),
                                        ),
                                )
                                // Right side: FONT_MONO size pill + Download/Uninstall icon button to its right
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(rem(6.))
                                        .flex_shrink_0()
                                        .child(
                                            div()
                                                .h(rem(26.))
                                                .px(rem(7.5))
                                                .rounded(rem(7.))
                                                .bg(rgba(badge_bg))
                                                .border_1()
                                                .border_color(rgba(badge_bd))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .font_family(FONT_MONO)
                                                .font_weight(FontWeight::NORMAL)
                                                .text_size(rem(11.5))
                                                .text_color(rgba(t_copy.text_muted))
                                                .child(opt.size),
                                        )
                                        .when(show_action_btn, |el| {
                                            let act_key_h = act_key.clone();
                                            let act_key_c = act_key.clone();
                                            el.child(
                                                div()
                                                    .id(format!("model-act-{id_str}"))
                                                    .relative()
                                                    .w(rem(26.))
                                                    .h(rem(26.))
                                                    .rounded(rem(7.))
                                                    .bg(rgba(act_bg))
                                                    .border_1()
                                                    .border_color(rgba(act_bd))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .on_hover(move |hovered, _, cx| {
                                                        let _ = root_act_h.update(cx, |r, cx| {
                                                            r.animate_fade(
                                                                &act_key_h,
                                                                if *hovered { 1.0 } else { 0.0 },
                                                                cx,
                                                            );
                                                            if *hovered {
                                                                r.set_toolbar_tooltip_hover(
                                                                    Some(&act_key_h),
                                                                    cx,
                                                                );
                                                            } else {
                                                                r.clear_toolbar_tooltip_hover(
                                                                    &act_key_h,
                                                                    cx,
                                                                );
                                                            }
                                                        });
                                                    })
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            let _ = root_act_c.update(cx, |r, cx| {
                                                                r.dismiss_toolbar_tooltip(
                                                                    &act_key_c,
                                                                    cx,
                                                                );
                                                                if downloaded {
                                                                    r.uninstall_model(id_str, cx);
                                                                } else {
                                                                    r.start_model_download(
                                                                        id_str, cx,
                                                                    );
                                                                }
                                                            });
                                                            cx.stop_propagation();
                                                        },
                                                    )
                                                    .child(
                                                        svg()
                                                            .data(if downloaded {
                                                                ICON_UNINSTALL_MODEL
                                                            } else {
                                                                ICON_DOWNLOAD
                                                            })
                                                            .w(rem(15.))
                                                            .h(rem(15.))
                                                            .text_color(rgba(act_fg)),
                                                    )
                                                    .when(show_act_tt, |b| {
                                                        b.child(render_anchored_tooltip(
                                                            if downloaded {
                                                                "Uninstall"
                                                            } else {
                                                                "Download"
                                                            },
                                                            None,
                                                            tooltip_progress,
                                                            &t_copy,
                                                        ))
                                                    }),
                                            )
                                        }),
                                ),
                        )
                        .when(is_downloading, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(rem(4.))
                                    .child(
                                        div()
                                            .w_full()
                                            .h(rem(5.))
                                            .rounded(rem(99.))
                                            .bg(rgba(t_copy.bg_active))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(gpui::relative(dl_frac))
                                                    .rounded(rem(99.))
                                                    .bg(rgba(t_copy.accent)),
                                            ),
                                    )
                                    .when_some(dl_label.clone(), |el2, lbl| {
                                        el2.child(
                                            div()
                                                .font_family(FONT_UI)
                                                .text_size(rem(11.5))
                                                .text_color(rgba(t_copy.text_muted))
                                                .child(lbl),
                                        )
                                    }),
                            )
                        })
                        .when_some(dl_error, |el, err| {
                            el.child(
                                div()
                                    .font_family(FONT_UI)
                                    .text_size(rem(11.5))
                                    .text_color(rgba(t_copy.error))
                                    .child(err.to_string()),
                            )
                        })
                        .into_any_element();

                    if !is_last {
                        vec![row, render_dashed_divider(t_copy.border_color)]
                    } else {
                        vec![row]
                    }
                })),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_badge_maps_match_linear_folder_and_space_lookup() {
        let t = Theme::light();
        let spaces = vec![
            SpaceRecord {
                id: 1,
                name: "Work".to_string(),
                icon: "briefcase".to_string(),
                color: 1,
                description: String::new(),
                default_template: String::new(),
            },
            SpaceRecord {
                id: 2,
                name: "Personal".to_string(),
                icon: "home".to_string(),
                color: 3,
                description: String::new(),
                default_template: String::new(),
            },
        ];
        let folders = vec![FolderRecord {
            id: 10,
            space_id: 1,
            name: "Design".to_string(),
            icon: "folder".to_string(),
            color: 5,
            description: String::new(),
            default_template: String::new(),
        }];
        let meetings = vec![
            MeetingRecord {
                id: 1,
                space_id: 1,
                folder_id: Some(10),
                title: "In folder".to_string(),
                created_at: 0,
                participants: String::new(),
                participant_count: 1,
                raw_notes: String::new(),
                enhanced_notes: String::new(),
                template_id: String::new(),
                restricted_speaker_ids: Vec::new(),
                expected_speakers: None,
                speaker_names: Vec::new(),
                first_transcript_text: String::new(),
            },
            MeetingRecord {
                id: 2,
                space_id: 2,
                folder_id: None,
                title: "In space".to_string(),
                created_at: 0,
                participants: String::new(),
                participant_count: 1,
                raw_notes: String::new(),
                enhanced_notes: String::new(),
                template_id: String::new(),
                restricted_speaker_ids: Vec::new(),
                expected_speakers: None,
                speaker_names: Vec::new(),
                first_transcript_text: String::new(),
            },
            MeetingRecord {
                id: 3,
                space_id: 1,
                folder_id: Some(999),
                title: "Missing folder falls back to space".to_string(),
                created_at: 0,
                participants: String::new(),
                participant_count: 1,
                raw_notes: String::new(),
                enhanced_notes: String::new(),
                template_id: String::new(),
                restricted_speaker_ids: Vec::new(),
                expected_speakers: None,
                speaker_names: Vec::new(),
                first_transcript_text: String::new(),
            },
            MeetingRecord {
                id: 4,
                space_id: 999,
                folder_id: None,
                title: "Missing space".to_string(),
                created_at: 0,
                participants: String::new(),
                participant_count: 1,
                raw_notes: String::new(),
                enhanced_notes: String::new(),
                template_id: String::new(),
                restricted_speaker_ids: Vec::new(),
                expected_speakers: None,
                speaker_names: Vec::new(),
                first_transcript_text: String::new(),
            },
        ];

        let (folder_badges, space_badges) = build_home_badge_maps(&t, &folders, &spaces);
        for m in &meetings {
            let expected = if let Some(fl) = m
                .folder_id
                .and_then(|fid| folders.iter().find(|f| f.id == fid))
            {
                Some((icon_by_name(&fl.icon), t.tag_color(fl.color).fg))
            } else if let Some(sp) = spaces.iter().find(|s| s.id == m.space_id) {
                Some((icon_by_name(&sp.icon), t.tag_color(sp.color).fg))
            } else {
                None
            };
            let actual = resolve_home_note_badge(m, &folder_badges, &space_badges);
            assert_eq!(actual, expected, "badge mismatch for meeting {}", m.id);
        }
    }

    fn sample_meeting(id: i64, created_at: i64, raw_notes: &str) -> MeetingRecord {
        MeetingRecord {
            id,
            space_id: 1,
            folder_id: None,
            title: format!("Meeting {id}"),
            created_at,
            participants: String::new(),
            participant_count: 1,
            raw_notes: raw_notes.to_string(),
            enhanced_notes: String::new(),
            template_id: String::new(),
            restricted_speaker_ids: Vec::new(),
            expected_speakers: None,
            speaker_names: Vec::new(),
            first_transcript_text: String::new(),
        }
    }

    #[test]
    fn collection_display_cache_warm_hits_and_selective_invalidation() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let today_ts = Local
            .with_ymd_and_hms(2026, 6, 15, 10, 30, 0)
            .single()
            .unwrap()
            .timestamp();
        let yesterday_ts = Local
            .with_ymd_and_hms(2026, 6, 14, 15, 0, 0)
            .single()
            .unwrap()
            .timestamp();

        let mut meetings = vec![
            sample_meeting(1, today_ts, "- [ ] **Ship** virtualization"),
            sample_meeting(2, today_ts - 600, ""),
            sample_meeting(3, yesterday_ts, "# Standup notes"),
        ];
        let mut cache = CollectionDisplayCache::new();

        // Cold build: computes 3 entries and 1 layout.
        {
            let refs: Vec<&MeetingRecord> = meetings.iter().collect();
            cache.ensure_fresh(CollectionCacheKey::Home, &refs, 1, today);
        }
        assert_eq!(cache.layout_rebuilds, 1);
        assert_eq!(cache.entry_recomputes, 3);
        assert_eq!(cache.entry(1).unwrap().date_bucket, "Today");
        assert_eq!(cache.entry(1).unwrap().subtitle, "Ship virtualization");
        assert_eq!(cache.entry(2).unwrap().subtitle, "");
        assert_eq!(cache.entry(3).unwrap().date_bucket, "Yesterday");
        assert_eq!(cache.entry(3).unwrap().subtitle, "Standup notes");
        // 2 bucket headers ("Today", "Yesterday") + 3 meetings = 5 rows.
        assert_eq!(cache.rows.len(), 5);

        // Warm hit on repeated frames (hover/scroll): zero layout or entry recomputes.
        {
            let refs: Vec<&MeetingRecord> = meetings.iter().collect();
            cache.ensure_fresh(CollectionCacheKey::Home, &refs, 1, today);
            cache.ensure_fresh(CollectionCacheKey::Home, &refs, 1, today);
        }
        assert_eq!(cache.layout_rebuilds, 1);
        assert_eq!(cache.entry_recomputes, 3);

        // Switching to a folder subset with unchanged meetings_rev reuses cached display entries.
        {
            let refs: Vec<&MeetingRecord> = vec![&meetings[0], &meetings[2]];
            cache.ensure_fresh(CollectionCacheKey::Folder(42), &refs, 1, today);
        }
        assert_eq!(cache.layout_rebuilds, 2);
        assert_eq!(cache.entry_recomputes, 3);

        // Mutating 1 meeting and bumping meetings_rev recomputes ONLY the changed meeting.
        meetings[1].raw_notes = "Updated agenda".to_string();
        {
            let refs: Vec<&MeetingRecord> = meetings.iter().collect();
            cache.ensure_fresh(CollectionCacheKey::Home, &refs, 2, today);
        }
        assert_eq!(cache.layout_rebuilds, 3);
        assert_eq!(cache.entry_recomputes, 4);
        assert_eq!(cache.entry(2).unwrap().subtitle, "Updated agenda");

        // Midnight rollover invalidates date buckets and recomputes all visible entries.
        let tomorrow = NaiveDate::from_ymd_opt(2026, 6, 16).unwrap();
        {
            let refs: Vec<&MeetingRecord> = meetings.iter().collect();
            cache.ensure_fresh(CollectionCacheKey::Home, &refs, 2, tomorrow);
        }
        assert_eq!(cache.layout_rebuilds, 4);
        assert_eq!(cache.entry_recomputes, 7);
        assert_eq!(cache.entry(1).unwrap().date_bucket, "Yesterday");
    }

    #[test]
    fn collection_virtualization_bounds_and_spacers() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let base_ts = Local
            .with_ymd_and_hms(2026, 6, 15, 12, 0, 0)
            .single()
            .unwrap()
            .timestamp();

        // Empty list returns empty range and zero spacers.
        let (empty_range, empty_top, empty_bottom) =
            visible_collection_range(&[], 0.0, 0.0, 0.0, 700.0, 450.0);
        assert_eq!(empty_range, 0..0);
        assert_eq!(empty_top, 0.0);
        assert_eq!(empty_bottom, 0.0);

        // 1,000 meetings spanning multiple weeks.
        let meetings: Vec<MeetingRecord> = (0..1000)
            .map(|i| {
                let day_offset = (i / 10) as i64 * 86_400;
                sample_meeting(
                    i as i64 + 1,
                    base_ts - day_offset,
                    if i % 3 == 0 { "" } else { "Note snippet" },
                )
            })
            .collect();
        let refs: Vec<&MeetingRecord> = meetings.iter().collect();
        let mut cache = CollectionDisplayCache::new();
        cache.ensure_fresh(CollectionCacheKey::Home, &refs, 1, today);
        assert!(cache.rows.len() > 1000);

        // Top of page: starts at 0, only a small slice of the 1,000+ rows is materialized.
        let (top_range, top_sp, bot_sp) =
            visible_collection_range(&cache.rows, cache.total_list_h, 0.0, 220.0, 700.0, 450.0);
        assert_eq!(top_range.start, 0);
        assert!(top_range.len() < 60, "expected virtualized slice, got {}", top_range.len());
        assert_eq!(top_sp, 0.0);
        assert!(bot_sp > 0.0);

        // Mid-list scroll accounting for a 220 rem Home header offset.
        let mid_scroll = cache.total_list_h * 0.5 + 220.0;
        let (mid_range, mid_top, mid_bot) = visible_collection_range(
            &cache.rows,
            cache.total_list_h,
            mid_scroll,
            220.0,
            700.0,
            450.0,
        );
        assert!(mid_range.start > 0);
        assert!(mid_range.end < cache.rows.len());
        assert!(mid_range.len() < 60, "expected virtualized slice, got {}", mid_range.len());
        assert!(mid_top > 0.0);
        assert!(mid_bot > 0.0);

        // Spacer + rendered span invariant:
        // top_spacer + gap + (last_end - first_top) + gap + bottom_spacer == total_list_h
        let first_top = cache.rows[mid_range.start].top_rem;
        let last_row = &cache.rows[mid_range.end - 1];
        let rendered_span = (last_row.top_rem + last_row.height_rem) - first_top;
        let reconstructed =
            mid_top + COLLECTION_ROW_GAP_REM + rendered_span + COLLECTION_ROW_GAP_REM + mid_bot;
        assert!(
            (reconstructed - cache.total_list_h).abs() < 1e-2,
            "reconstructed={reconstructed}, total={}",
            cache.total_list_h
        );

        // Bottom of list: reaches last row with zero bottom spacer.
        let (end_range, end_top, end_bot) = visible_collection_range(
            &cache.rows,
            cache.total_list_h,
            cache.total_list_h + 220.0,
            220.0,
            700.0,
            450.0,
        );
        assert_eq!(end_range.end, cache.rows.len());
        assert!(end_top > 0.0);
        assert_eq!(end_bot, 0.0);

        // Scroll far beyond total_list_h (e.g. stale offset after deletion) never panics.
        let (past_range, past_top, past_bot) = visible_collection_range(
            &cache.rows,
            cache.total_list_h,
            cache.total_list_h + 10_000.0,
            0.0,
            700.0,
            450.0,
        );
        assert_eq!(past_range.start, cache.rows.len());
        assert_eq!(past_range.end, cache.rows.len());
        assert_eq!(past_top, cache.total_list_h);
        assert_eq!(past_bot, 0.0);
    }
}
