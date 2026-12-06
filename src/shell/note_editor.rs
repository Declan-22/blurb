//! Live Granola/Notion-style block editor for meeting rough notes.
//! Supports `# ` headings (with faint `#` gutter marker), `- ` bullets,
//! `[] ` interactive checklists, and plain paragraphs.

use std::collections::HashMap;

use gpui::{AnyElement, FontWeight, MouseButton, WeakEntity, div, prelude::*, px, rgba, svg};

use super::root::RootView;
use crate::theme::{FONT_MONO, FONT_UI, Theme, lerp_rgb, rem, with_alpha};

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
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct NoteDoc {
    pub blocks: Vec<NoteBlock>,
    pub cursor_block: usize,
    pub cursor_col: usize,
}

impl NoteDoc {
    pub fn from_markdown(src: &str) -> Self {
        let mut blocks = Vec::new();
        for line in src.lines() {
            if let Some(rest) = line.strip_prefix("# ") {
                blocks.push(NoteBlock {
                    kind: BlockKind::Heading,
                    text: rest.to_string(),
                });
            } else if let Some(rest) = line.strip_prefix("[x] ").or_else(|| line.strip_prefix("[X] ")) {
                blocks.push(NoteBlock {
                    kind: BlockKind::Checklist { checked: true },
                    text: rest.to_string(),
                });
            } else if let Some(rest) = line.strip_prefix("[ ] ") {
                blocks.push(NoteBlock {
                    kind: BlockKind::Checklist { checked: false },
                    text: rest.to_string(),
                });
            } else if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                blocks.push(NoteBlock {
                    kind: BlockKind::Bullet,
                    text: rest.to_string(),
                });
            } else {
                blocks.push(NoteBlock {
                    kind: BlockKind::Paragraph,
                    text: line.to_string(),
                });
            }
        }
        if blocks.is_empty() {
            blocks.push(NoteBlock {
                kind: BlockKind::Paragraph,
                text: String::new(),
            });
        }
        let last = blocks.len() - 1;
        let col = blocks[last].text.chars().count();
        Self {
            blocks,
            cursor_block: last,
            cursor_col: col,
        }
    }

    pub fn to_markdown(&self) -> String {
        self.blocks
            .iter()
            .map(|b| match b.kind {
                BlockKind::Paragraph => b.text.clone(),
                BlockKind::Heading => format!("# {}", b.text),
                BlockKind::Bullet => format!("- {}", b.text),
                BlockKind::Checklist { checked: true } => format!("[x] {}", b.text),
                BlockKind::Checklist { checked: false } => format!("[ ] {}", b.text),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Ordered `# Headings` that the Phase 3 LLM must preserve in enhanced notes.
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

    pub fn focus_block_end(&mut self, idx: usize) {
        if idx < self.blocks.len() {
            self.cursor_block = idx;
            self.cursor_col = self.blocks[idx].text.chars().count();
        }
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
                text: String::new(),
            });
            self.cursor_block = 0;
            self.cursor_col = 0;
        }
        let b = &mut self.blocks[self.cursor_block];
        let byte_idx = Self::byte_index_at(&b.text, self.cursor_col);

        // Live block-type triggers on Space in a Paragraph:
        // `# ` -> Heading, `- ` / `* ` -> Bullet, `[] ` -> Checklist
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

    pub fn enter(&mut self) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        let cur = &mut self.blocks[self.cursor_block];
        // Pressing Enter on an empty bullet/checklist/heading reverts it to a Paragraph.
        if cur.text.is_empty() && cur.kind != BlockKind::Paragraph {
            cur.kind = BlockKind::Paragraph;
            return true;
        }

        let byte_idx = Self::byte_index_at(&cur.text, self.cursor_col);
        let tail = cur.text.split_off(byte_idx);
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
                text: tail,
            },
        );
        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.blocks.is_empty() {
            return false;
        }
        if self.cursor_col > 0 {
            let b = &mut self.blocks[self.cursor_block];
            let end = Self::byte_index_at(&b.text, self.cursor_col);
            let start = Self::byte_index_at(&b.text, self.cursor_col - 1);
            b.text.drain(start..end);
            self.cursor_col -= 1;
            return true;
        }
        // At column 0: first unwrap block styling to Paragraph.
        if self.blocks[self.cursor_block].kind != BlockKind::Paragraph {
            self.blocks[self.cursor_block].kind = BlockKind::Paragraph;
            return true;
        }
        // Merge with previous block if there is one.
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

    pub fn move_left(&mut self) {
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_block > 0 {
            self.cursor_block -= 1;
            self.cursor_col = self.blocks[self.cursor_block].text.chars().count();
        }
    }

    pub fn move_right(&mut self) {
        let len = self.blocks[self.cursor_block].text.chars().count();
        if self.cursor_col < len {
            self.cursor_col += 1;
        } else if self.cursor_block + 1 < self.blocks.len() {
            self.cursor_block += 1;
            self.cursor_col = 0;
        }
    }

    pub fn move_up(&mut self) {
        if self.cursor_block > 0 {
            self.cursor_block -= 1;
            let len = self.blocks[self.cursor_block].text.chars().count();
            self.cursor_col = self.cursor_col.min(len);
        }
    }

    pub fn move_down(&mut self) {
        if self.cursor_block + 1 < self.blocks.len() {
            self.cursor_block += 1;
            let len = self.blocks[self.cursor_block].text.chars().count();
            self.cursor_col = self.cursor_col.min(len);
        }
    }

    pub fn move_home(&mut self) {
        self.cursor_col = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor_col = self.blocks[self.cursor_block].text.chars().count();
    }
}

