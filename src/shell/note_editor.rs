//! Live Granola/Notion-style block editor for meeting rough notes.
//! Supports `# ` headings (with faint `#` gutter marker), `- ` bullets,
//! `[] ` Peeklet-styled interactive checkboxes, plain paragraphs,
//! keyboard + mouse drag text highlighting, and copy/cut/paste.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Font, FontFeatures, FontStyle, FontWeight, HighlightStyle, Hsla,
    MouseButton, ShapedLine, StyledText, TextRun, WeakEntity, Window, canvas, deferred, div, fill,
    point, prelude::*, px, rgba, size as gpui_size, svg,
};

use super::dropdown::{ENTRY_HEIGHT, PANEL_PADDING_X, PANEL_PADDING_Y};
use super::root::RootView;
use crate::icons::{ICON_SLASH_BULLET, ICON_SLASH_CHECKLIST, ICON_SLASH_HEADING};
use crate::theme::{FONT_MONO, FONT_UI, Theme, WEIGHT_MEDIUM, lerp_rgb, rem, with_alpha};

const BULLET_RING_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1em" height="1em" viewBox="0 0 24 24">
	<path d="M0 0h24v24H0z" fill="none" />
	<circle cx="12" cy="12" r="9.25" fill="none" stroke="currentColor" stroke-width="3.5" />
</svg>"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashCommand {
    Heading,
    BulletList,
    Checkbox,
}

