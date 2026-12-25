//! Lightweight native GPUI LaTeX math parser and renderer (`$ ... $` inline & `$$ ... $$` display).
//! Zero external dependencies, zero WebView, zero idle RAM overhead.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{AnyElement, FontWeight, HighlightStyle, StyledText, div, prelude::*, px, rgba};

use crate::theme::{FONT_SERIF, FONT_UI, Theme, rem};

const MAX_MATH_CACHE_ENTRIES: usize = 512;
const MAX_MATH_DEPTH: usize = 32;
const MAX_MATH_LEN: usize = 4096;

thread_local! {
    static SPLIT_CACHE: RefCell<HashMap<String, Rc<Vec<TextOrMath>>>> =
        RefCell::new(HashMap::with_capacity(64));
    static AST_CACHE: RefCell<HashMap<String, Rc<Vec<MathNode>>>> =
        RefCell::new(HashMap::with_capacity(64));
}

fn cached_split_text_and_math(src: &str) -> Rc<Vec<TextOrMath>> {
    SPLIT_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some(hit) = cache.get(src) {
            return Rc::clone(hit);
        }
        let parsed = Rc::new(split_text_and_math(src));
        if cache.len() >= MAX_MATH_CACHE_ENTRIES {
            cache.clear();
        }
        cache.insert(src.to_string(), Rc::clone(&parsed));
        parsed
    })
}

fn parse_math(latex: &str) -> Vec<MathNode> {
    if latex.len() > MAX_MATH_LEN {
        return vec![MathNode::Roman(latex.to_string())];
    }
    let mut parser = Parser::new(latex);
    let parsed = parser.parse_seq(false);
    if parser.overflowed {
        vec![MathNode::Roman(latex.to_string())]
    } else {
        parsed
    }
}

fn cached_parse_math(latex: &str) -> Rc<Vec<MathNode>> {
    AST_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some(hit) = cache.get(latex) {
            return Rc::clone(hit);
        }
        let parsed = Rc::new(parse_math(latex));
        if cache.len() >= MAX_MATH_CACHE_ENTRIES {
            cache.clear();
        }
        cache.insert(latex.to_string(), Rc::clone(&parsed));
        parsed
    })
}

/// Returns `true` if `text` contains at least one valid `$ ... $`, `$$ ... $$`, `\(...\)`, or `\[...\]` math span.
pub fn contains_math(text: &str) -> bool {
    if !text.contains('$') && !text.contains("\\(") && !text.contains("\\[") {
        return false;
    }
    cached_split_text_and_math(text)
        .iter()
        .any(|seg| matches!(seg, TextOrMath::InlineMath(_) | TextOrMath::DisplayMath(_)))
}

