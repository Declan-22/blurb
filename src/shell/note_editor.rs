//! Live Granola/Notion-style block editor for meeting rough notes.
//! Supports `# ` headings (with faint `#` gutter marker), `- ` bullets,
//! `[] ` Peeklet-styled interactive checkboxes, plain paragraphs,
//! keyboard + mouse drag text highlighting, and copy/cut/paste.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Font, FontFeatures, FontStyle, FontWeight, HighlightStyle, Hsla,
    MouseButton, ScrollHandle, ShapedLine, StyledText, TextRun, WeakEntity, Window, canvas,
    deferred, div, fill, point, prelude::*, px, rgba, size as gpui_size, svg,
};

use super::ClickableControl;
use super::dropdown::{ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::root::RootView;
use super::smooth_scroll::{SmoothScrollId, smooth_scroll_wrapper};
use crate::events::{
    EventSchedule, format_checklist_markdown, format_event_markdown, parse_event_line,
    strip_trailing_schedule,
};
use crate::icons::{
    ICON_SLASH_BULLET, ICON_SLASH_CHECKLIST, ICON_SLASH_HEADING, ICON_SPEAKERS,
    speaker_icon_by_name,
};
use crate::persist::SpeakerProfileRecord;
use crate::theme::{FONT_MONO, FONT_UI, Theme, WEIGHT_MEDIUM, lerp_rgb, rem, with_alpha};

const EVENT_CALENDAR_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M16 2v4M8 2v4m5-2h-2C7.229 4 5.343 4 4.172 5.172S3 8.229 3 12v2c0 3.771 0 5.657 1.172 6.828S7.229 22 11 22h2c3.771 0 5.657 0 6.828-1.172S21 17.771 21 14v-2c0-3.771 0-5.657-1.172-6.828S16.771 4 13 4M3 10h18" />
</svg>"#;

const BULLET_FILLED_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<circle cx="12" cy="12" r="8.5" fill="currentColor" />
</svg>"#;

const BULLET_RING_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" stroke-width="3.2" />
</svg>"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashCommand {
    Heading,
    Heading2,
    BulletList,
    Checkbox,
    Event,
    Speaker,
}