pub fn render_block_editor(
    t: &Theme,
    root: WeakEntity<RootView>,
    doc: &NoteDoc,
    is_editor_focused: bool,
    fades: &HashMap<String, f32>,
) -> AnyElement {
    let t_copy = *t;

    div()
        .id("note-block-editor")
        .w_full()
        .flex()
        .flex_col()
        .gap(rem(6.))
        .children(doc.blocks.iter().enumerate().map(|(idx, block)| {
            let is_active = is_editor_focused && idx == doc.cursor_block;
            let text_with_caret = render_block_text(
                &block.text,
                is_active.then_some(doc.cursor_col),
                block.kind == BlockKind::Heading,
                matches!(block.kind, BlockKind::Checklist { checked: true }),
                &t_copy,
            );

            match block.kind {
                BlockKind::Heading => div()
                    .id(format!("block-{idx}"))
                    .relative()
                    .w_full()
                    .mt(rem(10.))
                    .mb(rem(2.))
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, {
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.focus_note_block(idx, cx));
                            cx.stop_propagation();
                        }
                    })
                    // Faint `#` in the left gutter just like Granola mockup
                    .child(
                        div()
                            .absolute()
                            .left(rem(-22.))
                            .top(rem(1.))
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
                        .w_full()
                        .pl(rem(4.))
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(rem(9.))
                        .cursor_text()
                        .on_mouse_down(MouseButton::Left, {
                            let root = root.clone();
                            move |_, _, cx| {
                                let _ = root.update(cx, |r, cx| r.focus_note_block(idx, cx));
                                cx.stop_propagation();
                            }
                        })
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
                                            .text_color(rgba(0x1c1c19ff)),
                                    )
                                }),
                        )
                        .child(text_with_caret)
                        .into_any_element()
                }

                BlockKind::Bullet => div()
                    .id(format!("block-{idx}"))
                    .w_full()
                    .pl(rem(6.))
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(rem(10.))
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, {
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.focus_note_block(idx, cx));
                            cx.stop_propagation();
                        }
                    })
                    .child(
                        div()
                            .mt(rem(8.5))
                            .w(rem(5.))
                            .h(rem(5.))
                            .rounded(rem(99.))
                            .bg(rgba(t_copy.text_muted))
                            .flex_shrink_0(),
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
                    .on_mouse_down(MouseButton::Left, {
                        let root = root.clone();
                        move |_, _, cx| {
                            let _ = root.update(cx, |r, cx| r.focus_note_block(idx, cx));
                            cx.stop_propagation();
                        }
                    })
                    .child(text_with_caret)
                    .into_any_element(),
            }
        }))
        .into_any_element()
}

fn render_block_text(
    text: &str,
    caret_col: Option<usize>,
    is_heading: bool,
    is_checked: bool,
    t: &Theme,
) -> AnyElement {
    let font_size = if is_heading { rem(16.) } else { rem(14.5) };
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

    if let Some(col) = caret_col {
        let byte_idx = NoteDoc::byte_index_at(text, col);
        let before = text[..byte_idx].to_string();
        let after = text[byte_idx..].to_string();
        div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_row()
            .items_center()
            .flex_wrap()
            .font_family(FONT_UI)
            .font_weight(weight)
            .text_size(font_size)
            .line_height(rem(22.))
            .text_color(rgba(color))
            .when(!before.is_empty(), |el| el.child(before))
            .child(
                div()
                    .w(px(1.5))
                    .h(if is_heading { rem(18.) } else { rem(16.) })
                    .bg(rgba(t.text_primary)),
            )
            .when(!after.is_empty(), |el| el.child(after))
            .into_any_element()
    } else if text.is_empty() {
        div()
            .flex_1()
            .min_h(rem(22.))
            .font_family(FONT_UI)
            .text_size(font_size)
            .text_color(rgba(t.text_faint))
            .child(if is_heading { "Heading" } else { "" })
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_w(px(0.))
            .font_family(FONT_UI)
            .font_weight(weight)
            .text_size(font_size)
            .line_height(rem(22.))
            .text_color(rgba(color))
            .child(text.to_string())
            .into_any_element()
    }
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
                .gap(rem(10.))
                .child(
                    div()
                        .mt(rem(8.5))
                        .w(rem(5.))
                        .h(rem(5.))
                        .rounded(rem(99.))
                        .bg(rgba(t_copy.accent))
                        .flex_shrink_0(),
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