impl SlashCommand {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Heading => "Heading",
            Self::BulletList => "Bullet List",
            Self::Checkbox => "Checkbox",
        }
    }

    pub fn icon(&self) -> &'static [u8] {
        match self {
            Self::Heading => ICON_SLASH_HEADING,
            Self::BulletList => ICON_SLASH_BULLET,
            Self::Checkbox => ICON_SLASH_CHECKLIST,
        }
    }

    pub fn filtered(query: &str) -> Vec<SlashCommand> {
        let q = query.trim().to_ascii_lowercase();
        let all = [Self::Heading, Self::BulletList, Self::Checkbox];
        if q.is_empty() {
            return all.to_vec();
        }
        all.into_iter()
            .filter(|cmd| cmd.label().to_ascii_lowercase().contains(&q))
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct SlashMenuState {
    pub block_idx: usize,
    pub slash_col: usize,
    pub selected: usize,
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
    is_heading: bool,
    local_x: f32,
    local_y: f32,
    wrap_width: f32,
) -> usize {
    if text.is_empty() {
        return 0;
    }
    let scale = window.rem_size().as_f32() / 16.0;
    let size = (if is_heading { 16.0 } else { 14.5 }) * scale;
    let line_h = (if is_heading { 24.0 } else { 22.0 }) * scale;
    let weight = if is_heading {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::NORMAL
    };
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
    Bullet,
    Checklist { checked: bool },
}

#[derive(Clone, Debug)]
pub struct NoteBlock {
    pub kind: BlockKind,
    pub indent: u8,
    pub text: String,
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
                blocks.push(NoteBlock {
                    kind: BlockKind::Heading,
                    indent: 0,
                    text: trimmed[hash_count + 1..].to_string(),
                });
            } else if let Some(rest) = trimmed
                .strip_prefix("[x] ")
                .or_else(|| trimmed.strip_prefix("[X] "))
            {
                blocks.push(NoteBlock {
                    kind: BlockKind::Checklist { checked: true },
                    indent,
                    text: rest.to_string(),
                });
            } else if let Some(rest) = trimmed.strip_prefix("[ ] ") {
                blocks.push(NoteBlock {
                    kind: BlockKind::Checklist { checked: false },
                    indent,
                    text: rest.to_string(),
                });
            } else if let Some(rest) = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
            {
                blocks.push(NoteBlock {
                    kind: BlockKind::Bullet,
                    indent,
                    text: rest.to_string(),
                });
            } else {
                blocks.push(NoteBlock {
                    kind: BlockKind::Paragraph,
                    indent: 0,
                    text: line.to_string(),
                });
            }
        }
        if blocks.is_empty() {
            blocks.push(NoteBlock {
                kind: BlockKind::Paragraph,
                indent: 0,
                text: String::new(),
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

    pub fn to_markdown(&self) -> String {
        self.blocks
            .iter()
            .map(|b| {
                let pad = "  ".repeat(b.indent as usize);
                match b.kind {
                    BlockKind::Paragraph => b.text.clone(),
                    BlockKind::Heading => format!("# {}", b.text),
                    BlockKind::Bullet => format!("{pad}- {}", b.text),
                    BlockKind::Checklist { checked: true } => format!("{pad}[x] {}", b.text),
                    BlockKind::Checklist { checked: false } => format!("{pad}[ ] {}", b.text),
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[allow(dead_code)]
    pub fn anchor_headers(&self) -> Vec<String> {
        self.blocks
            .iter()
            .filter(|b| b.kind == BlockKind::Heading && !b.text.trim().is_empty())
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
        if sb == eb {
            let b = self.blocks.get(sb)?;
            let s = Self::byte_index_at(&b.text, sc);
            let e = Self::byte_index_at(&b.text, ec);
            return Some(b.text[s..e].to_string());
        }
        let mut parts = Vec::new();
        for idx in sb..=eb {
            let Some(b) = self.blocks.get(idx) else {
                continue;
            };
            if idx == sb {
                let s = Self::byte_index_at(&b.text, sc);
                parts.push(b.text[s..].to_string());
            } else if idx == eb {
                let e = Self::byte_index_at(&b.text, ec);
                parts.push(b.text[..e].to_string());
            } else {
                parts.push(b.text.clone());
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
        b.kind = match cmd {
            SlashCommand::Heading => BlockKind::Heading,
            SlashCommand::BulletList => BlockKind::Bullet,
            SlashCommand::Checkbox => BlockKind::Checklist { checked: false },
        };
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
            if let BlockKind::Checklist { checked } = &mut b.kind {
                *checked = !*checked;
                return true;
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
            BlockKind::Heading | BlockKind::Paragraph => 0,
        };
        let next_kind = match cur.kind {
            BlockKind::Bullet => BlockKind::Bullet,
            BlockKind::Checklist { .. } => BlockKind::Checklist { checked: false },
            BlockKind::Heading | BlockKind::Paragraph => BlockKind::Paragraph,
        };
        self.cursor_block += 1;
        self.cursor_col = 0;
        self.blocks.insert(
            self.cursor_block,
            NoteBlock {
                kind: next_kind,
                indent: next_indent,
                text: tail,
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

#[allow(clippy::too_many_arguments)]
pub fn render_block_editor(
    t: &Theme,
    root: WeakEntity<RootView>,
    doc: &NoteDoc,
    is_editor_focused: bool,
    caret_visible: bool,
    fades: &HashMap<String, f32>,
    block_text_bounds: Rc<RefCell<HashMap<usize, (f32, f32, f32, f32)>>>,
    slash_menu: Option<&SlashMenuState>,
) -> AnyElement {
    let t_copy = *t;

    div()
        .id("note-block-editor")
        .w_full()
        .flex()
        .flex_col()
        .gap(rem(3.))
        .children(doc.blocks.iter().enumerate().map(|(idx, block)| {
            let is_active = is_editor_focused && idx == doc.cursor_block;
            let sel_cols = doc.block_selection_cols(idx);
            let bounds_for_paint = block_text_bounds.clone();
            let text_inner = render_block_text(
                &block.text,
                is_active.then_some(doc.cursor_col),
                sel_cols,
                caret_visible,
                block.kind == BlockKind::Heading,
                matches!(block.kind, BlockKind::Checklist { checked: true }),
                &t_copy,
            );
            // Record `(origin_x, top_y, bottom_y)` for pixel-accurate hit-testing even when
            // dragging into the outer margins.
            let text_with_caret = div()
                .relative()
                .flex_1()
                .min_w(px(0.))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, _, _| {
                            bounds_for_paint.borrow_mut().insert(
                                idx,
                                (
                                    bounds.origin.x.as_f32(),
                                    bounds.top().as_f32(),
                                    bounds.size.width.as_f32(),
                                    bounds.bottom().as_f32(),
                                ),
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
                });

            let indent_levels = block.indent as usize;
            let indent_px = indent_levels as f32 * 20.0;
            let prev_indent = idx
                .checked_sub(1)
                .and_then(|p| doc.blocks.get(p))
                .map(|b| b.indent as usize)
                .unwrap_or(0);
            let next_indent = doc
                .blocks
                .get(idx + 1)
                .map(|b| b.indent as usize)
                .unwrap_or(0);

            let block_el: AnyElement = match block.kind {
                BlockKind::Heading => div()
                    .id(format!("block-{idx}"))
                    .relative()
                    .w_full()
                    .mt(rem(10.))
                    .mb(rem(2.))
                    .flex()
                    .flex_row()
                    .items_start()
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, on_block_down)
                    .on_mouse_move(on_block_move)
                    .child(
                        div()
                            .absolute()
                            .left(rem(-22.))
                            .top(rem(2.))
                            .font_family(FONT_MONO)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(rem(14.))
                            .text_color(rgba(t_copy.text_faint))
                            .child("#"),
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
                    let bg_col = lerp_rgb(unchecked_bg, t_copy.accent, check_k);
                    let border_col = lerp_rgb(t_copy.border_strong, t_copy.accent, check_k);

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
                        .on_mouse_down(MouseButton::Left, on_block_down)
                        .on_mouse_move(on_block_move)
                        .children((0..indent_levels).map(|lvl| {
                            let top_ext = if prev_indent > lvl { -3.5 } else { 0.0 };
                            let bot_ext = if next_indent > lvl { -3.5 } else { 0.0 };
                            div()
                                .absolute()
                                .left(rem(9.0 + lvl as f32 * 20.0))
                                .top(rem(top_ext))
                                .bottom(rem(bot_ext))
                                .w(px(1.5))
                                .bg(rgba(t_copy.border_color))
                        }))
                        .child(
                            div()
                                .id(format!("chk-{idx}"))
                                .mt(rem(4.))
                                .w(rem(15.))
                                .h(rem(15.))
                                .rounded(rem(4.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .bg(rgba(bg_col))
                                .border_1()
                                .border_color(rgba(border_col))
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
                                .on_mouse_down(MouseButton::Left, {
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| {
                                            r.toggle_note_checkbox(idx, cx)
                                        });
                                        cx.stop_propagation();
                                    }
                                })
                                .when(check_k > 0.01, |el| {
                                    el.child(
                                        svg()
                                            .data(TODO_CHECK_SVG)
                                            .w(rem(11.))
                                            .h(rem(11.))
                                            .opacity(check_k)
                                            .text_color(rgba(t_copy.bg_elevated)),
                                    )
                                }),
                        )
                        .child(text_with_caret)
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
                    .on_mouse_down(MouseButton::Left, on_block_down)
                    .on_mouse_move(on_block_move)
                    .children((0..indent_levels).map(|lvl| {
                        let top_ext = if prev_indent > lvl { -3.5 } else { 0.0 };
                        let bot_ext = if next_indent > lvl { -3.5 } else { 0.0 };
                        div()
                            .absolute()
                            .left(rem(9.0 + lvl as f32 * 20.0))
                            .top(rem(top_ext))
                            .bottom(rem(bot_ext))
                            .w(px(1.5))
                            .bg(rgba(t_copy.border_color))
                    }))
                    .child(
                        div()
                            .mt(rem(9.))
                            .w(rem(12.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(
                                svg()
                                    .data(BULLET_RING_SVG)
                                    .w(rem(8.))
                                    .h(rem(8.))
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
                    .on_mouse_down(MouseButton::Left, on_block_down)
                    .on_mouse_move(on_block_move)
                    .child(text_with_caret)
                    .into_any_element(),
            };

            if let Some(popup) = slash_popup {
                div()
                    .relative()
                    .w_full()
                    .child(block_el)
                    .child(popup)
                    .into_any_element()
            } else {
                block_el
            }
        }))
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
                    .bg(rgba(if is_sel { t_copy.bg_hover } else { 0x00000000 }))
                    .hover(|s| s.bg(rgba(t_copy.bg_hover)))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(8.))
                    .on_mouse_down(MouseButton::Left, {
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.execute_slash_command(cmd, cx));
                            cx.stop_propagation();
                        }
                    })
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
                    )
            })),
    )
    .with_priority(980)
    .into_any_element()
}

fn render_block_text(
    text: &str,
    caret_col: Option<usize>,
    selection_cols: Option<(usize, usize)>,
    caret_visible: bool,
    is_heading: bool,
    is_checked: bool,
    t: &Theme,
) -> AnyElement {
    let font_size_px = if is_heading { 16.0 } else { 14.5 };
    let line_h_px = if is_heading { 24.0 } else { 22.0 };
    let caret_h_px = if is_heading { 18.0 } else { 16.0 };
    let font_size = rem(font_size_px);
    let line_h = rem(line_h_px);
    let weight = if is_heading {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::NORMAL
    };
    let color = if is_checked {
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
            let display_text = if text.is_empty() && is_heading && caret_col.is_none() {
                "Heading".to_string()
            } else {
                text_owned.clone()
            };
            let text_content: AnyElement = if let Some((s_byte, e_byte)) = sel_bytes {
                if s_byte < e_byte && e_byte <= display_text.len() {
                    let hl_style = HighlightStyle {
                        background_color: Some(rgba(sel_color).into()),
                        ..Default::default()
                    };
                    StyledText::new(display_text)
                        .with_highlights(vec![(s_byte..e_byte, hl_style)])
                        .into_any_element()
                } else {
                    div().child(display_text).into_any_element()
                }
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

/// Renders the Enhanced Notes view with live streaming, checklists, Copy/Regenerate buttons,
/// identical click-drag `ShapedLine` text selection (`Ctrl+A` / `Ctrl+C`),
/// and 100% verbatim transcript quote hover cards powered by `crate::enhance::ground_bullet`.
#[allow(clippy::too_many_arguments)]
pub fn render_enhanced_view(
    t: &Theme,
    root: WeakEntity<RootView>,
    enhanced_markdown: &str,
    enhanced_doc: &NoteDoc,
    enhanced_bounds: Rc<RefCell<HashMap<usize, (f32, f32, f32, f32)>>>,
    segments: &[crate::persist::TranscriptSegment],
    is_enhancing: bool,
    status_text: Option<&str>,
    hovered_bullet: Option<usize>,
) -> AnyElement {
    let t_copy = *t;

    if enhanced_markdown.trim().is_empty() && !is_enhancing {
        return div()
            .w_full()
            .p(rem(18.))
            .rounded(rem(12.))
            .bg(rgba(t.bg_sunken))
            .border_1()
            .border_color(rgba(t.border_color))
            .flex()
            .flex_col()
            .items_start()
            .gap(rem(8.))
            .child(
                div()
                    .font_family(FONT_UI)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(rem(14.))
                    .text_color(rgba(t.text_primary))
                    .child("Not enhanced yet"),
            )
            .child(
                div()
                    .font_family(FONT_UI)
                    .text_size(rem(13.))
                    .text_color(rgba(t.text_muted))
                    .child("Blurb preserves your `# Headers` and expands your rough jottings locally using the transcript."),
            )
            .when_some(status_text, |el, st| {
                el.child(
                    div()
                        .font_family(FONT_UI)
                        .text_size(rem(12.))
                        .text_color(rgba(t.text_secondary))
                        .child(st.to_string()),
                )
            })
            .child(
                div()
                    .id("enhance-now-btn")
                    .mt(rem(4.))
                    .h(rem(30.))
                    .px(rem(14.))
                    .rounded(rem(8.))
                    .bg(rgba(t.accent))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(FONT_UI)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(rem(12.5))
                    .text_color(rgba(t.bg_elevated))
                    .on_mouse_down(MouseButton::Left, {
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.start_enhancement(cx));
                            cx.stop_propagation();
                        }
                    })
                    .child("Enhance notes"),
            )
            .into_any_element();
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(rem(3.))
        // Subtle top bar: status + Copy / Regenerate / Stop
        .child(
            div()
                .mb(rem(4.))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rem(8.))
                .child(
                    div()
                        .font_family(FONT_UI)
                        .text_size(rem(12.))
                        .text_color(rgba(t.text_muted))
                        .child(if let Some(st) = status_text.filter(|s| !s.is_empty()) {
                            st.to_string()
                        } else if is_enhancing {
                            "Enhancing locally…".to_string()
                        } else {
                            "Hover a bullet to view its verbatim transcript quote".to_string()
                        }),
                )
                .child(if is_enhancing {
                    div()
                        .id("enhance-stop-btn")
                        .h(rem(24.))
                        .px(rem(10.))
                        .rounded(rem(7.))
                        .bg(rgba(t.bg_sunken))
                        .border_1()
                        .border_color(rgba(t.border_color))
                        .hover(|s| s.bg(rgba(t.bg_hover)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .font_family(FONT_UI)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(rem(11.5))
                        .text_color(rgba(t.error))
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| r.cancel_enhancement(cx));
                                cx.stop_propagation();
                            }
                        })
                        .child("Stop")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(6.))
                        .child(
                            div()
                                .id("enhance-copy-btn")
                                .h(rem(24.))
                                .px(rem(10.))
                                .rounded(rem(7.))
                                .bg(rgba(t.bg_sunken))
                                .border_1()
                                .border_color(rgba(t.border_color))
                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .font_family(FONT_UI)
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(rem(11.5))
                                .text_color(rgba(t.text_secondary))
                                .on_mouse_down(MouseButton::Left, {
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| r.copy_enhanced_notes(cx));
                                        cx.stop_propagation();
                                    }
                                })
                                .child("Copy"),
                        )
                        .child(
                            div()
                                .id("enhance-regen-btn")
                                .h(rem(24.))
                                .px(rem(10.))
                                .rounded(rem(7.))
                                .bg(rgba(t.bg_sunken))
                                .border_1()
                                .border_color(rgba(t.border_color))
                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .font_family(FONT_UI)
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(rem(11.5))
                                .text_color(rgba(t.text_secondary))
                                .on_mouse_down(MouseButton::Left, {
                                    let root = root.clone();
                                    move |_, _, cx| {
                                        let _ = root.update(cx, |r, cx| r.start_enhancement(cx));
                                        cx.stop_propagation();
                                    }
                                })
                                .child("Regenerate"),
                        )
                        .into_any_element()
                }),
        )
        .children(
            enhanced_doc
                .blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| !(b.kind == BlockKind::Paragraph && b.text.trim().is_empty()))
                .enumerate()
                .map(|(vis_idx, (idx, b))| {
                    let sel_cols = enhanced_doc.block_selection_cols(idx);
                    let is_heading = b.kind == BlockKind::Heading;
                    let is_checked = matches!(b.kind, BlockKind::Checklist { checked: true });
                    let bounds_ref = enhanced_bounds.clone();

                    let text_el = div()
                        .relative()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, _, _| {
                                    bounds_ref.borrow_mut().insert(
                                        idx,
                                        (
                                            bounds.origin.x.as_f32(),
                                            bounds.origin.y.as_f32(),
                                            bounds.size.width.as_f32(),
                                            (bounds.origin.y + bounds.size.height).as_f32(),
                                        ),
                                    );
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .child(render_block_text(
                            &b.text,
                            None,
                            sel_cols,
                            false,
                            is_heading,
                            is_checked,
                            &t_copy,
                        ));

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
                            .when(vis_idx > 0, |el| el.mt(rem(12.)))
                            .mb(rem(2.))
                            .cursor_text()
                            .flex()
                            .flex_row()
                            .on_mouse_down(MouseButton::Left, on_down)
                            .on_mouse_move(on_move)
                            .child(text_el)
                            .into_any_element(),
                        BlockKind::Checklist { checked } => {
                            let grounded = if is_enhancing {
                                None
                            } else {
                                crate::enhance::ground_bullet(&b.text, segments)
                            };
                            let is_hovered = hovered_bullet == Some(idx) && grounded.is_some();
                            let root_h = root.clone();
                            div()
                                .id(format!("enh-chk-{idx}"))
                                .relative()
                                .pl(rem(4.0 + b.indent as f32 * 20.0))
                                .py(rem(1.5))
                                .pr(rem(6.))
                                .rounded(rem(6.))
                                .cursor_text()
                                .on_mouse_down(MouseButton::Left, on_down)
                                .on_mouse_move(on_move)
                                .when(grounded.is_some(), |el| {
                                    el.hover(|s| s.bg(rgba(with_alpha(t_copy.accent, 0.14))))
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
                                        .mt(rem(4.))
                                        .w(rem(14.))
                                        .h(rem(14.))
                                        .rounded(rem(4.))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .bg(rgba(if checked {
                                            t_copy.accent
                                        } else {
                                            0x00000000
                                        }))
                                        .border_1()
                                        .border_color(rgba(if checked {
                                            t_copy.accent
                                        } else {
                                            t_copy.border_strong
                                        }))
                                        .when(checked, |el| {
                                            el.child(
                                                svg()
                                                    .data(TODO_CHECK_SVG)
                                                    .w(rem(10.))
                                                    .h(rem(10.))
                                                    .text_color(rgba(t_copy.bg_elevated)),
                                            )
                                        }),
                                )
                                .child(text_el)
                                .when(is_hovered, |el| {
                                    if let Some(q) = grounded {
                                        el.child(render_quote_popover(&t_copy, &q))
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
                                crate::enhance::ground_bullet(&b.text, segments)
                            };
                            let is_hovered = hovered_bullet == Some(idx) && grounded.is_some();
                            let root_h = root.clone();
                            div()
                                .id(format!("enh-bul-{idx}"))
                                .relative()
                                .pl(rem(4.0 + b.indent as f32 * 20.0))
                                .py(rem(1.5))
                                .pr(rem(6.))
                                .rounded(rem(6.))
                                .cursor_text()
                                .on_mouse_down(MouseButton::Left, on_down)
                                .on_mouse_move(on_move)
                                .when(grounded.is_some(), |el| {
                                    el.hover(|s| s.bg(rgba(with_alpha(t_copy.accent, 0.14))))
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
                                        .mt(rem(9.))
                                        .w(rem(12.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .flex_shrink_0()
                                        .child(
                                            svg()
                                                .data(BULLET_RING_SVG)
                                                .w(rem(8.))
                                                .h(rem(8.))
                                                .text_color(rgba(t_copy.accent)),
                                        ),
                                )
                                .child(text_el)
                                .when(is_hovered, |el| {
                                    if let Some(q) = grounded {
                                        el.child(render_quote_popover(&t_copy, &q))
                                    } else {
                                        el
                                    }
                                })
                                .into_any_element()
                        }
                        BlockKind::Paragraph => div()
                            .id(format!("enh-par-{idx}"))
                            .cursor_text()
                            .flex()
                            .flex_row()
                            .on_mouse_down(MouseButton::Left, on_down)
                            .on_mouse_move(on_move)
                            .child(text_el)
                            .into_any_element(),
                    }
                }),
        )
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
            .bg(rgba(t.bg_elevated))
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
