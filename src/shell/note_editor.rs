//! Live Granola/Notion-style block editor for meeting rough notes.
//! Supports `# ` headings (with faint `#` gutter marker), `- ` bullets,
//! `[] ` Peeklet-styled interactive checkboxes, plain paragraphs,
//! keyboard + mouse drag text highlighting, and copy/cut/paste.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Font, FontFeatures, FontStyle, FontWeight, Hsla, MouseButton, ShapedLine,
    TextRun, WeakEntity, Window, canvas, deferred, div, fill, point, prelude::*, px, rgba,
    size as gpui_size, svg,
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

/// Convert a screen X coordinate inside block `block_idx` into the exact character column.
pub fn col_for_x_in_block(
    window: &mut Window,
    text: &str,
    is_heading: bool,
    local_x: f32,
) -> usize {
    if text.is_empty() || local_x <= 0.0 {
        return 0;
    }
    let scale = window.rem_size().as_f32() / 16.0;
    let size = (if is_heading { 16.0 } else { 14.5 }) * scale;
    let weight = if is_heading {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::NORMAL
    };
    let shaped = shape_text_line(window, text, rgba(0xffffffff).into(), size, weight, FONT_UI);
    let byte_idx = shaped.closest_index_for_x(px(local_x)).min(text.len());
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
            if let Some(rest) = line.strip_prefix("# ") {
                blocks.push(NoteBlock {
                    kind: BlockKind::Heading,
                    indent: 0,
                    text: rest.to_string(),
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
    block_text_bounds: Rc<RefCell<HashMap<usize, (f32, f32, f32)>>>,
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
                    let _ = root.update(cx, |r, cx| {
                        r.begin_note_block_select(idx, click_x, double_click, shift, window, cx);
                    });
                    cx.stop_propagation();
                }
            };

            let on_block_move = {
                let root = root.clone();
                move |ev: &gpui::MouseMoveEvent, window: &mut gpui::Window, cx: &mut gpui::App| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        let move_x = ev.position.x.as_f32();
                        let _ = root.update(cx, |r, cx| {
                            r.drag_extend_note_select(idx, move_x, window, cx);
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
        .min_w(px(0.))
        .min_h(line_h)
        .flex()
        .items_center()
        // Paint selection highlight BEHIND the uninterrupted text string (zero layout shift!)
        .when(sel_bytes.is_some(), |el| {
            let text_for_sel = text_owned.clone();
            let (s_byte, e_byte) = sel_bytes.unwrap();
            el.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let scale = window.rem_size().as_f32() / 16.0;
                        let shaped = shape_text_line(
                            window,
                            &text_for_sel,
                            rgba(0xffffffff).into(),
                            font_size_px * scale,
                            weight,
                            FONT_UI,
                        );
                        let x0 = shaped.x_for_index(s_byte);
                        let x1 = shaped.x_for_index(e_byte);
                        let w = (x1 - x0).max(px(6.0 * scale));
                        let rect = Bounds::new(
                            point(bounds.origin.x + x0, bounds.origin.y + px(1.0 * scale)),
                            gpui_size(w, (bounds.size.height - px(2.0 * scale)).max(px(4.0))),
                        );
                        window.paint_quad(fill(rect, rgba(sel_color)).corner_radii(px(3.0 * scale)));
                    },
                )
                .absolute()
                .inset_0(),
            )
        })
        // Single uninterrupted text node — characters NEVER shift or re-kern!
        .child(
            div()
                .w_full()
                .min_h(line_h)
                .flex()
                .items_center()
                .font_family(FONT_UI)
                .font_weight(weight)
                .text_size(font_size)
                .line_height(line_h)
                .text_color(rgba(if text.is_empty() { t.text_faint } else { color }))
                .child(if text.is_empty() && is_heading && caret_col.is_none() {
                    "Heading".to_string()
                } else {
                    text_owned.clone()
                }),
        )
        // Paint blinking caret ON TOP of the text at exact ShapedLine x_for_index (zero layout shift!)
        .when(has_overlay && caret_byte.is_some() && caret_visible && sel_bytes.is_none(), |el| {
            let text_for_caret = text_owned;
            let c_byte = caret_byte.unwrap();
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
                                font_size_px * scale,
                                weight,
                                FONT_UI,
                            );
                            shaped.x_for_index(c_byte)
                        };
                        let sf = window.scale_factor();
                        let caret_x = ((bounds.origin.x + x).as_f32() * sf).round() / sf;
                        let caret_w = (1.0 * sf).round().max(1.0) / sf;
                        let ch = px(caret_h_px * scale);
                        let cy = bounds.origin.y + (bounds.size.height - ch) * 0.5;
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

/// Renders the AI-Enhanced view (preserving the user's `# Headings`).
pub fn render_enhanced_view(t: &Theme, enhanced_markdown: &str) -> AnyElement {
    if enhanced_markdown.trim().is_empty() {
        return div()
            .w_full()
            .p(rem(20.))
            .rounded(rem(10.))
            .bg(rgba(t.bg_sunken))
            .border_1()
            .border_color(rgba(t.border_color))
            .flex()
            .flex_col()
            .gap(rem(6.))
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
                    .child("Jot down rough notes or `# Headers` during your meeting. When you enhance (Phase 3), Blurb will preserve your headers and expand them locally using the transcript."),
            )
            .into_any_element();
    }

    let doc = NoteDoc::from_markdown(enhanced_markdown);
    let t_copy = *t;

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(rem(8.))
        .children(doc.blocks.into_iter().map(|b| match b.kind {
            BlockKind::Heading => div()
                .mt(rem(8.))
                .font_family(FONT_UI)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(rem(16.))
                .text_color(rgba(t_copy.text_primary))
                .child(b.text)
                .into_any_element(),
            BlockKind::Bullet => div()
                .pl(rem(4.))
                .py(rem(2.))
                .px(rem(6.))
                .rounded(rem(6.))
                .hover(|s| s.bg(rgba(with_alpha(t_copy.accent, 0.14))))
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
                .child(
                    div()
                        .flex_1()
                        .font_family(FONT_UI)
                        .text_size(rem(14.5))
                        .line_height(rem(22.))
                        .text_color(rgba(t_copy.text_primary))
                        .child(b.text),
                )
                .into_any_element(),
            _ => div()
                .font_family(FONT_UI)
                .text_size(rem(14.5))
                .line_height(rem(22.))
                .text_color(rgba(t_copy.text_primary))
                .child(b.text)
                .into_any_element(),
        }))
        .into_any_element()
}