/// If the entire trimmed line is a single `$$ ... $$` or `\[ ... \]` display equation, returns its inner LaTeX.
pub fn extract_pure_display_math(text: &str) -> Option<&str> {
    let t = text.trim();
    if let Some(inner) = t.strip_prefix("$$").and_then(|s| s.strip_suffix("$$")) {
        let inner = inner.trim();
        if !inner.is_empty() && !inner.contains("$$") {
            return Some(inner);
        }
    }
    if let Some(inner) = t.strip_prefix("\\[").and_then(|s| s.strip_suffix("\\]")) {
        let inner = inner.trim();
        if !inner.is_empty() {
            return Some(inner);
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextOrMath {
    Text {
        text: String,
        byte_start: usize,
    },
    InlineMath(String),
    DisplayMath(String),
}

/// Splits a block of text into alternating plain-text runs and inline/display math spans.
/// Safe against literal currency like `$5 and $10` or escaped `\$`.
pub fn split_text_and_math(src: &str) -> Vec<TextOrMath> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut text_start = 0usize;

    let flush_text = |out: &mut Vec<TextOrMath>, from: usize, to: usize| {
        if to > from {
            out.push(TextOrMath::Text {
                text: src[from..to].replace("\\$", "$"),
                byte_start: from,
            });
        }
    };

    while i < len {
        // Escaped dollar `\$`
        if bytes[i] == b'\\' && i + 1 < len && bytes[i + 1] == b'$' {
            i += 2;
            continue;
        }
        // Display math `$$ ... $$`
        if bytes[i] == b'$' && i + 1 < len && bytes[i + 1] == b'$' {
            if let Some(rel_end) = src[i + 2..].find("$$") {
                let inner = src[i + 2..i + 2 + rel_end].trim();
                if !inner.is_empty() {
                    flush_text(&mut out, text_start, i);
                    out.push(TextOrMath::DisplayMath(inner.to_string()));
                    i = i + 2 + rel_end + 2;
                    text_start = i;
                    continue;
                }
            }
            i += 2;
            continue;
        }
        // Display math `\[ ... \]`
        if bytes[i] == b'\\' && i + 1 < len && bytes[i + 1] == b'[' {
            if let Some(rel_end) = src[i + 2..].find("\\]") {
                let inner = src[i + 2..i + 2 + rel_end].trim();
                if !inner.is_empty() {
                    flush_text(&mut out, text_start, i);
                    out.push(TextOrMath::DisplayMath(inner.to_string()));
                    i = i + 2 + rel_end + 2;
                    text_start = i;
                    continue;
                }
            }
            i += 2;
            continue;
        }
        // Inline math `\( ... \)`
        if bytes[i] == b'\\' && i + 1 < len && bytes[i + 1] == b'(' {
            if let Some(rel_end) = src[i + 2..].find("\\)") {
                let inner = src[i + 2..i + 2 + rel_end].trim();
                if !inner.is_empty() {
                    flush_text(&mut out, text_start, i);
                    out.push(TextOrMath::InlineMath(inner.to_string()));
                    i = i + 2 + rel_end + 2;
                    text_start = i;
                    continue;
                }
            }
            i += 2;
            continue;
        }
        // Inline math `$ ... $`
        if bytes[i] == b'$' {
            if let Some(close) = find_closing_dollar(src, i + 1) {
                let raw_inner = &src[i + 1..close];
                let trimmed = raw_inner.trim();
                if !trimmed.is_empty() && !looks_like_currency_prose(raw_inner) {
                    flush_text(&mut out, text_start, i);
                    out.push(TextOrMath::InlineMath(trimmed.to_string()));
                    i = close + 1;
                    text_start = i;
                    continue;
                }
            }
        }
        i += 1;
    }

    flush_text(&mut out, text_start, len);
    out
}

fn find_closing_dollar(src: &str, start: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'$' {
            // Don't match `$$` as single-dollar closer
            if i + 1 < bytes.len() && bytes[i + 1] == b'$' {
                return None;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Heuristic to avoid misparsing prose like "$5 and $10" as inline math.
fn looks_like_currency_prose(inner: &str) -> bool {
    let mut chars = inner.chars();
    let Some(first) = chars.next() else {
        return true;
    };
    if !first.is_ascii_digit() {
        return false;
    }
    let has_math_syntax = inner.contains('\\')
        || inner.contains('=')
        || inner.contains('^')
        || inner.contains('_')
        || inner.contains('~')
        || inner.contains('/')
        || inner.contains('+')
        || inner.contains('*')
        || inner.contains('×')
        || inner.contains('·');
    if has_math_syntax {
        return false;
    }
    // Starts with digits followed by space + lowercase prose word (e.g. "5 and ")
    if let Some(sp) = inner.find(' ') {
        let after = inner[sp + 1..].trim_start();
        if after.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && after.len() >= 2 {
            return true;
        }
    }
    false
}

// ---------- Lightweight LaTeX Math AST ----------

#[derive(Debug, Clone)]
enum MathNode {
    /// Italic serif math identifier (variable like `n`, `V`, `M`, `x`).
    Ident(String),
    /// Upright serif text / number / unit (`125`, `mL`, `CuSO`, `mol`, `sin`).
    Roman(String),
    /// Bold upright/math text.
    Bold(Vec<MathNode>),
    /// Binary or relational operator with subtle horizontal spacing (`=`, `+`, `−`, `×`, `≈`, `→`).
    Op(String),
    /// Punctuation or delimiter without extra binary spacing (`(`, `)`, `[`, `]`, `,`, `.`, `/`).
    Punct(String),
    /// Horizontal space in rem.
    Space(f32),
    /// Stacked vertical fraction `\frac{num}{den}`.
    Frac {
        num: Vec<MathNode>,
        den: Vec<MathNode>,
    },
    /// Base with optional subscript and/or superscript.
    Script {
        base: Box<MathNode>,
        sub: Option<Vec<MathNode>>,
        sup: Option<Vec<MathNode>>,
    },
    /// Square root `\sqrt[index]{body}`.
    Sqrt {
        index: Option<Vec<MathNode>>,
        body: Vec<MathNode>,
    },
    /// Bracketed group `\left( ... \right)`.
    Group(Vec<MathNode>),
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    depth: usize,
    overflowed: bool,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self::with_depth(src, 0)
    }

    fn with_depth(src: &'a str, depth: usize) -> Self {
        Self {
            src,
            pos: 0,
            depth,
            overflowed: depth >= MAX_MATH_DEPTH,
        }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_seq(&mut self, stop_on_rbrace: bool) -> Vec<MathNode> {
        if self.overflowed || self.depth >= MAX_MATH_DEPTH {
            self.overflowed = true;
            return Vec::new();
        }
        self.depth += 1;
        let mut nodes = Vec::new();
        while self.pos < self.src.len() && !self.overflowed {
            self.skip_ws();
            let Some(ch) = self.peek() else {
                break;
            };
            if stop_on_rbrace && ch == '}' {
                self.pos += 1;
                break;
            }
            if let Some(node) = self.parse_atom_with_scripts() {
                nodes.push(node);
            }
        }
        self.depth -= 1;
        nodes
    }

    fn parse_atom_with_scripts(&mut self) -> Option<MathNode> {
        if self.overflowed || self.depth >= MAX_MATH_DEPTH {
            self.overflowed = true;
            return None;
        }
        let base = self.parse_atom()?;
        let mut sub: Option<Vec<MathNode>> = None;
        let mut sup: Option<Vec<MathNode>> = None;

        while !self.overflowed {
            self.skip_ws();
            match self.peek() {
                Some('_') => {
                    self.pos += 1;
                    sub = Some(self.parse_script_arg());
                }
                Some('^') => {
                    self.pos += 1;
                    sup = Some(self.parse_script_arg());
                }
                _ => break,
            }
        }

        if self.overflowed {
            return None;
        }

        if sub.is_some() || sup.is_some() {
            Some(MathNode::Script {
                base: Box::new(base),
                sub,
                sup,
            })
        } else {
            Some(base)
        }
    }

    fn parse_script_arg(&mut self) -> Vec<MathNode> {
        if self.overflowed || self.depth >= MAX_MATH_DEPTH {
            self.overflowed = true;
            return Vec::new();
        }
        self.skip_ws();
        if self.peek() == Some('{') {
            self.pos += 1;
            self.parse_seq(true)
        } else {
            self.depth += 1;
            let atom = self.parse_atom();
            self.depth -= 1;
            if let Some(atom) = atom {
                vec![atom]
            } else {
                Vec::new()
            }
        }
    }

    fn parse_braced_raw(&mut self) -> String {
        self.skip_ws();
        if self.peek() == Some('{') {
            self.pos += 1;
            let start = self.pos;
            let mut depth = 1usize;
            while let Some(ch) = self.next_char() {
                if ch == '\\' {
                    let _ = self.next_char();
                } else if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                    if depth == 0 {
                        let end = self.pos - 1;
                        return self.src[start..end].replace('~', " ");
                    }
                }
            }
            self.src[start..].replace('~', " ")
        } else {
            // Handle unbraced form like `\mathrm L`, `\mathrm g`, `\mathrm mol`
            let start = self.pos;
            while let Some(ch) = self.peek() {
                if ch.is_ascii_alphanumeric() {
                    self.pos += ch.len_utf8();
                } else {
                    break;
                }
            }
            if self.pos > start {
                self.src[start..self.pos].to_string()
            } else if let Some(ch) = self.next_char() {
                ch.to_string()
            } else {
                String::new()
            }
        }
    }

    fn parse_atom(&mut self) -> Option<MathNode> {
        if self.overflowed || self.depth >= MAX_MATH_DEPTH {
            self.overflowed = true;
            return None;
        }
        self.skip_ws();
        let ch = self.peek()?;
        match ch {
            '{' => {
                self.pos += 1;
                let inner = self.parse_seq(true);
                if self.overflowed {
                    return None;
                }
                Some(MathNode::Group(inner))
            }
            '}' => {
                self.pos += 1;
                None
            }
            '~' => {
                self.pos += 1;
                Some(MathNode::Space(3.5))
            }
            '\\' => self.parse_command(),
            '0'..='9' => {
                let start = self.pos;
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() || c == '.' {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                Some(MathNode::Roman(self.src[start..self.pos].to_string()))
            }
            'a'..='z' | 'A'..='Z' => {
                let start = self.pos;
                while let Some(c) = self.peek() {
                    if c.is_ascii_alphabetic() {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                let word = &self.src[start..self.pos];
                // Common chemistry/unit abbreviations written bare (e.g. `mol`, `mL`, `g`) look cleaner upright
                // when multi-letter and followed by end/space/punct, while single letters stay italic math variables.
                if word.len() >= 2 && is_unit_or_word(word) {
                    Some(MathNode::Roman(word.to_string()))
                } else if word.len() == 1 {
                    Some(MathNode::Ident(word.to_string()))
                } else {
                    // Split multi-letter math products like `MV` into individual italic variables if short uppercase,
                    // or render italic identifier.
                    Some(MathNode::Ident(word.to_string()))
                }
            }
            '=' | '+' | '<' | '>' | '×' | '÷' | '±' | '≈' | '≠' | '≤' | '≥' | '→' | '←' | '⇌' => {
                self.pos += ch.len_utf8();
                Some(MathNode::Op(ch.to_string()))
            }
            '-' => {
                self.pos += 1;
                Some(MathNode::Op("−".to_string()))
            }
            '·' | '⋅' | '*' => {
                self.pos += ch.len_utf8();
                Some(MathNode::Op("·".to_string()))
            }
            '(' | ')' | '[' | ']' | ',' | ':' | ';' | '/' | '%' | '!' | '|' | '.' => {
                self.pos += ch.len_utf8();
                Some(MathNode::Punct(ch.to_string()))
            }
            '_' | '^' => {
                // Standalone script without preceding base
                let empty = MathNode::Roman(String::new());
                Some(empty)
            }
            _ => {
                self.pos += ch.len_utf8();
                Some(MathNode::Roman(ch.to_string()))
            }
        }
    }

    fn parse_command(&mut self) -> Option<MathNode> {
        if self.overflowed || self.depth >= MAX_MATH_DEPTH {
            self.overflowed = true;
            return None;
        }
        let mut chained = 0usize;
        loop {
            if self.overflowed || self.depth + chained >= MAX_MATH_DEPTH {
                self.overflowed = true;
                return None;
            }
            self.pos += 1; // consume '\'
            let Some(first) = self.peek() else {
                return None;
            };
            if !first.is_ascii_alphabetic() {
                self.pos += first.len_utf8();
                return match first {
                    ',' => Some(MathNode::Space(2.0)),
                    ';' | ':' | ' ' => Some(MathNode::Space(3.5)),
                    '!' => None,
                    '{' | '}' | '|' | '%' | '$' | '&' | '#' | '_' => {
                        Some(MathNode::Punct(first.to_string()))
                    }
                    _ => Some(MathNode::Roman(first.to_string())),
                };
            }

            let start = self.pos;
            while let Some(c) = self.peek() {
                if c.is_ascii_alphabetic() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let cmd = &self.src[start..self.pos];

            return match cmd {
                "frac" | "dfrac" | "tfrac" => {
                    let num = self.parse_script_arg();
                    let den = self.parse_script_arg();
                    if self.overflowed {
                        return None;
                    }
                    Some(MathNode::Frac { num, den })
                }
                "sqrt" => {
                    self.skip_ws();
                    let index = if self.peek() == Some('[') {
                        self.pos += 1;
                        let idx_start = self.pos;
                        while let Some(c) = self.peek() {
                            if c == ']' {
                                let s = &self.src[idx_start..self.pos];
                                self.pos += 1;
                                let mut sub_parser = Parser::with_depth(s, self.depth + 1);
                                let idx_nodes = sub_parser.parse_seq(false);
                                if sub_parser.overflowed {
                                    self.overflowed = true;
                                    return None;
                                }
                                let body = self.parse_script_arg();
                                if self.overflowed {
                                    return None;
                                }
                                return Some(MathNode::Sqrt {
                                    index: Some(idx_nodes),
                                    body,
                                });
                            }
                            self.pos += c.len_utf8();
                        }
                        None
                    } else {
                        None
                    };
                    let body = self.parse_script_arg();
                    if self.overflowed {
                        return None;
                    }
                    Some(MathNode::Sqrt { index, body })
                }
                "text" | "mathrm" | "rm" | "operatorname" | "textup" | "mbox" => {
                    let raw = self.parse_braced_raw();
                    Some(MathNode::Roman(raw))
                }
                "mathbf" | "textbf" | "boldsymbol" | "bm" => {
                    let inner = self.parse_script_arg();
                    if self.overflowed {
                        return None;
                    }
                    Some(MathNode::Bold(inner))
                }
                "mathit" | "textit" => {
                    let raw = self.parse_braced_raw();
                    Some(MathNode::Ident(raw))
                }
                "left" | "right" | "big" | "Big" | "bigg" | "Bigg" => {
                    self.skip_ws();
                    if let Some(d) = self.peek() {
                        if d == '.' {
                            self.pos += 1;
                            return None;
                        }
                        if d == '\\' {
                            chained += 1;
                            continue;
                        }
                        self.pos += d.len_utf8();
                        return Some(MathNode::Punct(d.to_string()));
                    }
                    None
                }
                "quad" => Some(MathNode::Space(8.0)),
                "qquad" => Some(MathNode::Space(14.0)),
                // Operators & relations
                "times" => Some(MathNode::Op("×".into())),
                "cdot" | "centerdot" => Some(MathNode::Op("·".into())),
                "div" => Some(MathNode::Op("÷".into())),
                "pm" => Some(MathNode::Op("±".into())),
                "mp" => Some(MathNode::Op("∓".into())),
                "approx" => Some(MathNode::Op("≈".into())),
                "neq" | "ne" => Some(MathNode::Op("≠".into())),
                "leq" | "le" => Some(MathNode::Op("≤".into())),
                "geq" | "ge" => Some(MathNode::Op("≥".into())),
                "equiv" => Some(MathNode::Op("≡".into())),
                "propto" => Some(MathNode::Op("∝".into())),
                "sim" => Some(MathNode::Op("∼".into())),
                "to" | "rightarrow" => Some(MathNode::Op("→".into())),
                "leftarrow" => Some(MathNode::Op("←".into())),
                "leftrightarrow" => Some(MathNode::Op("↔".into())),
                "rightleftharpoons" | "leftrightharpoons" => Some(MathNode::Op("⇌".into())),
                "Rightarrow" => Some(MathNode::Op("⇒".into())),
                "Leftarrow" => Some(MathNode::Op("⇐".into())),
                "Leftrightarrow" => Some(MathNode::Op("⇔".into())),
                "in" => Some(MathNode::Op("∈".into())),
                "notin" => Some(MathNode::Op("∉".into())),
                "subset" => Some(MathNode::Op("⊂".into())),
                "subseteq" => Some(MathNode::Op("⊆".into())),
                "cup" => Some(MathNode::Op("∪".into())),
                "cap" => Some(MathNode::Op("∩".into())),
                // Symbols
                "infty" => Some(MathNode::Roman("∞".into())),
                "partial" => Some(MathNode::Roman("∂".into())),
                "nabla" => Some(MathNode::Roman("∇".into())),
                "circ" | "degree" => Some(MathNode::Roman("°".into())),
                "sum" => Some(MathNode::Roman("∑".into())),
                "prod" => Some(MathNode::Roman("∏".into())),
                "int" => Some(MathNode::Roman("∫".into())),
                "forall" => Some(MathNode::Roman("∀".into())),
                "exists" => Some(MathNode::Roman("∃".into())),
                "dots" | "ldots" => Some(MathNode::Roman("…".into())),
                "cdots" => Some(MathNode::Roman("⋯".into())),
                "prime" => Some(MathNode::Roman("′".into())),
                // Greek lowercase
                "alpha" => Some(MathNode::Ident("α".into())),
                "beta" => Some(MathNode::Ident("β".into())),
                "gamma" => Some(MathNode::Ident("γ".into())),
                "delta" => Some(MathNode::Ident("δ".into())),
                "epsilon" | "varepsilon" => Some(MathNode::Ident("ε".into())),
                "zeta" => Some(MathNode::Ident("ζ".into())),
                "eta" => Some(MathNode::Ident("η".into())),
                "theta" | "vartheta" => Some(MathNode::Ident("θ".into())),
                "iota" => Some(MathNode::Ident("ι".into())),
                "kappa" => Some(MathNode::Ident("κ".into())),
                "lambda" => Some(MathNode::Ident("λ".into())),
                "mu" => Some(MathNode::Ident("μ".into())),
                "nu" => Some(MathNode::Ident("ν".into())),
                "xi" => Some(MathNode::Ident("ξ".into())),
                "pi" => Some(MathNode::Ident("π".into())),
                "rho" => Some(MathNode::Ident("ρ".into())),
                "sigma" => Some(MathNode::Ident("σ".into())),
                "tau" => Some(MathNode::Ident("τ".into())),
                "upsilon" => Some(MathNode::Ident("υ".into())),
                "phi" | "varphi" => Some(MathNode::Ident("φ".into())),
                "chi" => Some(MathNode::Ident("χ".into())),
                "psi" => Some(MathNode::Ident("ψ".into())),
                "omega" => Some(MathNode::Ident("ω".into())),
                // Greek uppercase
                "Gamma" => Some(MathNode::Roman("Γ".into())),
                "Delta" => Some(MathNode::Roman("Δ".into())),
                "Theta" => Some(MathNode::Roman("Θ".into())),
                "Lambda" => Some(MathNode::Roman("Λ".into())),
                "Xi" => Some(MathNode::Roman("Ξ".into())),
                "Pi" => Some(MathNode::Roman("Π".into())),
                "Sigma" => Some(MathNode::Roman("Σ".into())),
                "Phi" => Some(MathNode::Roman("Φ".into())),
                "Psi" => Some(MathNode::Roman("Ψ".into())),
                "Omega" => Some(MathNode::Roman("Ω".into())),
                // Standard upright math functions
                "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan"
                | "sinh" | "cosh" | "tanh" | "log" | "ln" | "exp" | "lim" | "max" | "min" | "det"
                | "mod" | "gcd" | "deg" | "pH" | "pOH" => Some(MathNode::Roman(cmd.to_string())),
                _ => Some(MathNode::Roman(cmd.to_string())),
            };
        }
    }
}

fn is_unit_or_word(w: &str) -> bool {
    matches!(
        w,
        "mol"
            | "mols"
            | "mL"
            | "ml"
            | "kg"
            | "mg"
            | "ug"
            | "cm"
            | "mm"
            | "km"
            | "nm"
            | "pm"
            | "atm"
            | "kPa"
            | "Pa"
            | "Hz"
            | "kHz"
            | "MHz"
            | "sec"
            | "min"
            | "hr"
            | "cal"
            | "kcal"
            | "kJ"
            | "molar"
            | "mass"
            | "aq"
    )
}

// ---------- GPUI Math Renderer ----------

fn render_nodes(
    nodes: &[MathNode],
    size_rem: f32,
    color: u32,
    bold: bool,
    depth: usize,
    wrappable: bool,
) -> AnyElement {
    if depth > MAX_MATH_DEPTH {
        return div().into_any_element();
    }
    let children: Vec<AnyElement> = nodes
        .iter()
        .map(|n| render_node(n, size_rem, color, bold, depth))
        .collect();
    build_row_element(children, wrappable)
}

#[inline(never)]
fn build_row_element(children: Vec<AnyElement>, wrappable: bool) -> AnyElement {
    let row = div().flex().flex_row().items_center().min_w(px(0.));
    let row = if wrappable {
        row.flex_wrap().max_w_full()
    } else {
        row
    };
    row.children(children).into_any_element()
}

#[inline(never)]
fn build_frac_element(num_el: AnyElement, den_el: AnyElement, color: u32) -> AnyElement {
    div()
        .mx(rem(2.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(
            div()
                .px(rem(2.5))
                .pb(rem(1.0))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .child(num_el),
        )
        .child(div().w_full().h(px(1.)).bg(rgba(color)))
        .child(
            div()
                .px(rem(2.5))
                .pt(rem(1.0))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .child(den_el),
        )
        .into_any_element()
}

#[inline(never)]
fn build_script_element(
    base_el: AnyElement,
    sup_el: Option<AnyElement>,
    sub_el: Option<AnyElement>,
    size_rem: f32,
) -> AnyElement {
    let mut row = div().flex().flex_row().items_center().child(base_el);

    match (sup_el, sub_el) {
        (Some(sup_el), Some(sub_el)) => {
            row = row.child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .justify_center()
                    .pl(rem(0.5))
                    .child(sup_el)
                    .child(sub_el),
            );
        }
        (Some(sup_el), None) => {
            row = row.child(div().pl(rem(0.5)).pb(rem(size_rem * 0.42)).child(sup_el));
        }
        (None, Some(sub_el)) => {
            row = row.child(div().pl(rem(0.5)).pt(rem(size_rem * 0.38)).child(sub_el));
        }
        (None, None) => {}
    }
    row.into_any_element()
}

#[inline(never)]
fn build_sqrt_element(
    idx_el: Option<AnyElement>,
    body_el: AnyElement,
    size_rem: f32,
    lh: f32,
    color: u32,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .when_some(idx_el, |el, idx_el| {
            el.child(div().pb(rem(size_rem * 0.42)).pr(rem(0.5)).child(idx_el))
        })
        .child(
            div()
                .font_family(FONT_SERIF)
                .text_size(rem(size_rem * 1.08))
                .line_height(rem(lh))
                .text_color(rgba(color))
                .child("√"),
        )
        .child(
            div()
                .border_t_1()
                .border_color(rgba(color))
                .pt(rem(1.0))
                .px(rem(2.0))
                .child(body_el),
        )
        .into_any_element()
}

fn render_node(
    node: &MathNode,
    size_rem: f32,
    color: u32,
    bold: bool,
    depth: usize,
) -> AnyElement {
    if depth > MAX_MATH_DEPTH {
        return div().into_any_element();
    }
    let weight = if bold {
        FontWeight::BOLD
    } else {
        FontWeight::NORMAL
    };
    let lh = (size_rem * 1.25).max(11.0);
    match node {
        MathNode::Ident(s) => div()
            .font_family(FONT_SERIF)
            .font_weight(weight)
            .italic()
            .text_size(rem(size_rem))
            .line_height(rem(lh))
            .text_color(rgba(color))
            .child(s.clone())
            .into_any_element(),
        MathNode::Roman(s) => div()
            .font_family(FONT_SERIF)
            .font_weight(weight)
            .text_size(rem(size_rem))
            .line_height(rem(lh))
            .text_color(rgba(color))
            .child(s.clone())
            .into_any_element(),
        MathNode::Bold(inner) => render_nodes(inner, size_rem, color, true, depth + 1, true),
        MathNode::Op(s) => div()
            .px(rem((size_rem * 0.22).max(2.0)))
            .font_family(FONT_SERIF)
            .font_weight(weight)
            .text_size(rem(size_rem))
            .line_height(rem(lh))
            .text_color(rgba(color))
            .child(s.clone())
            .into_any_element(),
        MathNode::Punct(s) => div()
            .font_family(FONT_SERIF)
            .font_weight(weight)
            .text_size(rem(size_rem))
            .line_height(rem(lh))
            .text_color(rgba(color))
            .child(s.clone())
            .into_any_element(),
        MathNode::Space(w) => div().w(rem(*w)).flex_shrink_0().into_any_element(),
        MathNode::Group(inner) => render_nodes(inner, size_rem, color, bold, depth + 1, true),
        MathNode::Frac { num, den } => {
            let sub_sz = (size_rem * 0.80).max(9.5);
            let num_el = render_nodes(num, sub_sz, color, bold, depth + 1, false);
            let den_el = render_nodes(den, sub_sz, color, bold, depth + 1, false);
            build_frac_element(num_el, den_el, color)
        }
        MathNode::Script { base, sub, sup } => {
            let script_sz = (size_rem * 0.70).max(8.5);
            let base_el = render_node(base, size_rem, color, bold, depth + 1);
            let sup_el = sup
                .as_ref()
                .map(|sup_nodes| render_nodes(sup_nodes, script_sz, color, bold, depth + 1, false));
            let sub_el = sub
                .as_ref()
                .map(|sub_nodes| render_nodes(sub_nodes, script_sz, color, bold, depth + 1, false));
            build_script_element(base_el, sup_el, sub_el, size_rem)
        }
        MathNode::Sqrt { index, body } => {
            let idx_sz = (size_rem * 0.65).max(8.0);
            let idx_el = index
                .as_ref()
                .map(|idx_nodes| render_nodes(idx_nodes, idx_sz, color, bold, depth + 1, false));
            let body_el = render_nodes(body, size_rem * 0.95, color, bold, depth + 1, false);
            build_sqrt_element(idx_el, body_el, size_rem, lh, color)
        }
    }
}

fn hash_math_latex(latex: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in latex.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Renders a standalone centered display equation (`$$ ... $$`).
/// Wraps across operator/group boundaries and scrolls horizontally if a single atomic
/// expression exceeds the available column width.
pub fn render_display_math(latex: &str, text_color: u32, t: &Theme) -> AnyElement {
    let nodes = cached_parse_math(latex);
    let scroll_id = gpui::ElementId::Name(format!("display-math-{:016x}", hash_math_latex(latex)).into());
    div()
        .id(scroll_id)
        .w_full()
        .min_w(px(0.))
        .max_w_full()
        .my(rem(6.))
        .py(rem(9.))
        .px(rem(14.))
        .rounded(rem(9.))
        .bg(rgba(t.bg_sunken))
        .border_1()
        .border_color(rgba(t.border_subtle))
        .overflow_x_scroll()
        .child(
            div()
                .w_full()
                .min_w(px(0.))
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_center()
                .children(nodes.iter().map(|n| render_node(n, 15.5, text_color, false, 0))),
        )
        .into_any_element()
}

/// Renders an inline math expression (`$ ... $`) sized to sit naturally inside prose or bullets
/// and wrap cleanly at operator and group boundaries on narrow or zoomed viewports.
pub fn render_inline_math(latex: &str, base_size_rem: f32, text_color: u32) -> AnyElement {
    let nodes = cached_parse_math(latex);
    div()
        .px(rem(1.5))
        .max_w_full()
        .min_w(px(0.))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .children(
            nodes
                .iter()
                .map(|n| render_node(n, base_size_rem + 0.5, text_color, false, 0)),
        )
        .into_any_element()
}

/// Renders a prose/bullet/heading block containing inline `$ ... $` (or `$$ ... $$`) math
/// alongside normal text, preserving `**bold**` spans and search query highlights.
#[allow(clippy::too_many_arguments)]
pub fn render_text_with_math(
    text: &str,
    bold_ranges: &[Range<usize>],
    heading_level: u8,
    is_checked: bool,
    text_color: u32,
    search_query: &str,
    t: &Theme,
) -> AnyElement {
    let (font_family, text_size, line_h, base_weight) = match heading_level {
        1 => (FONT_SERIF, 18.0_f32, 24.0_f32, FontWeight::BOLD),
        2 => (FONT_UI, 15.0_f32, 21.0_f32, FontWeight::SEMIBOLD),
        _ => (FONT_UI, 14.0_f32, 21.5_f32, FontWeight::NORMAL),
    };

    let parts = cached_split_text_and_math(text);
    let has_search = !search_query.is_empty();
    let query_lower = if has_search {
        search_query.to_ascii_lowercase()
    } else {
        String::new()
    };

    let mut flow_children: Vec<AnyElement> = Vec::with_capacity(parts.len() * 3);

    for part in parts.iter() {
        match part {
            TextOrMath::DisplayMath(latex) => {
                flow_children.push(render_display_math(latex, text_color, t));
            }
            TextOrMath::InlineMath(latex) => {
                flow_children.push(render_inline_math(latex, text_size, text_color));
            }
            TextOrMath::Text {
                text: chunk,
                byte_start,
            } => {
                // Group consecutive words sharing the same bold state into compact ~24-char chunks
                // instead of emitting 1 GPUI div per word, slashing layout & text-shaping cost 4x-6x
                // while still wrapping cleanly around inline math.
                let cbytes = chunk.as_bytes();
                let clen = cbytes.len();
                let mut tok_start = 0usize;
                while tok_start < clen {
                    let mut tok_end = tok_start;
                    while tok_end < clen && !cbytes[tok_end].is_ascii_whitespace() {
                        tok_end += 1;
                    }
                    while tok_end < clen && cbytes[tok_end].is_ascii_whitespace() {
                        tok_end += 1;
                    }
                    let first_bold = bold_ranges
                        .iter()
                        .any(|br| br.start < byte_start + tok_end && br.end > byte_start + tok_start);

                    // Coalesce additional short words with matching bold state up to ~24 bytes
                    let mut group_end = tok_end;
                    while group_end < clen && (group_end - tok_start) < 24 {
                        let mut next_end = group_end;
                        while next_end < clen && !cbytes[next_end].is_ascii_whitespace() {
                            next_end += 1;
                        }
                        while next_end < clen && cbytes[next_end].is_ascii_whitespace() {
                            next_end += 1;
                        }
                        if next_end - tok_start > 30 {
                            break;
                        }
                        let next_bold = bold_ranges.iter().any(|br| {
                            br.start < byte_start + next_end && br.end > byte_start + group_end
                        });
                        if next_bold != first_bold {
                            break;
                        }
                        group_end = next_end;
                    }

                    let token = &chunk[tok_start..group_end];
                    let mut search_hls: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
                    if has_search {
                        let lower_tok = token.to_ascii_lowercase();
                        let mut from = 0usize;
                        while let Some(rel) = lower_tok[from..].find(&query_lower) {
                            let s = from + rel;
                            let e = s + query_lower.len();
                            if e <= token.len() {
                                search_hls.push((
                                    s..e,
                                    HighlightStyle {
                                        background_color: Some(rgba(t.selection).into()),
                                        ..Default::default()
                                    },
                                ));
                            }
                            from = e.max(from + 1);
                        }
                    }

                    let tok_weight = if first_bold && heading_level == 0 {
                        FontWeight::SEMIBOLD
                    } else {
                        base_weight
                    };

                    let el = if search_hls.is_empty() {
                        div()
                            .font_family(font_family)
                            .font_weight(tok_weight)
                            .text_size(rem(text_size))
                            .line_height(rem(line_h))
                            .text_color(rgba(text_color))
                            .when(is_checked, |el| el.line_through())
                            .whitespace_nowrap()
                            .child(token.to_string())
                            .into_any_element()
                    } else {
                        div()
                            .font_family(font_family)
                            .font_weight(tok_weight)
                            .text_size(rem(text_size))
                            .line_height(rem(line_h))
                            .text_color(rgba(text_color))
                            .when(is_checked, |el| el.line_through())
                            .whitespace_nowrap()
                            .child(StyledText::new(token.to_string()).with_highlights(search_hls))
                            .into_any_element()
                    };
                    flow_children.push(el);
                    tok_start = group_end;
                }
            }
        }
    }

    div()
        .w_full()
        .min_w(px(0.))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .children(flow_children)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_nested_math() {
        let latex = r"\frac{\sqrt[3]{x^2}}{y + 1}";
        let mut parser = Parser::new(latex);
        let nodes = parser.parse_seq(false);
        assert!(!parser.overflowed);
        assert_eq!(nodes.len(), 1);
        match &nodes[0] {
            MathNode::Frac { num, den } => {
                assert_eq!(num.len(), 1);
                match &num[0] {
                    MathNode::Sqrt { index, body } => {
                        assert!(index.is_some());
                        assert_eq!(body.len(), 1);
                        assert!(matches!(body[0], MathNode::Script { .. }));
                    }
                    other => panic!("expected Sqrt in numerator, got {other:?}"),
                }
                assert_eq!(den.len(), 3);
            }
            other => panic!("expected Frac, got {other:?}"),
        }

        let t = Theme::light();
        let _ = render_display_math(latex, 0, &t);
        let _ = render_inline_math(latex, 14.0, 0);
    }

    #[test]
    fn deeply_nested_braces_fall_back_safely() {
        // Depth-limit check within MAX_MATH_LEN
        let nested_short = "{".repeat(MAX_MATH_DEPTH + 10);
        assert!(nested_short.len() <= MAX_MATH_LEN);
        let mut parser = Parser::new(&nested_short);
        let _ = parser.parse_seq(false);
        assert!(parser.overflowed);

        let fallback = cached_parse_math(&nested_short);
        assert_eq!(fallback.len(), 1);
        assert!(matches!(&fallback[0], MathNode::Roman(s) if s == &nested_short));

        // 50,000 nested '{' characters end-to-end
        let t = Theme::light();
        let input = format!("${}$", "{".repeat(50_000));
        assert!(contains_math(&input));
        let _ = render_text_with_math(&input, &[], 0, false, 0, "", &t);
    }

    #[test]
    fn repeated_left_commands_fall_back_safely() {
        // Depth-limit check within MAX_MATH_LEN
        let repeated_short = "\\left".repeat(MAX_MATH_DEPTH + 10);
        assert!(repeated_short.len() <= MAX_MATH_LEN);
        let mut parser = Parser::new(&repeated_short);
        let _ = parser.parse_seq(false);
        assert!(parser.overflowed);

        let fallback = cached_parse_math(&repeated_short);
        assert_eq!(fallback.len(), 1);
        assert!(matches!(&fallback[0], MathNode::Roman(s) if s == &repeated_short));

        // 50,000 repeated \left commands end-to-end
        let t = Theme::light();
        let display = format!("$${}$$", "\\left".repeat(50_000));
        let latex = extract_pure_display_math(&display).unwrap();
        let _ = render_display_math(latex, 0, &t);
    }

    #[test]
    fn deeply_nested_sqrt_and_unbraced_commands_fall_back_safely() {
        // Deeply nested \sqrt[\sqrt[...]] does not overflow stack
        let mut nested_sqrt_idx = "x".to_string();
        for _ in 0..(MAX_MATH_DEPTH + 10) {
            nested_sqrt_idx = format!(r"\sqrt[{nested_sqrt_idx}]{{y}}");
        }
        let t = Theme::light();
        let _ = render_display_math(&nested_sqrt_idx, 0, &t);

        // Deeply nested \sqrt[3]{\sqrt[3]{...}} overflows depth limit and falls back
        let mut nested_sqrt_body = "x".to_string();
        for _ in 0..(MAX_MATH_DEPTH + 10) {
            nested_sqrt_body = format!(r"\sqrt[3]{{{nested_sqrt_body}}}");
        }
        assert!(nested_sqrt_body.len() <= MAX_MATH_LEN);
        let fallback = cached_parse_math(&nested_sqrt_body);
        assert_eq!(fallback.len(), 1);
        assert!(matches!(&fallback[0], MathNode::Roman(s) if s == &nested_sqrt_body));

        // Deeply nested braces inside \sqrt[...] index propagate sub-parser overflow
        let deep_index_sqrt = format!(r"\sqrt[{}]{{y}}", "{".repeat(MAX_MATH_DEPTH + 5));
        assert!(deep_index_sqrt.len() <= MAX_MATH_LEN);
        let mut parser = Parser::new(&deep_index_sqrt);
        let _ = parser.parse_seq(false);
        assert!(parser.overflowed);

        let fallback = cached_parse_math(&deep_index_sqrt);
        assert_eq!(fallback.len(), 1);
        assert!(matches!(&fallback[0], MathNode::Roman(s) if s == &deep_index_sqrt));

        // Unbraced recursive command chain (\mathbf\mathbf...)
        let unbraced_chain = format!("{}x", r"\mathbf".repeat(MAX_MATH_DEPTH + 10));
        assert!(unbraced_chain.len() <= MAX_MATH_LEN);
        let mut parser = Parser::new(&unbraced_chain);
        let _ = parser.parse_seq(false);
        assert!(parser.overflowed);

        let fallback = cached_parse_math(&unbraced_chain);
        assert_eq!(fallback.len(), 1);
        assert!(matches!(&fallback[0], MathNode::Roman(s) if s == &unbraced_chain));
    }

    #[test]
    fn oversized_math_span_falls_back_to_plain_text() {
        let oversized = "x + ".repeat((MAX_MATH_LEN / 4) + 10);
        assert!(oversized.len() > MAX_MATH_LEN);
        let nodes = cached_parse_math(&oversized);
        assert_eq!(nodes.len(), 1);
        assert!(matches!(&nodes[0], MathNode::Roman(s) if s == &oversized));
    }

    #[test]
    fn renderer_stops_recursing_beyond_max_depth() {
        let mut node = MathNode::Ident("x".to_string());
        for _ in 0..(MAX_MATH_DEPTH + 20) {
            node = MathNode::Group(vec![node]);
        }
        let _ = render_node(&node, 14.0, 0, false, 0);
    }

    #[test]
    fn long_inline_and_display_math_render_without_panic() {
        let t = Theme::light();
        let long_inline = r"a + b + c + d + e + f = \alpha_1 + \beta_2 + \gamma_3 + (x_1 + x_2 + x_3)";
        let _ = render_inline_math(long_inline, 14.0, t.text_primary);
        let _ = render_text_with_math(
            &format!("Prose before ${long_inline}$ and prose after."),
            &[],
            0,
            false,
            t.text_primary,
            "",
            &t,
        );

        let wide_display = r"\frac{a_1 + a_2 + a_3 + a_4 + a_5 + a_6}{b_1 + b_2 + b_3 + b_4 + b_5 + b_6} = \sqrt{x^2 + y^2 + z^2 + w^2}";
        let _ = render_display_math(wide_display, t.text_primary, &t);
    }
}