impl SlashCommand {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Heading => "Heading 1",
            Self::Heading2 => "Heading 2",
            Self::BulletList => "Bullet List",
            Self::Checkbox => "Checkbox",
            Self::Event => "Event",
            Self::Speaker => "Speaker",
        }
    }

    pub fn icon(&self) -> &'static [u8] {
        match self {
            Self::Heading | Self::Heading2 => ICON_SLASH_HEADING,
            Self::BulletList => ICON_SLASH_BULLET,
            Self::Checkbox => ICON_SLASH_CHECKLIST,
            Self::Event => EVENT_CALENDAR_SVG,
            Self::Speaker => ICON_SPEAKERS,
        }
    }

    pub fn filtered(query: &str) -> Vec<SlashCommand> {
        let q = query.trim().to_ascii_lowercase();
        let all = [
            Self::Heading,
            Self::Heading2,
            Self::BulletList,
            Self::Checkbox,
            Self::Event,
            Self::Speaker,
        ];
        if q.is_empty() {
            return all.to_vec();
        }
        all.into_iter()
            .filter(|cmd| {
                cmd.label().to_ascii_lowercase().contains(&q)
                    || (*cmd == Self::Heading && q == "h1")
                    || (*cmd == Self::Heading2 && q == "h2")
                    || (*cmd == Self::Event && (q.starts_with("cal") || q.starts_with("date")))
                    || (*cmd == Self::Speaker
                        && (q.starts_with("sp") || q.starts_with("person") || q.starts_with('@')))
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct SlashMenuState {
    pub block_idx: usize,
    pub slash_col: usize,
    pub selected: usize,
}

#[derive(Clone, Debug)]
pub struct SpeakerPickerState {
    pub block_idx: usize,
    pub col: usize,
    pub selected: usize,
    pub scroll_handle: ScrollHandle,
}

/// Shape a single line of text with GPUI's text system for pixel-accurate hit-testing
/// (`closest_index_for_x`) — lifted directly from Peeklet's `shape_row`.
pub fn shape_text_line(
    window: &mut Window,
    text: &str,
    color: Hsla,
    size: f32,
    weight: FontWeight,
    font_family: &'static str,
) -> ShapedLine {
    let font = Font {
        family: font_family.into(),
        features: FontFeatures::default(),
        fallbacks: None,
        weight,
        style: FontStyle::Normal,
    };
    let run = TextRun {
        len: text.len(),
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.to_string().into(), px(size), &[run], None)
}

/// Convert a local `(local_x, local_y)` coordinate inside a wrapped block into the exact
/// character column using GPUI's native `WrappedLine` layout.
pub fn col_for_pos_in_block(
    window: &mut Window,
    text: &str,
    heading_level: u8,
    local_x: f32,
    local_y: f32,
    wrap_width: f32,
) -> usize {
    if text.is_empty() {
        return 0;
    }
    let scale = window.rem_size().as_f32() / 16.0;
    let (base_size, base_line_h, weight) = match heading_level {
        1 => (17.5, 26.0, FontWeight::BOLD),
        2 => (15.0, 23.0, FontWeight::SEMIBOLD),
        _ => (14.5, 22.0, FontWeight::NORMAL),
    };
    let size = base_size * scale;
    let line_h = base_line_h * scale;
    let font = Font {
        family: FONT_UI.into(),
        features: FontFeatures::default(),
        fallbacks: None,
        weight,
        style: FontStyle::Normal,
    };
    let run = TextRun {
        len: text.len(),
        font,
        color: rgba(0xffffffff).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let wrap_opt = if wrap_width > 10.0 {
        Some(px(wrap_width))
    } else {
        None
    };
    let byte_idx = if let Ok(lines) =
        window
            .text_system()
            .shape_text(text.to_string().into(), px(size), &[run], wrap_opt, None)
    {
        if let Some(wrapped) = lines.first() {
            match wrapped.closest_index_for_position(
                point(px(local_x.max(0.0)), px(local_y.max(0.0))),
                px(line_h),
            ) {
                Ok(i) | Err(i) => i.min(text.len()),
            }
        } else {
            0
        }
    } else {
        let shaped = shape_text_line(window, text, rgba(0xffffffff).into(), size, weight, FONT_UI);
        shaped.closest_index_for_x(px(local_x.max(0.0))).min(text.len())
    };
    text[..byte_idx].chars().count()
}

const TODO_CHECK_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="6 6.5 12 12"><path fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" d="M8 13.75s1.6.912 2.4 2.25c0 0 2.4-5.25 5.6-7"/></svg>"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading,
    Heading2,
    Bullet,
    Checklist { checked: bool },
    Event { checked: Option<bool> },
}

impl BlockKind {
    pub fn heading_level(&self) -> u8 {
        match self {
            Self::Heading => 1,
            Self::Heading2 => 2,
            _ => 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NoteBlock {
    pub kind: BlockKind,
    pub indent: u8,
    pub text: String,
    /// Optional text typed AFTER `@[date]` on the same line of an `Event` block
    /// (kept separate from `text` so it is never treated as part of the event title).
    pub trailing_text: String,
    /// Byte ranges within `text` rendered in bold (populated for enhanced notes).
    pub bold_ranges: Vec<std::ops::Range<usize>>,
    /// Optional event date / time / range attached to `Event` blocks.
    pub schedule: Option<EventSchedule>,
}

/// Strip matched `**bold**` markers from `raw`, returning `(plain_text, bold_byte_ranges)`.
fn parse_inline_bold(raw: &str) -> (String, Vec<std::ops::Range<usize>>) {
    let mut out = String::with_capacity(raw.len());
    let mut ranges = Vec::new();
    let mut rest = raw;
    while let Some(start) = rest.find("**") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find("**") {
            let bold_start = out.len();
            out.push_str(&after_open[..end]);
            let bold_end = out.len();
            if bold_end > bold_start {
                ranges.push(bold_start..bold_end);
            }
            rest = &after_open[end + 2..];
        } else {
            // Unclosed `**` (e.g., mid-streaming) — render remaining text cleanly without `**`
            let bold_start = out.len();
            out.push_str(after_open);
            let bold_end = out.len();
            if bold_end > bold_start {
                ranges.push(bold_start..bold_end);
            }
            rest = "";
        }
    }
    out.push_str(rest);
    (out, ranges)
}

#[derive(Clone, Debug)]
pub struct NoteDoc {
    pub blocks: Vec<NoteBlock>,
    pub cursor_block: usize,
    pub cursor_col: usize,
    /// Selection anchor `(block_idx, char_col)` when text is highlighted.
    pub anchor: Option<(usize, usize)>,
}

impl NoteDoc {
    pub fn from_markdown(src: &str) -> Self {
        let has_h1 = src.lines().any(|l| l.trim_start().starts_with("# "));
        let mut blocks = Vec::new();
        for line in src.lines() {
            let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
            let indent = ((leading_spaces / 2).min(6)) as u8;
            let trimmed = &line[leading_spaces..];
            let hash_count = trimmed.bytes().take_while(|&b| b == b'#').count();
            if hash_count >= 1
                && hash_count <= 6
                && trimmed.as_bytes().get(hash_count) == Some(&b' ')
            {
                let is_primary_heading = if has_h1 {
                    hash_count == 1
                } else {
                    hash_count <= 2
                };
                blocks.push(NoteBlock {
                    kind: if is_primary_heading {
                        BlockKind::Heading
                    } else {
                        BlockKind::Heading2
                    },
                    indent: 0,
                    text: trimmed[hash_count + 1..]
                        .trim_start_matches('#')
                        .trim_start()
                        .to_string(),
                    trailing_text: String::new(),
                    bold_ranges: Vec::new(),
                    schedule: None,
                });
            } else if let Some(rest) = trimmed
                .strip_prefix("@event ")
                .or_else(|| trimmed.strip_prefix("- @event "))
            {
                let (ev_checked, title, schedule, trailing_text) = parse_event_line(rest);
                blocks.push(NoteBlock {
                    kind: BlockKind::Event {
                        checked: ev_checked,
                    },
                    indent,
                    text: title,
                    trailing_text,
                    bold_ranges: Vec::new(),
                    schedule,
                });
            } else if let Some(rest) = trimmed
                .strip_prefix("- [x] ")
                .or_else(|| trimmed.strip_prefix("- [X] "))
                .or_else(|| trimmed.strip_prefix("[x] "))
                .or_else(|| trimmed.strip_prefix("[X] "))
            {
                let (text, schedule) = strip_trailing_schedule(rest);
                blocks.push(NoteBlock {
                    kind: BlockKind::Checklist { checked: true },
                    indent,
                    text,
                    trailing_text: String::new(),
                    bold_ranges: Vec::new(),
                    schedule,
                });
            } else if let Some(rest) = trimmed
                .strip_prefix("- [ ] ")
                .or_else(|| trimmed.strip_prefix("[ ] "))
            {
                let (text, schedule) = strip_trailing_schedule(rest);
                blocks.push(NoteBlock {
                    kind: BlockKind::Checklist { checked: false },
                    indent,
                    text,
                    trailing_text: String::new(),
                    bold_ranges: Vec::new(),
                    schedule,
                });
            } else if let Some(rest) = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
            {
                blocks.push(NoteBlock {
                    kind: BlockKind::Bullet,
                    indent,
                    text: rest.to_string(),
                    trailing_text: String::new(),
                    bold_ranges: Vec::new(),
                    schedule: None,
                });
            } else {
                blocks.push(NoteBlock {
                    kind: BlockKind::Paragraph,
                    indent: 0,
                    text: line.to_string(),
                    trailing_text: String::new(),
                    bold_ranges: Vec::new(),
                    schedule: None,
                });
            }
        }
        if blocks.is_empty() {
            blocks.push(NoteBlock {
                kind: BlockKind::Paragraph,
                indent: 0,
                text: String::new(),
                trailing_text: String::new(),
                bold_ranges: Vec::new(),
                schedule: None,
            });
        }
        let last = blocks.len() - 1;
        let col = blocks[last].text.chars().count();
        Self {
            blocks,
            cursor_block: last,
            cursor_col: col,
            anchor: None,
        }
    }

    /// Parse read-only enhanced Markdown, converting `**bold**` markers into styled spans
    /// so text selection, `Ctrl+C`, and hover grounding align with rendered glyphs.
    pub fn from_enhanced_markdown(src: &str) -> Self {
        let mut doc = Self::from_markdown(src);
        for b in &mut doc.blocks {
            if b.text.contains("**") {
                let (plain, ranges) = parse_inline_bold(&b.text);
                b.text = plain;
                b.bold_ranges = ranges;
            }
        }
        if let Some(last) = doc.blocks.last() {
            doc.cursor_col = last.text.chars().count();
        }
        doc
    }

    pub fn to_markdown(&self) -> String {
        self.blocks
            .iter()
            .map(|b| {
                let pad = "  ".repeat(b.indent as usize);
                match b.kind {
                    BlockKind::Paragraph => b.text.clone(),
                    BlockKind::Heading => format!("# {}", b.text),
                    BlockKind::Heading2 => format!("## {}", b.text),
                    BlockKind::Bullet => format!("{pad}- {}", b.text),
                    BlockKind::Checklist { checked } => {
                        format_checklist_markdown(&pad, checked, &b.text, b.schedule.as_ref())
                    }
                    BlockKind::Event { checked } => {
                        format!(
                            "{pad}{}",
                            format_event_markdown(
                                checked,
                                &b.text,
                                b.schedule.as_ref(),
                                &b.trailing_text,
                            )
                        )
                    }
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[allow(dead_code)]
    pub fn anchor_headers(&self) -> Vec<String> {
        self.blocks
            .iter()
            .filter(|b| b.kind.heading_level() > 0 && !b.text.trim().is_empty())
            .map(|b| b.text.trim().to_string())
            .collect()
    }

    fn byte_index_at(s: &str, char_idx: usize) -> usize {
        s.char_indices()
            .nth(char_idx)
            .map(|(i, _)| i)
            .unwrap_or(s.len())
    }

    pub fn selection_range(&self) -> Option<((usize, usize), (usize, usize))> {
        let a = self.anchor?;
        let c = (self.cursor_block, self.cursor_col);
        if a == c {
            return None;
        }
        if a < c { Some((a, c)) } else { Some((c, a)) }
    }

    pub fn block_selection_cols(&self, block_idx: usize) -> Option<(usize, usize)> {
        let ((sb, sc), (eb, ec)) = self.selection_range()?;
        if block_idx < sb || block_idx > eb {
            return None;
        }
        let len = self.blocks.get(block_idx)?.text.chars().count();
        let start = if block_idx == sb { sc.min(len) } else { 0 };
        let end = if block_idx == eb { ec.min(len) } else { len };
        if start == end && sb == eb {
            None
        } else {
            Some((start, end))
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let ((sb, sc), (eb, ec)) = self.selection_range()?;
        let format_event_suffix = |b: &NoteBlock| -> String {
            if !matches!(b.kind, BlockKind::Event { .. }) {
                return String::new();
            }
            let mut s = String::new();
            if let Some(sched) = b.schedule.as_ref() {
                let today = chrono::Local::now().date_naive();
                s.push_str(" @");
                s.push_str(&sched.format_chip(today));
            }
            if !b.trailing_text.is_empty() {
                s.push(' ');
                s.push_str(&b.trailing_text);
            }
            s
        };
        if sb == eb {
            let b = self.blocks.get(sb)?;
            let char_len = b.text.chars().count();
            let s = Self::byte_index_at(&b.text, sc);
            let e = Self::byte_index_at(&b.text, ec);
            let mut out = b.text[s..e].to_string();
            if ec >= char_len {
                out.push_str(&format_event_suffix(b));
            }
            return Some(out);
        }
        let mut parts = Vec::new();
        for idx in sb..=eb {
            let Some(b) = self.blocks.get(idx) else {
                continue;
            };
            if idx == sb {
                let s = Self::byte_index_at(&b.text, sc);
                let mut part = b.text[s..].to_string();
                part.push_str(&format_event_suffix(b));
                parts.push(part);
            } else if idx == eb {
                let char_len = b.text.chars().count();
                let e = Self::byte_index_at(&b.text, ec);
                let mut part = b.text[..e].to_string();
                if ec >= char_len {
                    part.push_str(&format_event_suffix(b));
                }
                parts.push(part);
            } else {
                let mut part = b.text.clone();
                part.push_str(&format_event_suffix(b));
                parts.push(part);
            }
        }
        Some(parts.join("\n"))
    }

    pub fn delete_selection(&mut self) -> bool {
        let Some(((sb, sc), (eb, ec))) = self.selection_range() else {
            self.anchor = None;
            return false;
        };
        if sb == eb {
            let b = &mut self.blocks[sb];
            let s = Self::byte_index_at(&b.text, sc);
            let e = Self::byte_index_at(&b.text, ec);
            b.text.drain(s..e);
        } else {
            let tail = {
                let b_end = &self.blocks[eb];
                let e = Self::byte_index_at(&b_end.text, ec);
                b_end.text[e..].to_string()
            };
            let s = Self::byte_index_at(&self.blocks[sb].text, sc);
            self.blocks[sb].text.truncate(s);
            self.blocks[sb].text.push_str(&tail);
            self.blocks.drain((sb + 1)..=eb);
        }
        self.cursor_block = sb;
        self.cursor_col = sc;
        self.anchor = None;
        true
    }

    pub fn select_all(&mut self) {
        if self.blocks.is_empty() {
            return;
        }
        let last = self.blocks.len() - 1;
        let last_col = self.blocks[last].text.chars().count();
        self.anchor = Some((0, 0));
        self.cursor_block = last;
        self.cursor_col = last_col;
    }

    pub fn select_block(&mut self, idx: usize) {
        if let Some(b) = self.blocks.get(idx) {
            self.anchor = Some((idx, 0));
            self.cursor_block = idx;
            self.cursor_col = b.text.chars().count();
        }
    }

    pub fn set_cursor(&mut self, idx: usize, col: usize, extend: bool) {
        if idx < self.blocks.len() {
            let clamped = col.min(self.blocks[idx].text.chars().count());
            if extend {
                if self.anchor.is_none() {
                    self.anchor = Some((self.cursor_block, self.cursor_col));
                }
            } else {
                self.anchor = None;
            }
            self.cursor_block = idx;
            self.cursor_col = clamped;
        }
    }

    pub fn apply_slash_command(
        &mut self,
        block_idx: usize,
        slash_col: usize,
        cmd: SlashCommand,
    ) -> bool {
        let Some(b) = self.blocks.get_mut(block_idx) else {
            return false;
        };
        let char_len = b.text.chars().count();
        let start_col = slash_col.min(char_len);
        let end_col = self.cursor_col.min(char_len).max(start_col);
        let s_byte = Self::byte_index_at(&b.text, start_col);
        let e_byte = Self::byte_index_at(&b.text, end_col);
        b.text.drain(s_byte..e_byte);
        match cmd {
            SlashCommand::Heading => b.kind = BlockKind::Heading,
            SlashCommand::Heading2 => b.kind = BlockKind::Heading2,
            SlashCommand::BulletList => b.kind = BlockKind::Bullet,
            SlashCommand::Checkbox => b.kind = BlockKind::Checklist { checked: false },
            SlashCommand::Event => {
                if b.schedule.is_none() {
                    b.schedule = Some(EventSchedule::on_date(chrono::Local::now().date_naive()));
                }
                b.kind = BlockKind::Event { checked: None };
            }
            SlashCommand::Speaker => {}
        }
        self.cursor_block = block_idx;
        self.cursor_col = start_col;
        self.anchor = None;
        true
    }

    pub fn slash_query(&self, block_idx: usize, slash_col: usize) -> Option<String> {
        let b = self.blocks.get(block_idx)?;
        if self.cursor_block != block_idx || self.cursor_col <= slash_col {
            return None;
        }
        let s_byte = Self::byte_index_at(&b.text, slash_col);
        let e_byte = Self::byte_index_at(&b.text, self.cursor_col);
        let slice = b.text.get(s_byte..e_byte)?;
        let rest = slice.strip_prefix('/')?;
        if rest.contains(' ') {
            return None;
        }
        Some(rest.to_string())
    }

    pub fn toggle_checkbox(&mut self, idx: usize) -> bool {
        if let Some(b) = self.blocks.get_mut(idx) {
            match &mut b.kind {
                BlockKind::Checklist { checked } => {
                    *checked = !*checked;
                    return true;
                }
                BlockKind::Event {
                    checked: Some(checked),
                } => {
                    *checked = !*checked;
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    pub fn insert_str(&mut self, s: &str) -> bool {
        if self.blocks.is_empty() {
            self.blocks.push(NoteBlock {
                kind: BlockKind::Paragraph,
                indent: 0,
                text: String::new(),
                trailing_text: String::new(),
                bold_ranges: Vec::new(),
                schedule: None,
            });
            self.cursor_block = 0;
            self.cursor_col = 0;
        }
        self.delete_selection();

        // Multi-line paste support
        if s.contains('\n') {
            let mut lines = s.split('\n');
            if let Some(first) = lines.next() {
                let clean = first.trim_end_matches('\r');
                let b = &mut self.blocks[self.cursor_block];
                let byte_idx = Self::byte_index_at(&b.text, self.cursor_col);
                b.text.insert_str(byte_idx, clean);
                self.cursor_col += clean.chars().count();
            }
            for line in lines {
                self.enter();
                let clean = line.trim_end_matches('\r');
                let b = &mut self.blocks[self.cursor_block];
                let byte_idx = Self::byte_index_at(&b.text, self.cursor_col);
                b.text.insert_str(byte_idx, clean);
                self.cursor_col += clean.chars().count();
            }
            return true;
        }

        let b = &mut self.blocks[self.cursor_block];
        let byte_idx = Self::byte_index_at(&b.text, self.cursor_col);

        if s == " " && b.kind == BlockKind::Paragraph {
            let prefix = &b.text[..byte_idx];
            if prefix == "#" {
                b.text.drain(..byte_idx);
                b.kind = BlockKind::Heading;
                self.cursor_col = 0;
                return true;
            } else if prefix == "##" {
                b.text.drain(..byte_idx);
                b.kind = BlockKind::Heading2;
                self.cursor_col = 0;
                return true;
            } else if prefix == "-" || prefix == "*" {
                b.text.drain(..byte_idx);
                b.kind = BlockKind::Bullet;
                self.cursor_col = 0;
                return true;
            } else if prefix == "[]" || prefix == "[ ]" {
                b.text.drain(..byte_idx);
                b.kind = BlockKind::Checklist { checked: false };
                self.cursor_col = 0;
                return true;
            } else if prefix == "@event" {
                b.text.drain(..byte_idx);
                b.kind = BlockKind::Event { checked: None };
                if b.schedule.is_none() {
                    b.schedule = Some(EventSchedule::on_date(chrono::Local::now().date_naive()));
                }
                self.cursor_col = 0;
                return true;
            }
        }

        b.text.insert_str(byte_idx, s);
        self.cursor_col += s.chars().count();
        true
    }

    pub fn indent_current(&mut self, outdent: bool) -> bool {
        let Some(b) = self.blocks.get_mut(self.cursor_block) else {
            return false;
        };
        if !matches!(b.kind, BlockKind::Bullet | BlockKind::Checklist { .. }) {
            return false;
        }
        if outdent {
            if b.indent > 0 {
                b.indent -= 1;
                return true;
            }
            false
        } else if b.indent < 6 {
            b.indent += 1;
            true
        } else {
            false
        }
    }

    pub fn enter(&mut self) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        self.delete_selection();
        let cur = &mut self.blocks[self.cursor_block];
        if cur.text.is_empty() && cur.kind != BlockKind::Paragraph {
            if cur.indent > 0 {
                cur.indent -= 1;
            } else {
                cur.kind = BlockKind::Paragraph;
            }
            return true;
        }

        let byte_idx = Self::byte_index_at(&cur.text, self.cursor_col);
        let tail = cur.text.split_off(byte_idx);
        let next_indent = match cur.kind {
            BlockKind::Bullet | BlockKind::Checklist { .. } => cur.indent,
            BlockKind::Heading
            | BlockKind::Heading2
            | BlockKind::Paragraph
            | BlockKind::Event { .. } => 0,
        };
        let next_kind = match cur.kind {
            BlockKind::Bullet => BlockKind::Bullet,
            BlockKind::Checklist { .. } => BlockKind::Checklist { checked: false },
            BlockKind::Heading
            | BlockKind::Heading2
            | BlockKind::Paragraph
            | BlockKind::Event { .. } => BlockKind::Paragraph,
        };
        self.cursor_block += 1;
        self.cursor_col = 0;
        self.blocks.insert(
            self.cursor_block,
            NoteBlock {
                kind: next_kind,
                indent: next_indent,
                text: tail,
                trailing_text: String::new(),
                bold_ranges: Vec::new(),
                schedule: None,
            },
        );
        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        if self.delete_selection() {
            return true;
        }
        if self.cursor_col > 0 {
            let b = &mut self.blocks[self.cursor_block];
            let end = Self::byte_index_at(&b.text, self.cursor_col);
            let start = Self::byte_index_at(&b.text, self.cursor_col - 1);
            b.text.drain(start..end);
            self.cursor_col -= 1;
            return true;
        }
        if self.blocks[self.cursor_block].indent > 0 {
            self.blocks[self.cursor_block].indent -= 1;
            return true;
        }
        if self.blocks[self.cursor_block].kind != BlockKind::Paragraph {
            self.blocks[self.cursor_block].kind = BlockKind::Paragraph;
            return true;
        }
        if self.cursor_block > 0 {
            let removed = self.blocks.remove(self.cursor_block);
            self.cursor_block -= 1;
            let prev_len = self.blocks[self.cursor_block].text.chars().count();
            self.blocks[self.cursor_block].text.push_str(&removed.text);
            self.cursor_col = prev_len;
            return true;
        }
        false
    }

    fn prepare_move(&mut self, extend: bool) {
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some((self.cursor_block, self.cursor_col));
            }
        } else {
            self.anchor = None;
        }
    }

    pub fn move_left(&mut self, extend: bool) {
        if !extend {
            if let Some((start, _)) = self.selection_range() {
                self.cursor_block = start.0;
                self.cursor_col = start.1;
                self.anchor = None;
                return;
            }
        }
        self.prepare_move(extend);
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_block > 0 {
            self.cursor_block -= 1;
            self.cursor_col = self.blocks[self.cursor_block].text.chars().count();
        }
    }

    pub fn move_right(&mut self, extend: bool) {
        if !extend {
            if let Some((_, end)) = self.selection_range() {
                self.cursor_block = end.0;
                self.cursor_col = end.1;
                self.anchor = None;
                return;
            }
        }
        self.prepare_move(extend);
        let len = self.blocks[self.cursor_block].text.chars().count();
        if self.cursor_col < len {
            self.cursor_col += 1;
        } else if self.cursor_block + 1 < self.blocks.len() {
            self.cursor_block += 1;
            self.cursor_col = 0;
        }
    }

    pub fn move_up(&mut self, extend: bool) {
        self.prepare_move(extend);
        if self.cursor_block > 0 {
            self.cursor_block -= 1;
            let len = self.blocks[self.cursor_block].text.chars().count();
            self.cursor_col = self.cursor_col.min(len);
        }
    }

    pub fn move_down(&mut self, extend: bool) {
        self.prepare_move(extend);
        if self.cursor_block + 1 < self.blocks.len() {
            self.cursor_block += 1;
            let len = self.blocks[self.cursor_block].text.chars().count();
            self.cursor_col = self.cursor_col.min(len);
        }
    }

    pub fn move_home(&mut self, extend: bool) {
        self.prepare_move(extend);
        self.cursor_col = 0;
    }

    pub fn move_end(&mut self, extend: bool) {
        self.prepare_move(extend);
        self.cursor_col = self.blocks[self.cursor_block].text.chars().count();
    }
}

pub(crate) const BLOCK_EDITOR_ROW_GAP_REM: f32 = 3.0;
pub(crate) const BLOCK_EDITOR_OVERSCAN_REM: f32 = 450.0;
pub(crate) const BLOCK_EDITOR_MIN_VIEWPORT_REM: f32 = 700.0;

pub(crate) fn block_editor_extra_margin_rem(kind: &BlockKind) -> f32 {
    match kind {
        BlockKind::Heading => 14.0,  // mt(12.) + mb(2.)
        BlockKind::Heading2 => 9.0,  // mt(8.) + mb(1.)
        BlockKind::Checklist { .. }
        | BlockKind::Event { .. }
        | BlockKind::Bullet
        | BlockKind::Paragraph => 0.0,
    }
}

/// Estimates the rendered height (in rem) of a `MyNotes` block in `render_block_editor`,
/// using the exact margins, indents, and typography metrics of `render_block_editor`.
pub(crate) fn estimate_block_editor_height_rem(b: &NoteBlock, col_w_rem: f32) -> f32 {
    let indent_px = b.indent as f32 * 20.0;
    let indent_rem = match b.kind {
        BlockKind::Checklist { .. } => 28.0 + indent_px,
        BlockKind::Event { checked } => {
            if checked.is_some() {
                26.0 + indent_px
            } else {
                indent_px
            }
        }
        BlockKind::Bullet => 25.0 + indent_px,
        BlockKind::Heading | BlockKind::Heading2 | BlockKind::Paragraph => 0.0,
    };
    let inner_w = (col_w_rem - indent_rem).max(160.0);
    let (avg_char_w, line_h) = match b.kind {
        BlockKind::Heading => (9.6, 26.0),
        BlockKind::Heading2 => (8.2, 23.0),
        _ => (7.4, 22.0),
    };
    let chars_per_line = (inner_w / avg_char_w).max(14.0);
    let eff_len = b.text.chars().count() as f32;
    let lines = (eff_len / chars_per_line).ceil().max(1.0);
    let extra = block_editor_extra_margin_rem(&b.kind);
    lines * line_h + extra
}

/// Returns the index of the first block matching `search_query` (ASCII case-insensitive)
/// in either its primary text or trailing event text.
pub(crate) fn find_first_note_search_match(doc: &NoteDoc, search_query: &str) -> Option<usize> {
    if search_query.is_empty() {
        return None;
    }
    doc.blocks.iter().position(|b| {
        !find_ascii_ci_ranges(&b.text, search_query).is_empty()
            || !find_ascii_ci_ranges(&b.trailing_text, search_query).is_empty()
    })
}

/// Computes the estimated `(top_rem, height_rem)` of `target_idx` in `render_block_editor`.
pub(crate) fn estimate_block_editor_offset_rem(
    blocks: &[NoteBlock],
    cached_heights: &HashMap<usize, f32>,
    col_w_rem: f32,
    target_idx: usize,
) -> Option<(f32, f32)> {
    if target_idx >= blocks.len() {
        return None;
    }
    let mut cum_y_rem = 0.0_f32;
    for (idx, block) in blocks.iter().enumerate() {
        let h = cached_heights
            .get(&idx)
            .copied()
            .unwrap_or_else(|| estimate_block_editor_height_rem(block, col_w_rem));
        if idx == target_idx {
            return Some((cum_y_rem, h));
        }
        cum_y_rem += h + BLOCK_EDITOR_ROW_GAP_REM;
    }
    None
}

/// Updates `heights` when the measured block height differs from `est_h_rem` by more than 0.5 rem.
/// Returns `true` if the cache entry was written.
pub(crate) fn update_block_row_height_cache(
    heights: &mut HashMap<usize, f32>,
    idx: usize,
    measured_text_h_rem: f32,
    extra_margin_rem: f32,
    est_h_rem: f32,
) -> bool {
    let actual_h = measured_text_h_rem + extra_margin_rem;
    if actual_h > 8.0 && (actual_h - est_h_rem).abs() > 0.5 {
        heights.insert(idx, actual_h);
        true
    } else {
        false
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BlockEditorVirtualSegment {
    pub spacer_before_rem: f32,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct BlockEditorVirtualPlan {
    pub segments: Vec<BlockEditorVirtualSegment>,
    pub trailing_spacer_rem: f32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub total_list_h: f32,
    pub vis_start: usize,
    pub vis_end: usize,
    pub layouts: Vec<(usize, f32, f32)>,
}

impl BlockEditorVirtualPlan {
    pub(crate) fn mounted_count(&self) -> usize {
        self.segments.iter().map(|s| s.end - s.start).sum()
    }

    pub(crate) fn contains(&self, idx: usize) -> bool {
        self.segments.iter().any(|s| idx >= s.start && idx < s.end)
    }
}

/// Computes the viewport slice `[vis_start, vis_end)` and any out-of-window pinned blocks,
/// coalesced into contiguous segments with exact top, intermediate, and bottom spacer heights.
pub(crate) fn compute_block_editor_virtual_plan(
    blocks: &[NoteBlock],
    cached_heights: &HashMap<usize, f32>,
    col_w_rem: f32,
    scroll_y_rem: f32,
    vp_h_rem: f32,
    overscan_rem: f32,
    pinned_blocks: &[usize],
) -> BlockEditorVirtualPlan {
    let row_gap_rem = BLOCK_EDITOR_ROW_GAP_REM;
    let mut cum_y_rem = 0.0_f32;
    let mut layouts: Vec<(usize, f32, f32)> = Vec::with_capacity(blocks.len());
    for (idx, block) in blocks.iter().enumerate() {
        let h = cached_heights
            .get(&idx)
            .copied()
            .unwrap_or_else(|| estimate_block_editor_height_rem(block, col_w_rem));
        layouts.push((idx, cum_y_rem, h));
        cum_y_rem += h + row_gap_rem;
    }
    let total_list_h = (cum_y_rem - row_gap_rem).max(0.0);
    let effective_vp_h = vp_h_rem.max(BLOCK_EDITOR_MIN_VIEWPORT_REM);
    let clamped_scroll_y = scroll_y_rem.max(0.0);
    let min_vis_y = (clamped_scroll_y - overscan_rem).max(0.0);
    let max_vis_y = clamped_scroll_y + effective_vp_h + overscan_rem;

    let vis_start = layouts
        .partition_point(|&(_, top, h)| top + h < min_vis_y)
        .min(layouts.len());
    let vis_end = layouts
        .partition_point(|&(_, top, _)| top <= max_vis_y)
        .max(vis_start)
        .min(layouts.len());

    // Collect non-empty runs: `[vis_start, vis_end)` plus any valid pinned singletons.
    let mut runs: Vec<(usize, usize)> = Vec::with_capacity(1 + pinned_blocks.len());
    if vis_start < vis_end {
        runs.push((vis_start, vis_end));
    }
    for &p in pinned_blocks {
        if p < blocks.len() {
            runs.push((p, p + 1));
        }
    }
    runs.sort_unstable_by_key(|&(s, e)| (s, e));

    // Coalesce overlapping or adjacent runs.
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(runs.len());
    for (s, e) in runs {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }

    let mut segments: Vec<BlockEditorVirtualSegment> = Vec::with_capacity(merged.len());
    for (seg_idx, &(start, end)) in merged.iter().enumerate() {
        let spacer_before_rem = if seg_idx == 0 {
            if start > 0 {
                (layouts[start].1 - row_gap_rem).max(0.0)
            } else {
                0.0
            }
        } else {
            let prev_end = merged[seg_idx - 1].1;
            let prev_bottom = layouts[prev_end - 1].1 + layouts[prev_end - 1].2;
            let next_top = layouts[start].1;
            (next_top - prev_bottom - 2.0 * row_gap_rem).max(0.0)
        };
        segments.push(BlockEditorVirtualSegment {
            spacer_before_rem,
            start,
            end,
        });
    }

    let trailing_spacer_rem = if let Some(last) = merged.last() {
        if last.1 < layouts.len() {
            let rendered_end_y = layouts[last.1 - 1].1 + layouts[last.1 - 1].2;
            (total_list_h - rendered_end_y - row_gap_rem).max(0.0)
        } else {
            0.0
        }
    } else {
        total_list_h
    };

    BlockEditorVirtualPlan {
        segments,
        trailing_spacer_rem,
        total_list_h,
        vis_start,
        vis_end,
        layouts,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_block_editor(
    t: &Theme,
    root: WeakEntity<RootView>,
    doc: &NoteDoc,
    speakers: &[SpeakerProfileRecord],
    is_editor_focused: bool,
    caret_visible: bool,
    fades: &HashMap<String, f32>,
    block_text_bounds: Rc<RefCell<HashMap<usize, (f32, f32, f32, f32)>>>,
    block_row_heights: Rc<RefCell<HashMap<usize, f32>>>,
    scroll_handle: &ScrollHandle,
    col_w_rem: f32,
    slash_menu: Option<&SlashMenuState>,
    speaker_picker: Option<&SpeakerPickerState>,
    search_query: &str,
    trailing_event_block: Option<usize>,
    window: &Window,
) -> AnyElement {
    let t_copy = *t;
    let scale = (window.rem_size().as_f32() / 16.0).max(0.5);
    let vp_h_rem = (scroll_handle.bounds().size.height.as_f32() / scale)
        .max(BLOCK_EDITOR_MIN_VIEWPORT_REM);
    let scroll_y_rem = (-scroll_handle.offset().y.as_f32() / scale).max(0.0);

    let mut pinned_blocks: Vec<usize> = Vec::with_capacity(5);
    if is_editor_focused && doc.cursor_block < doc.blocks.len() {
        pinned_blocks.push(doc.cursor_block);
    }
    if let Some(sm) = slash_menu {
        if sm.block_idx < doc.blocks.len() {
            pinned_blocks.push(sm.block_idx);
        }
    }
    if let Some(sp) = speaker_picker {
        if sp.block_idx < doc.blocks.len() {
            pinned_blocks.push(sp.block_idx);
        }
    }
    if let Some(tb) = trailing_event_block {
        if tb < doc.blocks.len() {
            pinned_blocks.push(tb);
        }
    }

    let plan = {
        let heights_map = block_row_heights.borrow();
        let initial = compute_block_editor_virtual_plan(
            &doc.blocks,
            &heights_map,
            col_w_rem,
            scroll_y_rem,
            vp_h_rem,
            BLOCK_EDITOR_OVERSCAN_REM,
            &pinned_blocks,
        );
        if !search_query.is_empty() {
            let has_visible_match = (initial.vis_start..initial.vis_end).any(|i| {
                let b = &doc.blocks[i];
                !find_ascii_ci_ranges(&b.text, search_query).is_empty()
                    || !find_ascii_ci_ranges(&b.trailing_text, search_query).is_empty()
            });
            if !has_visible_match {
                if let Some(first_match) = find_first_note_search_match(doc, search_query) {
                    pinned_blocks.push(first_match);
                    compute_block_editor_virtual_plan(
                        &doc.blocks,
                        &heights_map,
                        col_w_rem,
                        scroll_y_rem,
                        vp_h_rem,
                        BLOCK_EDITOR_OVERSCAN_REM,
                        &pinned_blocks,
                    )
                } else {
                    initial
                }
            } else {
                initial
            }
        } else {
            initial
        }
    };

    // Prune stale bounds for unmounted blocks so drag selection only resolves mounted rows.
    block_text_bounds
        .borrow_mut()
        .retain(|&idx, _| plan.contains(idx));

    let mut children: Vec<AnyElement> =
        Vec::with_capacity(plan.mounted_count() + plan.segments.len() + 1);

    for seg in &plan.segments {
        if seg.spacer_before_rem > 0.5 {
            children.push(
                div()
                    .w_full()
                    .h(rem(seg.spacer_before_rem))
                    .flex_shrink_0()
                    .into_any_element(),
            );
        }
        for &(idx, _, est_h) in &plan.layouts[seg.start..seg.end] {
            let block = &doc.blocks[idx];
            let is_active = is_editor_focused && idx == doc.cursor_block;
            let sel_cols = doc.block_selection_cols(idx);
            let bounds_for_paint = block_text_bounds.clone();
            let heights_for_paint = block_row_heights.clone();
            let extra_margin_rem = block_editor_extra_margin_rem(&block.kind);
            let in_trailing = trailing_event_block == Some(idx);
            let block_checked = matches!(
                block.kind,
                BlockKind::Checklist { checked: true }
                    | BlockKind::Event {
                        checked: Some(true)
                    }
            );
            let text_inner = if !is_active && sel_cols.is_none() && has_speaker_chips(&block.text) {
                render_text_with_speaker_chips(
                    idx,
                    &block.text,
                    &block.bold_ranges,
                    block.kind.heading_level(),
                    block_checked,
                    false,
                    search_query,
                    speakers,
                    fades,
                    &t_copy,
                    root.clone(),
                )
            } else {
                render_block_text(
                    &block.text,
                    &block.bold_ranges,
                    (is_active && !in_trailing).then_some(doc.cursor_col),
                    sel_cols,
                    caret_visible,
                    block.kind.heading_level(),
                    block_checked,
                    false,
                    search_query,
                    speakers,
                    &t_copy,
                )
            };
            // Record `(origin_x, top_y, bottom_y)` for pixel-accurate hit-testing even when
            // dragging into the outer margins. On Event blocks, shrink-wrap text so the inline
            // `@date` pill sits immediately after the typed event title with tight natural spacing.
            let is_event_block = matches!(block.kind, BlockKind::Event { .. });
            let text_with_caret = div()
                .relative()
                .when(!is_event_block, |el| el.flex_1().min_w(px(0.)))
                .when(is_event_block && block.text.is_empty(), |el| el.min_w(rem(2.)))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            bounds_for_paint.borrow_mut().insert(
                                idx,
                                (
                                    bounds.origin.x.as_f32(),
                                    bounds.top().as_f32(),
                                    bounds.size.width.as_f32(),
                                    bounds.bottom().as_f32(),
                                ),
                            );
                            let s = (window.rem_size().as_f32() / 16.0).max(0.5);
                            let measured_text_h = bounds.size.height.as_f32() / s;
                            update_block_row_height_cache(
                                &mut heights_for_paint.borrow_mut(),
                                idx,
                                measured_text_h,
                                extra_margin_rem,
                                est_h,
                            );
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(text_inner)
                .into_any_element();

            let on_block_down = {
                let root = root.clone();
                move |ev: &gpui::MouseDownEvent, window: &mut gpui::Window, cx: &mut gpui::App| {
                    let double_click = ev.click_count >= 2;
                    let shift = ev.modifiers.shift;
                    let click_x = ev.position.x.as_f32();
                    let click_y = ev.position.y.as_f32();
                    let _ = root.update(cx, |r, cx| {
                        r.begin_note_block_select(
                            idx,
                            click_x,
                            click_y,
                            double_click,
                            shift,
                            window,
                            cx,
                        );
                    });
                    cx.stop_propagation();
                }
            };

            let on_block_move = {
                let root = root.clone();
                move |ev: &gpui::MouseMoveEvent, window: &mut gpui::Window, cx: &mut gpui::App| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        let move_x = ev.position.x.as_f32();
                        let move_y = ev.position.y.as_f32();
                        let _ = root.update(cx, |r, cx| {
                            r.drag_extend_note_select(idx, move_x, move_y, window, cx);
                        });
                    }
                }
            };

            let slash_popup = slash_menu
                .filter(|sm| sm.block_idx == idx)
                .and_then(|sm| {
                    let query = doc.slash_query(sm.block_idx, sm.slash_col)?;
                    let items = SlashCommand::filtered(&query);
                    if items.is_empty() {
                        return None;
                    }
                    Some(render_slash_menu(
                        &t_copy,
                        root.clone(),
                        &items,
                        sm.selected.min(items.len() - 1),
                    ))
                })
                .or_else(|| {
                    let sp = speaker_picker.filter(|p| p.block_idx == idx)?;
                    if speakers.is_empty() {
                        return None;
                    }
                    Some(render_speaker_picker(
                        &t_copy,
                        root.clone(),
                        &sp.scroll_handle,
                        speakers,
                        sp.selected.min(speakers.len() - 1),
                    ))
                });

            let indent_levels = block.indent as usize;
            let indent_px = indent_levels as f32 * 20.0;

            let block_el: AnyElement = match block.kind {
                BlockKind::Heading => div()
                    .id(format!("block-{idx}"))
                    .relative()
                    .w_full()
                    .mt(rem(12.))
                    .mb(rem(2.))
                    .flex()
                    .flex_row()
                    .items_start()
                    .cursor_text()
                    // ALLOW_LEFT_MOUSE_DOWN(text-caret): place caret and start drag selection in heading block
                    .on_mouse_down(MouseButton::Left, on_block_down)
                    .on_mouse_move(on_block_move)
                    .child(
                        div()
                            .absolute()
                            .left(rem(-22.))
                            .top(rem(3.))
                            .font_family(FONT_MONO)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(rem(14.))
                            .text_color(rgba(t_copy.text_faint))
                            .child("#"),
                    )
                    .child(text_with_caret)
                    .into_any_element(),

                BlockKind::Heading2 => div()
                    .id(format!("block-{idx}"))
                    .relative()
                    .w_full()
                    .mt(rem(8.))
                    .mb(rem(1.))
                    .flex()
                    .flex_row()
                    .items_start()
                    .cursor_text()
                    // ALLOW_LEFT_MOUSE_DOWN(text-caret): place caret and start drag selection in subheading block
                    .on_mouse_down(MouseButton::Left, on_block_down)
                    .on_mouse_move(on_block_move)
                    .child(
                        div()
                            .absolute()
                            .left(rem(-26.))
                            .top(rem(2.5))
                            .font_family(FONT_MONO)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(rem(12.5))
                            .text_color(rgba(t_copy.text_faint))
                            .child("##"),
                    )
                    .child(text_with_caret)
                    .into_any_element(),

                BlockKind::Checklist { checked } => {
                    let hov_key = format!("chk-hov-{idx}");
                    let val_key = format!("chk-val-{idx}");
                    let hover_k = fades.get(&hov_key).copied().unwrap_or(0.0);
                    let check_k = fades
                        .get(&val_key)
                        .copied()
                        .unwrap_or(if checked { 1.0 } else { 0.0 });

                    let unchecked_bg = lerp_rgb(t_copy.bg_sunken, t_copy.bg_active, hover_k);
                    let checked_bg = lerp_rgb(t_copy.text_secondary, t_copy.text_primary, hover_k * 0.35);
                    let bg_col = lerp_rgb(unchecked_bg, checked_bg, check_k);
                    let border_col = lerp_rgb(t_copy.border_strong, checked_bg, check_k);

                    div()
                        .id(format!("block-{idx}"))
                        .relative()
                        .w_full()
                        .pl(rem(4.0 + indent_px))
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(rem(9.))
                        .cursor_text()
                        // ALLOW_LEFT_MOUSE_DOWN(text-caret): place caret and start drag selection in checklist block
                        .on_mouse_down(MouseButton::Left, on_block_down)
                        .on_mouse_move(on_block_move)
                        .child(
                            div()
                                .id(format!("chk-{idx}"))
                                .mt(rem(0.5))
                                .ml(rem(-3.5))
                                .mr(rem(-3.5))
                                .w(rem(22.))
                                .h(rem(22.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .on_hover({
                                    let root = root.clone();
                                    let hov_key = hov_key.clone();
                                    move |hovered, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.animate_fade(
                                                &hov_key,
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    }
                                })
                                .on_clickable({
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.toggle_note_checkbox(idx, cx)
                                        });
                                    }
                                })
                                .child(
                                    div()
                                        .w(rem(15.))
                                        .h(rem(15.))
                                        .rounded(rem(5.5))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .bg(rgba(bg_col))
                                        .border(px(if checked { 1.0 } else { 2.0 }))
                                        .border_color(rgba(border_col))
                                        .when(check_k > 0.01, |el| {
                                            el.child(
                                                svg()
                                                    .data(TODO_CHECK_SVG)
                                                    .w(rem(9.5))
                                                    .h(rem(9.5))
                                                    .opacity(check_k)
                                                    .text_color(rgba(t_copy.bg_elevated)),
                                            )
                                        }),
                                ),
                        )
                        .child(text_with_caret)
                        .into_any_element()
                }

                BlockKind::Event { checked } => {
                    let mut row = div()
                        .id(format!("block-{idx}"))
                        .relative()
                        .w_full()
                        .pl(rem(if checked.is_some() {
                            4.0 + indent_px
                        } else {
                            indent_px
                        }))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(2.))
                        .cursor_text()
                        // ALLOW_LEFT_MOUSE_DOWN(text-caret): place caret and start drag selection in event block
                        .on_mouse_down(MouseButton::Left, on_block_down)
                        .on_mouse_move(on_block_move);

                    if let Some(is_checked) = checked {
                        let hov_key = format!("chk-hov-{idx}");
                        let val_key = format!("chk-val-{idx}");
                        let hover_k = fades.get(&hov_key).copied().unwrap_or(0.0);
                        let check_k = fades
                            .get(&val_key)
                            .copied()
                            .unwrap_or(if is_checked { 1.0 } else { 0.0 });
                        let unchecked_bg = lerp_rgb(t_copy.bg_sunken, t_copy.bg_active, hover_k);
                        let checked_bg = lerp_rgb(t_copy.text_secondary, t_copy.text_primary, hover_k * 0.35);
                        let bg_col = lerp_rgb(unchecked_bg, checked_bg, check_k);
                        let border_col = lerp_rgb(t_copy.border_strong, checked_bg, check_k);
                        row = row.child(
                            div()
                                .id(format!("chk-{idx}"))
                                .mt(rem(0.5))
                                .ml(rem(-3.5))
                                .mr(rem(3.5))
                                .w(rem(22.))
                                .h(rem(22.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .on_hover({
                                    let root = root.clone();
                                    let hov_key = hov_key.clone();
                                    move |hovered, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.animate_fade(
                                                &hov_key,
                                                if *hovered { 1.0 } else { 0.0 },
                                                cx,
                                            );
                                        });
                                    }
                                })
                                .on_clickable({
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.toggle_note_checkbox(idx, cx)
                                        });
                                    }
                                })
                                .child(
                                    div()
                                        .w(rem(15.))
                                        .h(rem(15.))
                                        .rounded(rem(5.5))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .bg(rgba(bg_col))
                                        .border(px(if is_checked { 1.0 } else { 2.0 }))
                                        .border_color(rgba(border_col))
                                        .when(check_k > 0.01, |el| {
                                            el.child(
                                                svg()
                                                    .data(TODO_CHECK_SVG)
                                                    .w(rem(9.5))
                                                    .h(rem(9.5))
                                                    .opacity(check_k)
                                                    .text_color(rgba(t_copy.bg_elevated)),
                                            )
                                        }),
                                ),
                        );
                    }

                    let root_trail = root.clone();
                    let show_trail_caret =
                        in_trailing && is_active && is_editor_focused && caret_visible;
                    let trailing_text = block.trailing_text.clone();

                    row.child(text_with_caret)
                        .child(render_event_chip(
                            &t_copy,
                            root.clone(),
                            idx,
                            false,
                            block.schedule.as_ref(),
                            sel_cols.is_some_and(|(_, e)| e >= block.text.chars().count()),
                            fades,
                        ))
                        // Clickable trailing area AFTER `@[date]` on the same line (not part of event title)
                        .child(
                            div()
                                .id(format!("evt-trail-{idx}"))
                                .flex_1()
                                .min_w(rem(16.))
                                .min_h(rem(22.))
                                .pl(rem(2.))
                                .flex()
                                .flex_row()
                                .items_center()
                                .cursor_text()
                                // ALLOW_LEFT_MOUSE_DOWN(text-caret): focus trailing text caret after event chip
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    let _ = root_trail.update(cx, |r, cx| {
                                        r.focus_event_trailing(idx, cx);
                                    });
                                    cx.stop_propagation();
                                })
                                .when(!trailing_text.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .font_family(FONT_UI)
                                            .text_size(rem(14.5))
                                            .line_height(rem(22.))
                                            .text_color(rgba(t_copy.text_primary))
                                            .child(trailing_text),
                                    )
                                })
                                .when(show_trail_caret, |el| {
                                    el.child(
                                        div()
                                            .w(px(1.5))
                                            .h(rem(17.))
                                            .bg(rgba(t_copy.text_primary)),
                                    )
                                }),
                        )
                        .into_any_element()
                }

                BlockKind::Bullet => div()
                    .id(format!("block-{idx}"))
                    .relative()
                    .w_full()
                    .pl(rem(4.0 + indent_px))
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(rem(9.))
                    .cursor_text()
                    // ALLOW_LEFT_MOUSE_DOWN(text-caret): place caret and start drag selection in bullet block
                    .on_mouse_down(MouseButton::Left, on_block_down)
                    .on_mouse_move(on_block_move)
                    .child(
                        div()
                            .mt(rem(7.))
                            .w(rem(12.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(
                                svg()
                                    .data(if block.indent == 0 {
                                        BULLET_FILLED_SVG
                                    } else {
                                        BULLET_RING_SVG
                                    })
                                    .w(rem(7.5))
                                    .h(rem(7.5))
                                    .text_color(rgba(t_copy.text_muted)),
                            ),
                    )
                    .child(text_with_caret)
                    .into_any_element(),

                BlockKind::Paragraph => div()
                    .id(format!("block-{idx}"))
                    .w_full()
                    .min_h(rem(22.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .cursor_text()
                    // ALLOW_LEFT_MOUSE_DOWN(text-caret): place caret and start drag selection in paragraph block
                    .on_mouse_down(MouseButton::Left, on_block_down)
                    .on_mouse_move(on_block_move)
                    .child(text_with_caret)
                    .into_any_element(),
            };

            let row_el = if let Some(popup) = slash_popup {
                div()
                    .relative()
                    .w_full()
                    .child(block_el)
                    .child(popup)
                    .into_any_element()
            } else {
                block_el
            };
            children.push(row_el);
        }
    }

    if plan.trailing_spacer_rem > 0.5 {
        children.push(
            div()
                .w_full()
                .h(rem(plan.trailing_spacer_rem))
                .flex_shrink_0()
                .into_any_element(),
        );
    }

    div()
        .id("note-block-editor")
        .w_full()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(rem(BLOCK_EDITOR_ROW_GAP_REM))
        .children(children)
        .into_any_element()
}

/// Slash command dropdown matching Peeklet's `dropdown.rs` styling identically.
fn render_slash_menu(
    t: &Theme,
    root: WeakEntity<RootView>,
    items: &[SlashCommand],
    selected: usize,
) -> AnyElement {
    let t_copy = *t;
    deferred(
        div()
            .id("slash-command-menu")
            .occlude()
            .absolute()
            .top(rem(28.))
            .left_0()
            .w(rem(184.))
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
            // ALLOW_LEFT_MOUSE_DOWN(propagation-guard): keep clicks inside slash menu from closing it
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(items.iter().enumerate().map(|(i, cmd)| {
                let cmd = *cmd;
                let is_sel = i == selected;
                div()
                    .id(format!("slash-cmd-{}", cmd.label()))
                    .h(rem(ENTRY_HEIGHT))
                    .px(rem(6.))
                    .rounded(rem(8.))
                    .cursor_pointer()
                    .bg(rgba(if is_sel {
                        t_copy.popup_item_active()
                    } else {
                        0x00000000
                    }))
                    .when(!is_sel, |el| {
                        el.hover(|s| s.bg(rgba(t_copy.popup_item_hover())))
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(rem(8.))
                    .on_clickable({
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.execute_slash_command(cmd, cx));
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
                                    .data(cmd.icon())
                                    .w(rem(14.))
                                    .h(rem(14.))
                                    .flex_shrink_0()
                                    .text_color(rgba(t_copy.text_secondary)),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(FONT_UI)
                                    .font_weight(WEIGHT_MEDIUM)
                                    .text_color(rgba(t_copy.text_primary))
                                    .child(cmd.label()),
                            ),
                    )
                    .when(i < 9, |el| {
                        el.child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(rem(11.))
                                .text_color(rgba(t_copy.text_muted))
                                .child(format!("{}", i + 1)),
                        )
                    })
            })),
    )
    .with_priority(980)
    .into_any_element()
}

/// Inline speaker picker dropdown shown after choosing `/speaker` in a note.
fn render_speaker_picker(
    t: &Theme,
    root: WeakEntity<RootView>,
    scroll_handle: &ScrollHandle,
    speakers: &[SpeakerProfileRecord],
    selected: usize,
) -> AnyElement {
    let t_copy = *t;
    deferred(
        div()
            .id("speaker-picker-menu")
            .track_scroll(scroll_handle)
            .occlude()
            .absolute()
            .top(rem(28.))
            .left_0()
            .w(rem(210.))
            .max_h(rem(220.))
            .overflow_y_scroll()
            .rounded(rem(10.))
            .bg(rgba(t.bg_canvas))
            .border_1()
            .border_color(rgba(t.border_color))
            .shadow(vec![t.shadow_lg()])
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            // ALLOW_LEFT_MOUSE_DOWN(propagation-guard): keep clicks inside speaker picker from closing it
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                smooth_scroll_wrapper(
                    SmoothScrollId::SpeakerPickerMenu,
                    scroll_handle.clone(),
                    root.clone(),
                )
                .px(rem(PANEL_PADDING_X))
                .py(rem(PANEL_PADDING_Y))
                .flex()
                .flex_col()
                .gap(rem(2.))
                .children(speakers.iter().enumerate().map(|(i, sp)| {
                let is_sel = i == selected;
                let acc = t_copy.speaker_accent(sp.color_idx);
                let sp_name = sp.name.clone();
                let sp_icon = speaker_icon_by_name(&sp.icon);
                div()
                    .id(format!("speaker-pick-{}", sp.id))
                    .h(rem(ENTRY_HEIGHT))
                    .px(rem(6.))
                    .rounded(rem(8.))
                    .cursor_pointer()
                    .bg(rgba(if is_sel {
                        t_copy.popup_item_active()
                    } else {
                        0x00000000
                    }))
                    .when(!is_sel, |el| {
                        el.hover(|s| s.bg(rgba(t_copy.popup_item_hover())))
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(rem(8.))
                    .on_clickable({
                        let root = root.clone();
                        let name = sp_name.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.insert_speaker_chip(&name, cx));
                        }
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rem(8.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .w(rem(16.))
                                    .h(rem(16.))
                                    .rounded(rem(5.))
                                    .bg(rgba(acc.bg))
                                    .border_1()
                                    .border_color(rgba(acc.border))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .data(sp_icon)
                                            .w(rem(10.))
                                            .h(rem(10.))
                                            .text_color(rgba(acc.text)),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(FONT_UI)
                                    .font_weight(WEIGHT_MEDIUM)
                                    .text_color(rgba(t_copy.text_primary))
                                    .child(sp_name),
                            ),
                    )
                    .when(i < 9, |el| {
                        el.child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(rem(11.))
                                .text_color(rgba(t_copy.text_muted))
                                .child(format!("{}", i + 1)),
                        )
                    })
            })),
            ),
    )
    .with_priority(980)
    .into_any_element()
}

enum SpeakerSpan<'a> {
    Text(&'a str, usize),
    Speaker(&'a str, usize),
}

pub fn has_speaker_chips(text: &str) -> bool {
    if let Some(pos) = text.find("@speaker[") {
        let rest = &text[pos + 9..];
        if let Some(end) = rest.find(']') {
            return !rest[..end].trim().is_empty();
        }
    }
    false
}

/// Maps a mouse click `(rel_x, rel_y)` on an inactive block rendered with inline speaker chips
/// back to the exact character column in the raw `@speaker[Name]` markdown string.
pub fn col_for_pos_in_speaker_chip_block(
    window: &mut Window,
    raw_text: &str,
    heading_level: u8,
    rel_x: f32,
    rel_y: f32,
    wrap_w: f32,
) -> usize {
    let spans = split_speaker_chips(raw_text);
    let mut vis_text = String::with_capacity(raw_text.len());
    let mut vis_to_raw: Vec<usize> = Vec::with_capacity(raw_text.len() + 1);
    let mut raw_col = 0usize;

    for span in spans {
        match span {
            SpeakerSpan::Text(slice, _) => {
                for ch in slice.chars() {
                    vis_text.push(ch);
                    vis_to_raw.push(raw_col);
                    raw_col += 1;
                }
            }
            SpeakerSpan::Speaker(name, byte_start) => {
                let raw_start = raw_col;
                // Advance raw_col across `@speaker[...]` (exact token length in raw_text)
                let rest = &raw_text[byte_start + 9..];
                let token_bytes = 9 + rest.find(']').map(|e| e + 1).unwrap_or(0);
                let token_chars = raw_text[byte_start..byte_start + token_bytes].chars().count();
                let raw_end = raw_start + token_chars;
                raw_col = raw_end;

                // Visual chip approximation: ~26px chrome (padding + icon + gap) + name
                let visual_chip = format!("   {name}  ");
                let vlen = visual_chip.chars().count();
                let mid = vlen / 2;
                for (i, ch) in visual_chip.chars().enumerate() {
                    vis_text.push(ch);
                    vis_to_raw.push(if i < mid { raw_start } else { raw_end });
                }
            }
        }
    }
    vis_to_raw.push(raw_col);

    let vis_col = col_for_pos_in_block(window, &vis_text, heading_level, rel_x, rel_y, wrap_w);
    vis_to_raw
        .get(vis_col)
        .copied()
        .unwrap_or(raw_col)
}

fn split_speaker_chips(text: &str) -> Vec<SpeakerSpan<'_>> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < text.len() {
        if let Some(rel) = text[i..].find("@speaker[") {
            let start = i + rel;
            let after = start + 9;
            if let Some(end_rel) = text[after..].find(']') {
                let end = after + end_rel;
                let name = text[after..end].trim();
                if !name.is_empty() && !name.contains('[') && !name.contains('\n') {
                    if start > i {
                        out.push(SpeakerSpan::Text(&text[i..start], i));
                    }
                    out.push(SpeakerSpan::Speaker(name, start));
                    i = end + 1;
                    continue;
                }
            }
            out.push(SpeakerSpan::Text(&text[i..after], i));
            i = after;
        } else {
            out.push(SpeakerSpan::Text(&text[i..], i));
            break;
        }
    }
    out
}

fn find_speaker_chip_ranges(text: &str) -> Vec<(std::ops::Range<usize>, String)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < text.len() {
        if let Some(rel) = text[i..].find("@speaker[") {
            let start = i + rel;
            let after = start + 9;
            if let Some(end_rel) = text[after..].find(']') {
                let end = after + end_rel;
                let name = text[after..end].trim();
                if !name.is_empty() && !name.contains('[') && !name.contains('\n') {
                    out.push((start..end + 1, name.to_string()));
                    i = end + 1;
                    continue;
                }
            }
            i = after;
        } else {
            break;
        }
    }
    out
}

fn render_speaker_chip(
    name: &str,
    block_idx: usize,
    chip_idx: usize,
    speakers: &[SpeakerProfileRecord],
    fades: &HashMap<String, f32>,
    t: &Theme,
    root: WeakEntity<RootView>,
) -> AnyElement {
    let matched = speakers
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name));
    let (base_bg, border, fg, icon) = if let Some(sp) = matched {
        let acc = t.speaker_accent(sp.color_idx);
        (acc.bg, acc.border, acc.text, Some(speaker_icon_by_name(&sp.icon)))
    } else {
        (t.bg_hover, t.border_subtle, t.text_secondary, None)
    };
    let hov_key = format!("spk-chip-hov-{block_idx}-{chip_idx}");
    let hov = fades.get(&hov_key).copied().unwrap_or(0.0);
    let bg = lerp_rgb(base_bg, t.text_primary, hov * 0.10);
    let name_owned = name.to_string();
    let root_h = root.clone();

    div()
        .id(format!("spk-chip-{block_idx}-{chip_idx}-{name}"))
        .h(rem(20.))
        .px(rem(5.5))
        .rounded(rem(6.))
        .bg(rgba(bg))
        .border_1()
        .border_color(rgba(border))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .gap(rem(4.))
        .on_hover(move |hovered, _, cx| {
            let _ = root_h.update(cx, |r, cx| {
                r.animate_fade(&hov_key, if *hovered { 1.0 } else { 0.0 }, cx);
            });
        })
        .on_clickable(move |_, _, cx| {
            let _ = root.update(cx, |r, cx| r.open_speaker_from_chip(&name_owned, cx));
        })
        .when_some(icon, |el, ic| {
            el.child(
                svg()
                    .data(ic)
                    .w(rem(11.))
                    .h(rem(11.))
                    .flex_shrink_0()
                    .text_color(rgba(fg)),
            )
        })
        .when(icon.is_none(), |el| {
            el.child(
                div()
                    .w(rem(6.))
                    .h(rem(6.))
                    .rounded_full()
                    .bg(rgba(fg))
                    .flex_shrink_0(),
            )
        })
        .child(
            div()
                .font_family(FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_size(rem(12.5))
                .line_height(rem(16.))
                .text_color(rgba(fg))
                .child(name.to_string()),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_text_with_speaker_chips(
    block_idx: usize,
    text: &str,
    bold_ranges: &[std::ops::Range<usize>],
    heading_level: u8,
    is_checked: bool,
    is_muted: bool,
    search_query: &str,
    speakers: &[SpeakerProfileRecord],
    fades: &HashMap<String, f32>,
    t: &Theme,
    root: WeakEntity<RootView>,
) -> AnyElement {
    let (font_size_px, line_h_px, weight) = match heading_level {
        1 => (17.5, 26.0, FontWeight::BOLD),
        2 => (15.0, 23.0, FontWeight::SEMIBOLD),
        _ => (14.5, 22.0, FontWeight::NORMAL),
    };
    let color = if is_muted || is_checked {
        t.text_secondary
    } else {
        t.text_primary
    };
    let spans = split_speaker_chips(text);
    let mut chip_counter = 0usize;
    let mut children: Vec<AnyElement> = Vec::new();

    let render_word_el = |word: &str, word_off: usize| -> AnyElement {
        let mut local_bold: Vec<std::ops::Range<usize>> = Vec::new();
        if heading_level == 0 {
            for br in bold_ranges {
                let s = br.start.max(word_off);
                let e = br.end.min(word_off + word.len());
                if s < e {
                    local_bold.push((s - word_off)..(e - word_off));
                }
            }
        }
        let local_search = find_ascii_ci_ranges(word, search_query);
        if local_bold.is_empty() && local_search.is_empty() {
            div()
                .whitespace_nowrap()
                .child(word.to_string())
                .into_any_element()
        } else {
            let mut bounds = Vec::with_capacity(local_bold.len() * 2 + local_search.len() * 2);
            for r in &local_bold {
                bounds.push(r.start);
                bounds.push(r.end);
            }
            for r in &local_search {
                bounds.push(r.start);
                bounds.push(r.end);
            }
            bounds.sort_unstable();
            bounds.dedup();
            let mut highlights = Vec::new();
            for pair in bounds.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if a >= b {
                    continue;
                }
                let in_b = local_bold.iter().any(|r| r.start <= a && b <= r.end);
                let in_s = local_search.iter().any(|r| r.start <= a && b <= r.end);
                if in_b || in_s {
                    highlights.push((
                        a..b,
                        HighlightStyle {
                            font_weight: if in_b {
                                Some(FontWeight::SEMIBOLD)
                            } else {
                                None
                            },
                            background_color: if in_s {
                                Some(rgba(t.selection).into())
                            } else {
                                None
                            },
                            ..Default::default()
                        },
                    ));
                }
            }
            div()
                .whitespace_nowrap()
                .child(StyledText::new(word.to_string()).with_highlights(highlights))
                .into_any_element()
        }
    };

    for span in spans {
        match span {
            SpeakerSpan::Speaker(name, _) => {
                let idx = chip_counter;
                chip_counter += 1;
                children.push(render_speaker_chip(
                    name,
                    block_idx,
                    idx,
                    speakers,
                    fades,
                    t,
                    root.clone(),
                ));
            }
            SpeakerSpan::Text(slice, offset) => {
                // Split into individual words (each keeping its trailing space) so flex-wrap
                // flows words naturally beside speaker chips and wraps cleanly at the column edge.
                let mut pos = 0usize;
                while pos < slice.len() {
                    let start = pos;
                    let mut chars = slice[pos..].char_indices();
                    // Consume any leading whitespace (e.g. space right after a chip)
                    while let Some((rel, ch)) = chars.next() {
                        if !ch.is_whitespace() {
                            pos = start + rel;
                            break;
                        }
                        pos = start + rel + ch.len_utf8();
                    }
                    // Consume the word
                    for (rel, ch) in slice[pos..].char_indices() {
                        if ch.is_whitespace() {
                            break;
                        }
                        pos += ch.len_utf8();
                        let _ = rel;
                    }
                    // Attach trailing whitespace to this word token
                    for (rel, ch) in slice[pos..].char_indices() {
                        if !ch.is_whitespace() {
                            break;
                        }
                        pos += ch.len_utf8();
                        let _ = rel;
                    }
                    if pos > start {
                        children.push(render_word_el(&slice[start..pos], offset + start));
                    } else {
                        break;
                    }
                }
            }
        }
    }

    div()
        .flex_1()
        .w_full()
        .min_w(px(0.))
        .min_h(rem(line_h_px))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .font_family(FONT_UI)
        .font_weight(weight)
        .text_size(rem(font_size_px))
        .line_height(rem(line_h_px))
        .text_color(rgba(color))
        .children(children)
        .into_any_element()
}

fn find_ascii_ci_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let q = query.trim();
    if q.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let hay = text.to_ascii_lowercase();
    let needle = q.to_ascii_lowercase();
    if hay.len() != text.len() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0usize;
    while let Some(pos) = hay[start..].find(&needle) {
        let s = start + pos;
        let e = s + needle.len();
        if text.is_char_boundary(s) && text.is_char_boundary(e) {
            out.push(s..e);
        }
        start = e;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn render_block_text(
    text: &str,
    bold_ranges: &[std::ops::Range<usize>],
    caret_col: Option<usize>,
    selection_cols: Option<(usize, usize)>,
    caret_visible: bool,
    heading_level: u8,
    is_checked: bool,
    is_muted: bool,
    search_query: &str,
    speakers: &[SpeakerProfileRecord],
    t: &Theme,
) -> AnyElement {
    let (font_size_px, line_h_px, caret_h_px, weight) = match heading_level {
        1 => (17.5, 26.0, 19.0, FontWeight::BOLD),
        2 => (15.0, 23.0, 17.0, FontWeight::SEMIBOLD),
        _ => (14.5, 22.0, 16.0, FontWeight::NORMAL),
    };
    let font_size = rem(font_size_px);
    let line_h = rem(line_h_px);
    let color = if is_muted {
        t.text_secondary
    } else if is_checked {
        t.text_secondary
    } else {
        t.text_primary
    };

    let text_owned = text.to_string();
    let sel_bytes = selection_cols.map(|(s, e)| {
        (
            NoteDoc::byte_index_at(text, s),
            NoteDoc::byte_index_at(text, e),
        )
    });
    let caret_byte = caret_col.map(|c| NoteDoc::byte_index_at(text, c));
    let sel_color = t.selection;
    let caret_color = t.text_primary;
    let has_overlay = sel_bytes.is_some() || (caret_byte.is_some() && caret_visible);

    div()
        .relative()
        .flex_1()
        .w_full()
        .min_w(px(0.))
        .min_h(line_h)
        // Normal block flow (not flex) so GPUI wraps long text cleanly across lines!
        .child({
            let display_text = if text.is_empty() && heading_level > 0 && caret_col.is_none() {
                if heading_level == 1 {
                    "Heading 1".to_string()
                } else {
                    "Heading 2".to_string()
                }
            } else {
                text_owned.clone()
            };

            let valid_sel = sel_bytes.filter(|&(s, e)| s < e && e <= display_text.len());
            let has_bold = !bold_ranges.is_empty() && heading_level == 0;
            let search_ranges = if !search_query.is_empty() && !text.is_empty() {
                find_ascii_ci_ranges(&display_text, search_query)
            } else {
                Vec::new()
            };
            let has_search = !search_ranges.is_empty();
            let spk_ranges = if display_text.contains("@speaker[") {
                find_speaker_chip_ranges(&display_text)
            } else {
                Vec::new()
            };
            let has_spk = !spk_ranges.is_empty();

            let text_content: AnyElement = if valid_sel.is_some() || has_bold || has_search || has_spk {
                // Build sorted, non-overlapping highlight intervals combining bold + selection + find + speaker chips
                let mut bounds = Vec::with_capacity(
                    bold_ranges.len() * 2 + search_ranges.len() * 2 + spk_ranges.len() * 2 + 2,
                );
                if has_bold {
                    for r in bold_ranges {
                        if r.start < r.end && r.end <= display_text.len() {
                            bounds.push(r.start);
                            bounds.push(r.end);
                        }
                    }
                }
                if has_search {
                    for r in &search_ranges {
                        if r.start < r.end && r.end <= display_text.len() {
                            bounds.push(r.start);
                            bounds.push(r.end);
                        }
                    }
                }
                if has_spk {
                    for (r, _) in &spk_ranges {
                        if r.start < r.end && r.end <= display_text.len() {
                            bounds.push(r.start);
                            bounds.push(r.end);
                        }
                    }
                }
                if let Some((s, e)) = valid_sel {
                    bounds.push(s);
                    bounds.push(e);
                }
                bounds.sort_unstable();
                bounds.dedup();

                let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
                for pair in bounds.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    if a >= b {
                        continue;
                    }
                    let in_bold = has_bold && bold_ranges.iter().any(|r| r.start <= a && b <= r.end);
                    let in_sel = valid_sel.is_some_and(|(s, e)| s <= a && b <= e);
                    let in_search =
                        has_search && search_ranges.iter().any(|r| r.start <= a && b <= r.end);
                    let spk_hit = spk_ranges
                        .iter()
                        .find(|(r, _)| r.start <= a && b <= r.end)
                        .map(|(_, name)| name.as_str());
                    if in_bold || in_sel || in_search || spk_hit.is_some() {
                        let (spk_fg, spk_bg) = if let Some(name) = spk_hit {
                            if let Some(sp) = speakers
                                .iter()
                                .find(|s| s.name.eq_ignore_ascii_case(name))
                            {
                                let acc = t.speaker_accent(sp.color_idx);
                                (Some(rgba(acc.text).into()), Some(rgba(acc.bg).into()))
                            } else {
                                (
                                    Some(rgba(t.text_secondary).into()),
                                    Some(rgba(t.bg_hover).into()),
                                )
                            }
                        } else {
                            (None, None)
                        };
                        let style = HighlightStyle {
                            color: if in_sel { None } else { spk_fg },
                            font_weight: if in_bold {
                                Some(FontWeight::SEMIBOLD)
                            } else {
                                None
                            },
                            background_color: if in_sel || in_search {
                                Some(rgba(sel_color).into())
                            } else {
                                spk_bg
                            },
                            ..Default::default()
                        };
                        highlights.push((a..b, style));
                    }
                }
                StyledText::new(display_text)
                    .with_highlights(highlights)
                    .into_any_element()
            } else {
                div().child(display_text).into_any_element()
            };

            div()
                .w_full()
                .min_w(px(0.))
                .min_h(line_h)
                .font_family(FONT_UI)
                .font_weight(weight)
                .text_size(font_size)
                .line_height(line_h)
                .text_color(rgba(if text.is_empty() { t.text_faint } else { color }))
                .child(text_content)
        })
        // Paint blinking caret ON TOP of the text at exact WrappedLine position_for_index
        .when(has_overlay && caret_byte.is_some() && caret_visible && sel_bytes.is_none(), |el| {
            let text_for_caret = text_owned;
            let c_byte = caret_byte.unwrap();
            el.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let scale = window.rem_size().as_f32() / 16.0;
                        let lh = line_h_px * scale;
                        let pos = if text_for_caret.is_empty() || c_byte == 0 {
                            point(px(0.0), px(0.0))
                        } else {
                            let font = Font {
                                family: FONT_UI.into(),
                                features: FontFeatures::default(),
                                fallbacks: None,
                                weight,
                                style: FontStyle::Normal,
                            };
                            let run = TextRun {
                                len: text_for_caret.len(),
                                font,
                                color: rgba(0xffffffff).into(),
                                background_color: None,
                                underline: None,
                                strikethrough: None,
                            };
                            window
                                .text_system()
                                .shape_text(
                                    text_for_caret.clone().into(),
                                    px(font_size_px * scale),
                                    &[run],
                                    Some(bounds.size.width),
                                    None,
                                )
                                .ok()
                                .and_then(|lines| {
                                    lines
                                        .first()
                                        .and_then(|w| w.position_for_index(c_byte, px(lh)))
                                })
                                .unwrap_or_else(|| {
                                    let shaped = shape_text_line(
                                        window,
                                        &text_for_caret,
                                        rgba(0xffffffff).into(),
                                        font_size_px * scale,
                                        weight,
                                        FONT_UI,
                                    );
                                    point(shaped.x_for_index(c_byte), px(0.0))
                                })
                        };
                        let sf = window.scale_factor();
                        let caret_x =
                            ((bounds.origin.x + pos.x).as_f32() * sf).round() / sf;
                        let caret_w = (1.0 * sf).round().max(1.0) / sf;
                        let ch = px(caret_h_px * scale);
                        let cy = px(bounds.origin.y.as_f32()
                            + pos.y.as_f32()
                            + (lh - caret_h_px * scale) * 0.5);
                        let rect = Bounds::new(
                            point(px(caret_x), cy),
                            gpui_size(px(caret_w), ch),
                        );
                        window.paint_quad(fill(rect, rgba(caret_color)));
                    },
                )
                .absolute()
                .inset_0(),
            )
        })
        .into_any_element()
}

fn normalize_note_text(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn block_matches_candidate<'a>(
    cand: &str,
    cand_words: &[&str],
    u: &str,
    u_words: impl Iterator<Item = &'a str> + ExactSizeIterator,
) -> bool {
    if cand == u || (u.len() >= 4 && (cand.contains(u) || u.contains(cand))) {
        return true;
    }
    let u_len = u_words.len();
    if u_len >= 2 && cand_words.len() >= 2 {
        let shared = u_words.filter(|w| cand_words.contains(w)).count();
        let min_len = u_len.min(cand_words.len());
        if shared * 100 >= min_len * 65 {
            return true;
        }
    }
    false
}

struct NormalizedUserBlock {
    text: String,
    words: Vec<String>,
}

/// Precomputed normalized representation of a user's `NoteDoc` so checking many enhanced
/// blocks against user notes avoids re-normalizing every user block on each call.
pub struct UserNotesIndex {
    blocks: Vec<NormalizedUserBlock>,
}

impl UserNotesIndex {
    pub fn new(user_doc: &NoteDoc) -> Self {
        let blocks = user_doc
            .blocks
            .iter()
            .filter_map(|ub| {
                let text = normalize_note_text(&ub.text);
                if text.len() < 2 {
                    return None;
                }
                let words = text.split_whitespace().map(str::to_string).collect();
                Some(NormalizedUserBlock { text, words })
            })
            .collect();
        Self { blocks }
    }

    pub fn matches(&self, text: &str) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        let cand = normalize_note_text(text);
        if cand.len() < 2 {
            return false;
        }
        let cand_words: Vec<&str> = cand.split_whitespace().collect();
        for ub in &self.blocks {
            if block_matches_candidate(
                &cand,
                &cand_words,
                &ub.text,
                ub.words.iter().map(String::as_str),
            ) {
                return true;
            }
        }
        false
    }
}

/// Returns true when an enhanced block's text was reused from the user's own `My notes`
/// (exact normalized match, substring match on headings/short lines, or >=65% word overlap).
pub fn is_from_user_notes(text: &str, user_doc: &NoteDoc) -> bool {
    let cand = normalize_note_text(text);
    if cand.len() < 2 {
        return false;
    }
    let cand_words: Vec<&str> = cand.split_whitespace().collect();
    for ub in &user_doc.blocks {
        let u = normalize_note_text(&ub.text);
        if u.len() < 2 {
            continue;
        }
        let u_words: Vec<&str> = u.split_whitespace().collect();
        if block_matches_candidate(&cand, &cand_words, &u, u_words.into_iter()) {
            return true;
        }
    }
    false
}

/// Renders the Enhanced Notes view with live streaming, checklists,
/// identical click-drag `ShapedLine` text selection (`Ctrl+A` / `Ctrl+C`),
fn estimate_enhanced_block_height_rem(b: &NoteBlock, col_w_rem: f32, vis_idx: usize) -> f32 {
    if b.kind == BlockKind::Paragraph && super::math_render::extract_pure_display_math(&b.text).is_some() {
        return 56.0;
    }
    let indent_rem = match b.kind {
        BlockKind::Bullet | BlockKind::Checklist { .. } | BlockKind::Event { .. } => {
            26.0 + b.indent as f32 * 20.0
        }
        _ => 8.0,
    };
    let inner_w = (col_w_rem - indent_rem).max(160.0);
    let (avg_char_w, line_h, extra) = match b.kind {
        BlockKind::Heading => (9.4, 24.0, if vis_idx > 0 { 16.0 } else { 2.0 }),
        BlockKind::Heading2 => (8.0, 21.0, if vis_idx > 0 { 10.0 } else { 1.0 }),
        _ => (7.3, 21.5, 3.0),
    };
    let chars_per_line = (inner_w / avg_char_w).max(14.0);
    let has_math = b.text.contains('$') || b.text.contains("\\(") || b.text.contains("\\[");
    let eff_len = b.text.chars().count() as f32 * if has_math { 1.12 } else { 1.0 };
    let lines = (eff_len / chars_per_line).ceil().max(1.0);
    let math_line_bump = if has_math { 4.0 } else { 0.0 };
    lines * (line_h + math_line_bump) + extra
}

fn render_shimmer_text(
    text: &str,
    anim_secs: f32,
    base_color: u32,
    highlight_color: u32,
    opacity: f32,
) -> AnyElement {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len().max(1) as f32;
    let cycle = 1.75_f32;
    let phase = (anim_secs % cycle) / cycle;
    let sweep_pos = -5.0 + phase * (n + 10.0);
    let alpha = opacity.clamp(0.0, 1.0);
    div()
        .flex()
        .flex_row()
        .items_center()
        .children(chars.into_iter().enumerate().map(|(i, ch)| {
            let d = i as f32 - sweep_pos;
            let glow = (-d * d / 11.0).exp().clamp(0.0, 1.0);
            let col = with_alpha(lerp_rgb(base_color, highlight_color, glow), alpha);
            div()
                .font_family(FONT_UI)
                .font_weight(FontWeight::NORMAL)
                .text_size(rem(12.5))
                .text_color(rgba(col))
                .child(ch.to_string())
        }))
        .into_any_element()
}

pub const ENHANCE_BANNER_FADE_SECS: f32 = 0.18;
pub const ENHANCE_BANNER_SLIDE_SECS: f32 = 0.22;
pub const ENHANCE_BANNER_EXIT_TOTAL_SECS: f32 =
    ENHANCE_BANNER_FADE_SECS + ENHANCE_BANNER_SLIDE_SECS;

/// AI-generated text in `text_muted` while reused user notes stay `text_primary`,
/// and 100% verbatim transcript quote hover cards powered by `crate::enhance::ground_bullet`.
/// Virtualized: only builds GPUI elements (and math trees) for blocks overlapping the viewport (+overscan).
#[allow(clippy::too_many_arguments)]
pub fn render_enhanced_view(
    t: &Theme,
    root: WeakEntity<RootView>,
    enhanced_markdown: &str,
    enhanced_doc: &NoteDoc,
    speakers: &[SpeakerProfileRecord],
    enhanced_from_user: &[bool],
    enhanced_grounded: &[Option<crate::enhance::GroundedQuote>],
    enhanced_bounds: Rc<RefCell<HashMap<usize, (f32, f32, f32, f32)>>>,
    enhanced_row_heights: Rc<RefCell<HashMap<usize, f32>>>,
    scroll_handle: &ScrollHandle,
    col_w_rem: f32,
    is_enhancing: bool,
    enhance_anim_secs: f32,
    banner_exit: Option<(&str, f32, f32)>,
    status_text: Option<&str>,
    hovered_bullet: Option<usize>,
    search_query: &str,
    fades: &HashMap<String, f32>,
    reduced_motion: bool,
    window: &Window,
) -> AnyElement {
    let t_copy = *t;

    if enhanced_markdown.trim().is_empty() && !is_enhancing && banner_exit.is_none() {
        return div()
            .w_full()
            .py(rem(8.))
            .flex()
            .flex_col()
            .items_start()
            .gap(rem(6.))
            .child(
                div()
                    .font_family(FONT_UI)
                    .text_size(rem(13.))
                    .text_color(rgba(t.text_muted))
                    .child("No enhanced notes yet"),
            )
            .when_some(status_text.filter(|s| !s.is_empty()), |el, st| {
                el.child(
                    div()
                        .font_family(FONT_UI)
                        .text_size(rem(12.))
                        .text_color(rgba(t.text_muted))
                        .child(st.to_string()),
                )
            })
            .into_any_element();
    }

    let active_status = status_text.filter(|s| !s.is_empty());

    // Virtualize enhanced blocks so off-screen math & prose blocks cost 0 GPUI nodes per frame.
    let scale = (window.rem_size().as_f32() / 16.0).max(0.5);
    let row_gap_rem = 3.0_f32;
    let visible_blocks: Vec<(usize, &NoteBlock)> = enhanced_doc
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| !(b.kind == BlockKind::Paragraph && b.text.trim().is_empty()))
        .collect();

    let mut cum_y_rem = 0.0_f32;
    let mut layouts: Vec<(usize, usize, &NoteBlock, f32, f32)> =
        Vec::with_capacity(visible_blocks.len());
    {
        let heights_map = enhanced_row_heights.borrow();
        for (vis_idx, (idx, b)) in visible_blocks.into_iter().enumerate() {
            let h = heights_map
                .get(&idx)
                .copied()
                .unwrap_or_else(|| estimate_enhanced_block_height_rem(b, col_w_rem, vis_idx));
            layouts.push((vis_idx, idx, b, cum_y_rem, h));
            cum_y_rem += h + row_gap_rem;
        }
    }
    let total_list_h = (cum_y_rem - row_gap_rem).max(0.0);
    let vp_h_rem = (scroll_handle.bounds().size.height.as_f32() / scale).max(700.0);
    let scroll_y_rem = (-scroll_handle.offset().y.as_f32() / scale).max(0.0);
    let overscan_rem = 200.0_f32;
    let min_vis_y = (scroll_y_rem - overscan_rem).max(0.0);
    let max_vis_y = scroll_y_rem + vp_h_rem + overscan_rem;

    let vis_start = layouts
        .partition_point(|(_, _, _, top, h)| top + h < min_vis_y)
        .min(layouts.len());
    let vis_end = layouts
        .partition_point(|(_, _, _, top, _)| *top <= max_vis_y)
        .max(vis_start)
        .min(layouts.len());

    let top_spacer_rem = if vis_start > 0 {
        (layouts[vis_start].3 - row_gap_rem).max(0.0)
    } else {
        0.0
    };
    let bottom_spacer_rem = if vis_end < layouts.len() {
        let rendered_end_y = if vis_end > 0 {
            layouts[vis_end - 1].3 + layouts[vis_end - 1].4
        } else {
            0.0
        };
        (total_list_h - rendered_end_y - row_gap_rem).max(0.0)
    } else {
        0.0
    };

    div()
        .w_full()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(rem(3.))
        // Live status bar with light-sweep shimmer text (text_faint -> text_secondary),
        // elapsed timer, and two-phase exit animation (fade out first, then slide content up)
        .when(is_enhancing || banner_exit.is_some() || active_status.is_some(), |el| {
            let (status_msg, display_secs, use_shimmer, banner_opacity, height_frac) =
                if is_enhancing {
                    (
                        active_status.unwrap_or("Enhancing locally…"),
                        enhance_anim_secs,
                        true,
                        1.0_f32,
                        1.0_f32,
                    )
                } else if let Some((exit_status, frozen_secs, exit_t)) = banner_exit {
                    let ease_out = |p: f32| {
                        let inv = 1.0 - p.clamp(0.0, 1.0);
                        1.0 - inv * inv * inv
                    };
                    if exit_t < ENHANCE_BANNER_FADE_SECS {
                        let fade_p = (exit_t / ENHANCE_BANNER_FADE_SECS).clamp(0.0, 1.0);
                        (exit_status, frozen_secs, true, 1.0 - ease_out(fade_p), 1.0)
                    } else {
                        let slide_p = ((exit_t - ENHANCE_BANNER_FADE_SECS)
                            / ENHANCE_BANNER_SLIDE_SECS)
                            .clamp(0.0, 1.0);
                        (exit_status, frozen_secs, true, 0.0, 1.0 - ease_out(slide_p))
                    }
                } else {
                    (active_status.unwrap_or(""), 0.0, false, 1.0, 1.0)
                };

            let banner_h_rem = 28.0 * height_frac;

            el.child(
                div()
                    .w_full()
                    .h(rem(banner_h_rem))
                    .overflow_hidden()
                    .flex_shrink_0()
                    .child(
                        div()
                            .h(rem(22.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .child(if use_shimmer && !reduced_motion {
                                render_shimmer_text(
                                    status_msg,
                                    display_secs,
                                    t.text_faint,
                                    t.text_secondary,
                                    banner_opacity,
                                )
                            } else {
                                div()
                                    .font_family(FONT_UI)
                                    .font_weight(FontWeight::NORMAL)
                                    .text_size(rem(12.5))
                                    .text_color(rgba(with_alpha(t.text_muted, banner_opacity)))
                                    .child(status_msg.to_string())
                                    .into_any_element()
                            }),
                    ),
            )
        })
        .when(top_spacer_rem > 0.5, |el| {
            el.child(div().w_full().h(rem(top_spacer_rem)).flex_shrink_0())
        })
        .children(
            layouts[vis_start..vis_end]
                .iter()
                .map(|&(vis_idx, idx, b, _, est_h)| {
                    let sel_cols = enhanced_doc.block_selection_cols(idx);
                    let heading_level = b.kind.heading_level();
                    let is_checked = matches!(b.kind, BlockKind::Checklist { checked: true });
                    let bounds_ref = enhanced_bounds.clone();
                    let heights_ref = enhanced_row_heights.clone();
                    let extra_margin_rem = match b.kind {
                        BlockKind::Heading => if vis_idx > 0 { 16.0 } else { 2.0 },
                        BlockKind::Heading2 => if vis_idx > 0 { 10.0 } else { 1.0 },
                        _ => 3.0,
                    };

                    let is_ai_muted = !enhanced_from_user.get(idx).copied().unwrap_or(false);
                    let math_text_color = if is_checked {
                        t_copy.text_muted
                    } else if is_ai_muted {
                        t_copy.text_secondary
                    } else {
                        t_copy.text_primary
                    };
                    let body_el: AnyElement = if b.kind == BlockKind::Paragraph {
                        if let Some(latex) = super::math_render::extract_pure_display_math(&b.text) {
                            super::math_render::render_display_math(latex, math_text_color, &t_copy)
                        } else if super::math_render::contains_math(&b.text) {
                            super::math_render::render_text_with_math(
                                &b.text,
                                &b.bold_ranges,
                                heading_level,
                                is_checked,
                                math_text_color,
                                search_query,
                                &t_copy,
                            )
                        } else if has_speaker_chips(&b.text) && sel_cols.is_none() {
                            render_text_with_speaker_chips(
                                idx,
                                &b.text,
                                &b.bold_ranges,
                                heading_level,
                                is_checked,
                                is_ai_muted,
                                search_query,
                                speakers,
                                fades,
                                &t_copy,
                                root.clone(),
                            )
                        } else {
                            render_block_text(
                                &b.text,
                                &b.bold_ranges,
                                None,
                                sel_cols,
                                false,
                                heading_level,
                                is_checked,
                                is_ai_muted,
                                search_query,
                                speakers,
                                &t_copy,
                            )
                        }
                    } else if super::math_render::contains_math(&b.text) {
                        super::math_render::render_text_with_math(
                            &b.text,
                            &b.bold_ranges,
                            heading_level,
                            is_checked,
                            math_text_color,
                            search_query,
                            &t_copy,
                        )
                    } else if has_speaker_chips(&b.text) && sel_cols.is_none() {
                        render_text_with_speaker_chips(
                            idx,
                            &b.text,
                            &b.bold_ranges,
                            heading_level,
                            is_checked,
                            is_ai_muted,
                            search_query,
                            speakers,
                            fades,
                            &t_copy,
                            root.clone(),
                        )
                    } else {
                        render_block_text(
                            &b.text,
                            &b.bold_ranges,
                            None,
                            sel_cols,
                            false,
                            heading_level,
                            is_checked,
                            is_ai_muted,
                            search_query,
                            speakers,
                            &t_copy,
                        )
                    };

                    let is_event_block = matches!(b.kind, BlockKind::Event { .. });
                    let text_el = div()
                        .relative()
                        .when(!is_event_block, |el| el.flex_1().min_w(px(0.)))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    bounds_ref.borrow_mut().insert(
                                        idx,
                                        (
                                            bounds.origin.x.as_f32(),
                                            bounds.origin.y.as_f32(),
                                            bounds.size.width.as_f32(),
                                            (bounds.origin.y + bounds.size.height).as_f32(),
                                        ),
                                    );
                                    let s = (window.rem_size().as_f32() / 16.0).max(0.5);
                                    let actual_h =
                                        bounds.size.height.as_f32() / s + extra_margin_rem;
                                    if actual_h > 8.0 && (actual_h - est_h).abs() > 0.5 {
                                        heights_ref.borrow_mut().insert(idx, actual_h);
                                    }
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .child(body_el);

                    let root_down = root.clone();
                    let on_down = move |ev: &gpui::MouseDownEvent,
                                        window: &mut gpui::Window,
                                        cx: &mut gpui::App| {
                        let x = ev.position.x.as_f32();
                        let y = ev.position.y.as_f32();
                        let dbl = ev.click_count >= 2;
                        let shift = ev.modifiers.shift;
                        let _ = root_down.update(cx, |r, cx| {
                            r.begin_enhanced_block_select(idx, x, y, dbl, shift, window, cx);
                        });
                        cx.stop_propagation();
                    };

                    let root_move = root.clone();
                    let on_move = move |ev: &gpui::MouseMoveEvent,
                                        window: &mut gpui::Window,
                                        cx: &mut gpui::App| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            let x = ev.position.x.as_f32();
                            let y = ev.position.y.as_f32();
                            let _ = root_move.update(cx, |r, cx| {
                                r.drag_extend_enhanced_select(idx, x, y, window, cx);
                            });
                        }
                    };

                    match b.kind {
                        BlockKind::Heading => div()
                            .id(format!("enh-hdg-{idx}"))
                            .w_full()
                            .when(vis_idx > 0, |el| el.mt(rem(14.)))
                            .mb(rem(2.))
                            .cursor_text()
                            .flex()
                            .flex_row()
                            // ALLOW_LEFT_MOUSE_DOWN(text-caret): start text selection in enhanced heading block
                            .on_mouse_down(MouseButton::Left, on_down)
                            .on_mouse_move(on_move)
                            .child(text_el)
                            .into_any_element(),
                        BlockKind::Heading2 => div()
                            .id(format!("enh-hdg2-{idx}"))
                            .w_full()
                            .when(vis_idx > 0, |el| el.mt(rem(9.)))
                            .mb(rem(1.))
                            .cursor_text()
                            .flex()
                            .flex_row()
                            // ALLOW_LEFT_MOUSE_DOWN(text-caret): start text selection in enhanced subheading block
                            .on_mouse_down(MouseButton::Left, on_down)
                            .on_mouse_move(on_move)
                            .child(text_el)
                            .into_any_element(),
                        BlockKind::Checklist { checked } => {
                            let grounded = if is_enhancing {
                                None
                            } else {
                                enhanced_grounded.get(idx).and_then(|g| g.as_ref())
                            };
                            let is_hovered = hovered_bullet == Some(idx) && grounded.is_some();
                            let root_h = root.clone();
                            div()
                                .id(format!("enh-chk-{idx}"))
                                .w_full()
                                .relative()
                                .pl(rem(4.0 + b.indent as f32 * 20.0))
                                .py(rem(1.5))
                                .pr(rem(6.))
                                .rounded(rem(6.))
                                .cursor_text()
                                // ALLOW_LEFT_MOUSE_DOWN(text-caret): start text selection in enhanced checklist block
                                .on_mouse_down(MouseButton::Left, on_down)
                                .on_mouse_move(on_move)
                                .when(grounded.is_some(), |el| {
                                    el.hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_h.update(cx, |r, cx| {
                                                r.set_hovered_enhanced_bullet(
                                                    if *hovered { Some(idx) } else { None },
                                                    cx,
                                                );
                                            });
                                        })
                                })
                                .flex()
                                .flex_row()
                                .items_start()
                                .gap(rem(9.))
                                .child(
                                    div()
                                        .id(format!("enh-chk-box-{idx}"))
                                        .mt(rem(0.5))
                                        .ml(rem(-4.))
                                        .mr(rem(-4.))
                                        .w(rem(22.))
                                        .h(rem(22.))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_clickable({
                                            let root = root.clone();
                                            move |_, _, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.toggle_enhanced_checkbox(idx, cx);
                                                });
                                            }
                                        })
                                        .child(
                                            div()
                                                .w(rem(15.))
                                                .h(rem(15.))
                                                .rounded(rem(5.5))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .bg(rgba(if checked {
                                                    t_copy.text_secondary
                                                } else {
                                                    0x00000000
                                                }))
                                                .hover(|s| {
                                                    s.bg(rgba(if checked {
                                                        t_copy.text_secondary
                                                    } else {
                                                        t_copy.bg_active
                                                    }))
                                                })
                                                .border(px(if checked { 1.0 } else { 2.0 }))
                                                .border_color(rgba(if checked {
                                                    t_copy.text_secondary
                                                } else {
                                                    t_copy.border_strong
                                                }))
                                                .when(checked, |el| {
                                                    el.child(
                                                        svg()
                                                            .data(TODO_CHECK_SVG)
                                                            .w(rem(9.5))
                                                            .h(rem(9.5))
                                                            .text_color(rgba(t_copy.bg_elevated)),
                                                    )
                                                }),
                                        ),
                                )
                                .child(text_el)
                                .when(is_hovered, |el| {
                                    if let Some(q) = grounded {
                                        el.child(render_quote_popover(&t_copy, q))
                                    } else {
                                        el
                                    }
                                })
                                .into_any_element()
                        }
                        BlockKind::Event { checked } => {
                            let grounded = if is_enhancing {
                                None
                            } else {
                                enhanced_grounded.get(idx).and_then(|g| g.as_ref())
                            };
                            let is_hovered = hovered_bullet == Some(idx) && grounded.is_some();
                            let root_h = root.clone();
                            let mut row = div()
                                .id(format!("enh-evt-{idx}"))
                                .w_full()
                                .relative()
                                .pl(rem(if checked.is_some() {
                                    4.0 + b.indent as f32 * 20.0
                                } else {
                                    b.indent as f32 * 20.0
                                }))
                                .py(rem(2.))
                                .pr(rem(6.))
                                .rounded(rem(6.))
                                .cursor_text()
                                // ALLOW_LEFT_MOUSE_DOWN(text-caret): start text selection in enhanced event block
                                .on_mouse_down(MouseButton::Left, on_down)
                                .on_mouse_move(on_move)
                                .when(grounded.is_some(), |el| {
                                    el.hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_h.update(cx, |r, cx| {
                                                r.set_hovered_enhanced_bullet(
                                                    if *hovered { Some(idx) } else { None },
                                                    cx,
                                                );
                                            });
                                        })
                                })
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rem(6.));

                            if let Some(is_checked) = checked {
                                row = row.child(
                                    div()
                                        .id(format!("enh-evt-chk-{idx}"))
                                        .ml(rem(-4.))
                                        .mr(rem(-1.))
                                        .w(rem(22.))
                                        .h(rem(22.))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_clickable({
                                            let root = root.clone();
                                            move |_, _, cx| {
                                                let _ = root.update(cx, |r, cx| {
                                                    r.toggle_enhanced_checkbox(idx, cx);
                                                });
                                            }
                                        })
                                        .child(
                                            div()
                                                .w(rem(15.))
                                                .h(rem(15.))
                                                .rounded(rem(5.5))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .bg(rgba(if is_checked {
                                                    t_copy.text_secondary
                                                } else {
                                                    0x00000000
                                                }))
                                                .hover(|s| {
                                                    s.bg(rgba(if is_checked {
                                                        t_copy.text_secondary
                                                    } else {
                                                        t_copy.bg_active
                                                    }))
                                                })
                                                .border(px(if is_checked { 1.0 } else { 2.0 }))
                                                .border_color(rgba(if is_checked {
                                                    t_copy.text_secondary
                                                } else {
                                                    t_copy.border_strong
                                                }))
                                                .when(is_checked, |el| {
                                                    el.child(
                                                        svg()
                                                            .data(TODO_CHECK_SVG)
                                                            .w(rem(9.5))
                                                            .h(rem(9.5))
                                                            .text_color(rgba(t_copy.bg_elevated)),
                                                    )
                                                }),
                                        ),
                                );
                            }

                            row.child(text_el)
                                .child(render_event_chip(
                                    &t_copy,
                                    root.clone(),
                                    idx,
                                    true,
                                    b.schedule.as_ref(),
                                    sel_cols.is_some_and(|(_, e)| e >= b.text.chars().count()),
                                    fades,
                                ))
                                .when(!b.trailing_text.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .pl(rem(2.))
                                            .font_family(FONT_UI)
                                            .text_size(rem(14.5))
                                            .line_height(rem(22.))
                                            .text_color(rgba(t_copy.text_primary))
                                            .child(b.trailing_text.clone()),
                                    )
                                })
                                .when(is_hovered, |el| {
                                    if let Some(q) = grounded {
                                        el.child(render_quote_popover(&t_copy, q))
                                    } else {
                                        el
                                    }
                                })
                                .into_any_element()
                        }
                        BlockKind::Bullet => {
                            let grounded = if is_enhancing {
                                None
                            } else {
                                enhanced_grounded.get(idx).and_then(|g| g.as_ref())
                            };
                            let is_hovered = hovered_bullet == Some(idx) && grounded.is_some();
                            let root_h = root.clone();
                            div()
                                .id(format!("enh-bul-{idx}"))
                                .w_full()
                                .relative()
                                .pl(rem(4.0 + b.indent as f32 * 20.0))
                                .py(rem(1.5))
                                .pr(rem(6.))
                                .rounded(rem(6.))
                                .cursor_text()
                                // ALLOW_LEFT_MOUSE_DOWN(text-caret): start text selection in enhanced bullet block
                                .on_mouse_down(MouseButton::Left, on_down)
                                .on_mouse_move(on_move)
                                .when(grounded.is_some(), |el| {
                                    el.hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_h.update(cx, |r, cx| {
                                                r.set_hovered_enhanced_bullet(
                                                    if *hovered { Some(idx) } else { None },
                                                    cx,
                                                );
                                            });
                                        })
                                })
                                .flex()
                                .flex_row()
                                .items_start()
                                .gap(rem(9.))
                                .child(
                                    div()
                                        .mt(rem(7.))
                                        .w(rem(12.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .flex_shrink_0()
                                        .child(
                                            svg()
                                                .data(if b.indent == 0 {
                                                    BULLET_FILLED_SVG
                                                } else {
                                                    BULLET_RING_SVG
                                                })
                                                .w(rem(7.5))
                                                .h(rem(7.5))
                                                .text_color(rgba(t_copy.text_muted)),
                                        ),
                                )
                                .child(text_el)
                                .when(is_hovered, |el| {
                                    if let Some(q) = grounded {
                                        el.child(render_quote_popover(&t_copy, q))
                                    } else {
                                        el
                                    }
                                })
                                .into_any_element()
                        }
                        BlockKind::Paragraph => {
                            let grounded = if is_enhancing {
                                None
                            } else {
                                enhanced_grounded.get(idx).and_then(|g| g.as_ref())
                            };
                            let is_hovered = hovered_bullet == Some(idx) && grounded.is_some();
                            let root_h = root.clone();
                            div()
                                .id(format!("enh-par-{idx}"))
                                .w_full()
                                .relative()
                                .px(rem(4.))
                                .py(rem(1.5))
                                .rounded(rem(6.))
                                .cursor_text()
                                .flex()
                                .flex_row()
                                // ALLOW_LEFT_MOUSE_DOWN(text-caret): start text selection in enhanced paragraph block
                                .on_mouse_down(MouseButton::Left, on_down)
                                .on_mouse_move(on_move)
                                .when(grounded.is_some(), |el| {
                                    el.hover(|s| s.bg(rgba(t_copy.bg_hover)))
                                        .on_hover(move |hovered, _, cx| {
                                            let _ = root_h.update(cx, |r, cx| {
                                                r.set_hovered_enhanced_bullet(
                                                    if *hovered { Some(idx) } else { None },
                                                    cx,
                                                );
                                            });
                                        })
                                })
                                .child(text_el)
                                .when(is_hovered, |el| {
                                    if let Some(q) = grounded {
                                        el.child(render_quote_popover(&t_copy, q))
                                    } else {
                                        el
                                    }
                                })
                                .into_any_element()
                        }
                    }
                }),
        )
        .when(bottom_spacer_rem > 0.5, |el| {
            el.child(div().w_full().h(rem(bottom_spacer_rem)).flex_shrink_0())
        })
        .into_any_element()
}

fn render_quote_popover(t: &Theme, q: &crate::enhance::GroundedQuote) -> AnyElement {
    deferred(
        div()
            .id("grounded-quote-tooltip")
            .absolute()
            .top_full()
            .left(rem(20.))
            .mt(rem(4.))
            .max_w(rem(420.))
            .px(rem(10.))
            .py(rem(8.))
            .rounded(rem(9.))
            .bg(rgba(t.bg_canvas))
            .border_1()
            .border_color(rgba(t.border_strong))
            .shadow(vec![t.shadow_lg()])
            .flex()
            .flex_col()
            .gap(rem(3.))
            .child(
                div()
                    .font_family(FONT_UI)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(rem(11.))
                    .text_color(rgba(t.text_muted))
                    .child(format!("{} · {}", q.speaker, q.timestamp)),
            )
            .child(
                div()
                    .font_family(FONT_UI)
                    .text_size(rem(12.))
                    .line_height(rem(16.5))
                    .text_color(rgba(t.text_primary))
                    .child(format!("“{}”", q.quote)),
            ),
    )
    .with_priority(1080)
    .into_any_element()
}

/// Inline muted `@[date]` container sitting directly beside an Event block's title.
/// Exact same `14.5px` / `22px` baseline as surrounding note text; transparent when idle,
/// smoothly fades to `bg_hover` on hover, and opens the compact Notion-style Calendar popover on click.
fn render_event_chip(
    t: &Theme,
    root: WeakEntity<RootView>,
    block_idx: usize,
    is_enhanced: bool,
    schedule: Option<&EventSchedule>,
    is_selected: bool,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let today = chrono::Local::now().date_naive();
    let label = match schedule {
        Some(s) => format!("@{}", s.format_chip(today)),
        None => "@date".to_string(),
    };
    let chip_key = format!(
        "evt-chip-{}-{block_idx}",
        if is_enhanced { "enh" } else { "raw" }
    );
    let hov = fades.get(&chip_key).copied().unwrap_or(0.0);
    let bg = if is_selected {
        t.selection
    } else {
        with_alpha(t.bg_hover, hov)
    };
    let fg = if is_selected {
        t.text_primary
    } else {
        lerp_rgb(t.text_muted, t.text_secondary, hov)
    };
    let root_h = root.clone();
    let key_h = chip_key.clone();

    div()
        .id(chip_key)
        .px(rem(4.))
        .rounded(rem(5.))
        .bg(rgba(bg))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .cursor_pointer()
        .on_hover(move |hovered, _, cx| {
            let _ = root_h.update(cx, |r, cx| {
                r.animate_fade(&key_h, if *hovered { 1.0 } else { 0.0 }, cx);
            });
        })
        .on_clickable(move |_, _, cx| {
            let _ = root.update(cx, |r, cx| {
                r.open_event_modal_for_current_note_block(block_idx, is_enhanced, cx);
            });
        })
        .child(
            div()
                .font_family(FONT_UI)
                .text_size(rem(14.5))
                .line_height(rem(22.))
                .whitespace_nowrap()
                .text_color(rgba(fg))
                .child(label),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_from_lines(lines: &[&str]) -> NoteDoc {
        let blocks = lines
            .iter()
            .map(|line| NoteBlock {
                kind: BlockKind::Bullet,
                indent: 0,
                text: (*line).to_string(),
                trailing_text: String::new(),
                bold_ranges: Vec::new(),
                schedule: None,
            })
            .collect();
        NoteDoc {
            blocks,
            cursor_block: 0,
            cursor_col: 0,
            anchor: None,
        }
    }

    #[test]
    fn user_notes_index_handles_empty_and_short_inputs() {
        let empty_doc = doc_from_lines(&[]);
        let empty_idx = UserNotesIndex::new(&empty_doc);
        assert!(!empty_idx.matches("Quarterly planning"));
        assert!(!is_from_user_notes("Quarterly planning", &empty_doc));

        let short_doc = doc_from_lines(&["", "   ", "a", "!", "ok"]);
        let idx = UserNotesIndex::new(&short_doc);

        for (text, expected) in [
            ("", false),
            ("   ", false),
            ("a", false),
            ("!", false),
            ("OK!", true),         // exact normalized match on 2-char "ok"
            ("okay later", false), // "ok" has len < 4 so no substring match
        ] {
            assert_eq!(idx.matches(text), expected, "index mismatch for {text:?}");
            assert_eq!(
                is_from_user_notes(text, &short_doc),
                expected,
                "direct mismatch for {text:?}"
            );
        }
    }

    #[test]
    fn user_notes_index_matches_exact_and_substring_rules() {
        let doc = doc_from_lines(&["Q3 Roadmap", "api", "Launch checklist for beta"]);
        let idx = UserNotesIndex::new(&doc);

        let cases = [
            ("q3-roadmap!", true),                         // exact normalized match
            ("Discuss Q3 Roadmap priorities today", true), // cand contains u (len >= 4)
            ("Launch checklist", true),                    // u contains cand (len >= 4)
            ("api", true),                                 // exact 3-char match
            ("rapid api gateway", false),                  // u="api" len < 4, no substring match
            ("Completely unrelated note", false),
        ];

        for (text, expected) in cases {
            assert_eq!(idx.matches(text), expected, "index mismatch for {text:?}");
            assert_eq!(
                is_from_user_notes(text, &doc),
                expected,
                "direct mismatch for {text:?}"
            );
        }
    }

    #[test]
    fn user_notes_index_respects_65_percent_overlap_boundary() {
        // 20 distinct words in user note: 13/20 = 65% (match), 12/20 = 60% (no match)
        let user_note =
            "w01 w02 w03 w04 w05 w06 w07 w08 w09 w10 w11 w12 w13 w14 w15 w16 w17 w18 w19 w20";
        let doc = doc_from_lines(&[user_note]);
        let idx = UserNotesIndex::new(&doc);

        let exact_65 =
            "w01 w02 w03 w04 w05 w06 w07 w08 w09 w10 w11 w12 w13 x14 x15 x16 x17 x18 x19 x20";
        let below_65 =
            "w01 w02 w03 w04 w05 w06 w07 w08 w09 w10 w11 w12 x13 x14 x15 x16 x17 x18 x19 x20";

        assert!(idx.matches(exact_65));
        assert!(is_from_user_notes(exact_65, &doc));

        assert!(!idx.matches(below_65));
        assert!(!is_from_user_notes(below_65, &doc));

        // Smaller min_len boundary: 2/3 = 66.7% (match), 1/3 = 33.3% (no match)
        let small_doc = doc_from_lines(&["alpha beta gamma"]);
        let small_idx = UserNotesIndex::new(&small_doc);
        assert!(small_idx.matches("alpha beta delta"));
        assert!(is_from_user_notes("alpha beta delta", &small_doc));
        assert!(!small_idx.matches("alpha delta epsilon"));
        assert!(!is_from_user_notes("alpha delta epsilon", &small_doc));
    }

    fn make_block(kind: BlockKind, text: &str, indent: u8) -> NoteBlock {
        NoteBlock {
            kind,
            indent,
            text: text.to_string(),
            trailing_text: String::new(),
            bold_ranges: Vec::new(),
            schedule: None,
        }
    }

    fn make_large_blocks(count: usize) -> Vec<NoteBlock> {
        (0..count)
            .map(|i| {
                let kind = match i % 5 {
                    0 => BlockKind::Heading,
                    1 => BlockKind::Heading2,
                    2 => BlockKind::Checklist { checked: i % 2 == 0 },
                    3 => BlockKind::Bullet,
                    _ => BlockKind::Paragraph,
                };
                let indent = if matches!(kind, BlockKind::Bullet | BlockKind::Checklist { .. }) {
                    (i % 3) as u8
                } else {
                    0
                };
                make_block(
                    kind,
                    &format!("Block {i}: discussing quarterly roadmap milestones and action items"),
                    indent,
                )
            })
            .collect()
    }

    /// Reconstructs the exact rendered Y offset of every mounted block and total list height
    /// from the emitted segments and spacers, asserting it matches the unvirtualized layout.
    fn assert_plan_geometry_matches_unvirtualized(plan: &BlockEditorVirtualPlan) {
        let gap = BLOCK_EDITOR_ROW_GAP_REM;
        let mut cursor_y = 0.0_f32;
        let mut emitted_any = false;

        for seg in &plan.segments {
            if seg.spacer_before_rem > 0.5 {
                if emitted_any {
                    cursor_y += gap;
                }
                cursor_y += seg.spacer_before_rem;
                emitted_any = true;
            }
            for &(idx, expected_top, h) in &plan.layouts[seg.start..seg.end] {
                if emitted_any {
                    cursor_y += gap;
                }
                assert!(
                    (cursor_y - expected_top).abs() < 0.05,
                    "block {idx} top mismatch: reconstructed={cursor_y}, expected={expected_top}"
                );
                cursor_y += h;
                emitted_any = true;
            }
        }
        if plan.trailing_spacer_rem > 0.5 {
            if emitted_any {
                cursor_y += gap;
            }
            cursor_y += plan.trailing_spacer_rem;
        }
        assert!(
            (cursor_y - plan.total_list_h).abs() < 0.05,
            "total height mismatch: reconstructed={cursor_y}, expected={}",
            plan.total_list_h
        );
    }

    #[test]
    fn estimate_block_editor_height_respects_kinds_margins_and_wrapping() {
        let col_w = 610.0;
        let h1 = estimate_block_editor_height_rem(&make_block(BlockKind::Heading, "Title", 0), col_w);
        let h2 = estimate_block_editor_height_rem(&make_block(BlockKind::Heading2, "Sub", 0), col_w);
        let p = estimate_block_editor_height_rem(&make_block(BlockKind::Paragraph, "Short", 0), col_w);
        let b = estimate_block_editor_height_rem(&make_block(BlockKind::Bullet, "Short", 0), col_w);
        let c = estimate_block_editor_height_rem(
            &make_block(BlockKind::Checklist { checked: false }, "Short", 0),
            col_w,
        );
        let e = estimate_block_editor_height_rem(
            &make_block(BlockKind::Event { checked: Some(false) }, "Sync", 0),
            col_w,
        );

        assert!((h1 - (26.0 + 14.0)).abs() < 0.01);
        assert!((h2 - (23.0 + 9.0)).abs() < 0.01);
        assert!((p - 22.0).abs() < 0.01);
        assert!((b - 22.0).abs() < 0.01);
        assert!((c - 22.0).abs() < 0.01);
        assert!((e - 22.0).abs() < 0.01);

        let long_text = "word ".repeat(60); // 300 chars -> wraps across multiple lines
        let wrapped = estimate_block_editor_height_rem(
            &make_block(BlockKind::Paragraph, &long_text, 0),
            col_w,
        );
        assert!(wrapped > 66.0, "expected wrapped paragraph > 3 lines, got {wrapped}");

        let indented = estimate_block_editor_height_rem(
            &make_block(BlockKind::Bullet, &long_text, 4),
            col_w,
        );
        assert!(
            indented >= wrapped,
            "indented bullet ({indented}) should be at least as tall as unindented paragraph ({wrapped})"
        );
    }

    #[test]
    fn virtual_plan_slices_top_middle_bottom_and_preserves_spacer_math() {
        let blocks = make_large_blocks(1000);
        let cached = HashMap::new();
        let col_w = 610.0;
        let vp_h = 800.0;

        // Top of document (scroll_y = 0)
        let top_plan = compute_block_editor_virtual_plan(
            &blocks,
            &cached,
            col_w,
            0.0,
            vp_h,
            BLOCK_EDITOR_OVERSCAN_REM,
            &[],
        );
        assert_eq!(top_plan.vis_start, 0);
        assert!(top_plan.vis_end < 100, "top slice should stay small, got {}", top_plan.vis_end);
        assert_eq!(top_plan.segments.len(), 1);
        assert_eq!(top_plan.segments[0].spacer_before_rem, 0.0);
        assert!(top_plan.trailing_spacer_rem > 0.0);
        assert_plan_geometry_matches_unvirtualized(&top_plan);

        // Middle of document
        let mid_scroll = top_plan.total_list_h * 0.5;
        let mid_plan = compute_block_editor_virtual_plan(
            &blocks,
            &cached,
            col_w,
            mid_scroll,
            vp_h,
            BLOCK_EDITOR_OVERSCAN_REM,
            &[],
        );
        assert!(mid_plan.vis_start > 100);
        assert!(mid_plan.vis_end < 900);
        assert_eq!(mid_plan.segments.len(), 1);
        assert!(mid_plan.segments[0].spacer_before_rem > 0.0);
        assert!(mid_plan.trailing_spacer_rem > 0.0);
        assert_plan_geometry_matches_unvirtualized(&mid_plan);

        // Bottom of document
        let bottom_scroll = (top_plan.total_list_h - vp_h).max(0.0);
        let bottom_plan = compute_block_editor_virtual_plan(
            &blocks,
            &cached,
            col_w,
            bottom_scroll,
            vp_h,
            BLOCK_EDITOR_OVERSCAN_REM,
            &[],
        );
        assert_eq!(bottom_plan.vis_end, 1000);
        assert!(bottom_plan.vis_start > 850);
        assert_eq!(bottom_plan.trailing_spacer_rem, 0.0);
        assert_plan_geometry_matches_unvirtualized(&bottom_plan);
    }

    #[test]
    fn virtual_plan_first_frame_zero_viewport_falls_back_to_min_height() {
        let blocks = make_large_blocks(200);
        let cached = HashMap::new();
        let plan_zero = compute_block_editor_virtual_plan(
            &blocks,
            &cached,
            610.0,
            0.0,
            0.0,
            BLOCK_EDITOR_OVERSCAN_REM,
            &[],
        );
        let plan_min = compute_block_editor_virtual_plan(
            &blocks,
            &cached,
            610.0,
            0.0,
            BLOCK_EDITOR_MIN_VIEWPORT_REM,
            BLOCK_EDITOR_OVERSCAN_REM,
            &[],
        );
        assert_eq!(plan_zero.vis_start, plan_min.vis_start);
        assert_eq!(plan_zero.vis_end, plan_min.vis_end);
        assert!(plan_zero.mounted_count() > 20);
    }

    #[test]
    fn virtual_plan_keeps_pinned_blocks_mounted_without_expanding_window() {
        let blocks = make_large_blocks(1000);
        let cached = HashMap::new();
        let mid_scroll = 15_000.0;

        // Pin a focused block near the top (idx 5) and a search match near the bottom (idx 990)
        let plan = compute_block_editor_virtual_plan(
            &blocks,
            &cached,
            610.0,
            mid_scroll,
            800.0,
            BLOCK_EDITOR_OVERSCAN_REM,
            &[5, 990],
        );
        assert!(plan.contains(5), "pinned block before viewport must be mounted");
        assert!(plan.contains(990), "pinned block after viewport must be mounted");
        assert!(!plan.contains(100), "unpinned off-screen block must stay unmounted");
        assert_eq!(plan.segments.len(), 3);
        assert!(
            plan.mounted_count() < 100,
            "mounted count must remain bounded even with far-away pinned blocks, got {}",
            plan.mounted_count()
        );
        assert_plan_geometry_matches_unvirtualized(&plan);
    }

    #[test]
    fn update_block_row_height_cache_enforces_threshold_and_minimum() {
        let mut heights = HashMap::new();
        // Difference <= 0.5 rem -> no-op
        assert!(!update_block_row_height_cache(&mut heights, 3, 22.3, 0.0, 22.0));
        assert!(heights.is_empty());

        // Measured height <= 8.0 rem -> ignored
        assert!(!update_block_row_height_cache(&mut heights, 3, 4.0, 0.0, 22.0));
        assert!(heights.is_empty());

        // Difference > 0.5 rem -> written with extra margin included
        assert!(update_block_row_height_cache(&mut heights, 3, 44.0, 14.0, 40.0));
        assert_eq!(heights.get(&3).copied(), Some(58.0));
    }

    #[test]
    fn thousand_block_document_keeps_mounted_count_bounded_across_scroll() {
        let blocks = make_large_blocks(1000);
        let mut cached = HashMap::new();
        // Simulate several measured multi-line blocks
        cached.insert(10, 88.0);
        cached.insert(500, 110.0);

        let vp_h = 800.0;
        let window_h = vp_h + 2.0 * BLOCK_EDITOR_OVERSCAN_REM; // 1700 rem
        // Shortest possible block is 22 rem + 3 rem gap = 25 rem -> max ~70 blocks in 1700 rem
        let max_expected = (window_h / 25.0).ceil() as usize + 4;

        for scroll_y in [0.0, 2_500.0, 10_000.0, 20_000.0, 30_000.0] {
            let plan = compute_block_editor_virtual_plan(
                &blocks,
                &cached,
                610.0,
                scroll_y,
                vp_h,
                BLOCK_EDITOR_OVERSCAN_REM,
                &[0],
            );
            assert!(
                plan.mounted_count() <= max_expected,
                "at scroll_y={scroll_y}, mounted {} blocks > bound {max_expected}",
                plan.mounted_count()
            );
            assert_plan_geometry_matches_unvirtualized(&plan);
        }
    }

    #[test]
    fn virtual_plan_handles_empty_doc_and_offset_and_search_helpers() {
        let empty_plan = compute_block_editor_virtual_plan(
            &[],
            &HashMap::new(),
            610.0,
            0.0,
            800.0,
            BLOCK_EDITOR_OVERSCAN_REM,
            &[0],
        );
        assert_eq!(empty_plan.mounted_count(), 0);
        assert!(empty_plan.segments.is_empty());
        assert_eq!(empty_plan.trailing_spacer_rem, 0.0);

        let mut doc = doc_from_lines(&["Alpha intro", "Beta roadmap", "Gamma follow-up"]);
        doc.blocks[2].trailing_text = "after-date note".to_string();
        assert_eq!(find_first_note_search_match(&doc, ""), None);
        assert_eq!(find_first_note_search_match(&doc, "ROADMAP"), Some(1));
        assert_eq!(find_first_note_search_match(&doc, "after-date"), Some(2));
        assert_eq!(find_first_note_search_match(&doc, "missing"), None);

        let mut cached = HashMap::new();
        cached.insert(0, 50.0);
        let (top0, h0) = estimate_block_editor_offset_rem(&doc.blocks, &cached, 610.0, 0).unwrap();
        let (top1, h1) = estimate_block_editor_offset_rem(&doc.blocks, &cached, 610.0, 1).unwrap();
        assert_eq!(top0, 0.0);
        assert_eq!(h0, 50.0);
        assert_eq!(top1, 50.0 + BLOCK_EDITOR_ROW_GAP_REM);
        assert!((h1 - 22.0).abs() < 0.01);
        assert_eq!(estimate_block_editor_offset_rem(&doc.blocks, &cached, 610.0, 99), None);
    }
}



