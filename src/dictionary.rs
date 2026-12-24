//! Personal Dictionary & Jargon Correction Engine.
//!
//! Three-layer local-first pipeline (zero extra RAM, works across all ASR engines):
//! 1. **Explicit "Sounds like" aliases**: deterministic whole-word replacement on live transcripts
//!    (e.g. `GPU eye` -> `GPUI`, `pie a note` -> `PyAnnote`).
//! 2. **Phonetic fuzzy matching**: lightweight pure-Rust Metaphone + edit distance over 1..=3 word
//!    windows of incoming transcript bubbles, automatically fixing multi-syllable / distinctive
//!    jargon mishearings (e.g. `super base` -> `Supabase`, `we speaker` -> `WeSpeaker`) even when
//!    no aliases are configured, while protecting ordinary short English words from false positives.
//! 3. **Contextual `Vocabulary:` prompt injection**: passes canonical spellings + optional short
//!    context hints into the local 1.7B enhancer so ambiguous words (`comma` -> `Komma` vs
//!    punctuation) are resolved from sentence context.

use std::borrow::Cow;

use crate::persist::DictionaryEntry;

/// Precompiled, indexed personal dictionary for fast per-event transcript correction.
///
/// Pre-sorts explicit aliases longest-first, precomputes normalized/metaphone signatures,
/// and indexes phonetic targets by allowed word span (`1..=4`) and candidate length bounds
/// while preserving original entry order for deterministic tie-breaking.
#[derive(Debug, Clone, Default)]
pub struct CompiledDictionary {
    /// Explicit "Sounds like" aliases pre-sorted longest-first: `(alias, canonical_term)`.
    aliases: Vec<(String, String)>,
    /// Precomputed phonetic targets in original dictionary entry order.
    targets: Vec<CompiledPhoneticTarget>,
    /// Indices into `targets` grouped by word span (`span - 1` for `span in 1..=4`).
    span_buckets: [SpanBucket; 4],
    has_phonetic_targets: bool,
}

#[derive(Debug, Clone, Default)]
struct SpanBucket {
    target_indices: Vec<usize>,
    min_cand_norm_len: usize,
    max_cand_norm_len: usize,
}

#[derive(Debug, Clone)]
struct CompiledPhoneticTarget {
    term: String,
    norm: String,
    meta: String,
    min_cand_norm_len: usize,
    max_cand_norm_len: usize,
    max_meta_dist: Option<usize>,
}

impl CompiledDictionary {
    /// Compile and index a slice of dictionary entries.
    pub fn new(entries: &[DictionaryEntry]) -> Self {
        if entries.is_empty() {
            return Self::default();
        }

        // Layer 1: Deterministic explicit "Sounds like" aliases (longest alias first).
        let mut aliases: Vec<(String, String)> = Vec::new();
        for e in entries {
            let term = e.term.trim();
            if term.is_empty() {
                continue;
            }
            for raw_alias in e.aliases.split(',') {
                let alias = raw_alias.trim();
                if !alias.is_empty() && !alias.eq_ignore_ascii_case(term) {
                    aliases.push((alias.to_string(), term.to_string()));
                }
            }
        }
        aliases.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

        // Layer 2: Phonetic fuzzy matching targets for distinctive jargon / proper nouns.
        let mut targets: Vec<CompiledPhoneticTarget> = Vec::new();
        let mut span_buckets: [SpanBucket; 4] = Default::default();

        for e in entries {
            let term = e.term.trim();
            if !is_distinctive_for_phonetic(term) {
                continue;
            }
            let norm = normalize_alpha(term);
            let meta = metaphone(&norm);
            if meta.len() < 3 {
                continue;
            }
            let word_count = term.split_whitespace().count().max(1);
            let min_cand_norm_len = (norm.len() * 55).div_ceil(100);
            let max_cand_norm_len = (norm.len() * 100) / 55;
            let max_meta_dist = if meta.len() < 4 {
                None
            } else if meta.len() >= 9 {
                Some(2)
            } else {
                Some(1)
            };

            let tgt_idx = targets.len();
            targets.push(CompiledPhoneticTarget {
                term: term.to_string(),
                norm,
                meta,
                min_cand_norm_len,
                max_cand_norm_len,
                max_meta_dist,
            });

            // Keep window size plausible relative to target word count (e.g. "Supabase" can split
            // into 1-3 words like "super base", "SpongeBob SquarePants" into 2-4 words).
            let max_words_for_tgt = (word_count + 2).min(4);
            let min_words_for_tgt = word_count.saturating_sub(1).max(1);
            for span in min_words_for_tgt..=max_words_for_tgt {
                let bucket = &mut span_buckets[span - 1];
                if bucket.target_indices.is_empty() {
                    bucket.min_cand_norm_len = min_cand_norm_len;
                    bucket.max_cand_norm_len = max_cand_norm_len;
                } else {
                    bucket.min_cand_norm_len = bucket.min_cand_norm_len.min(min_cand_norm_len);
                    bucket.max_cand_norm_len = bucket.max_cand_norm_len.max(max_cand_norm_len);
                }
                bucket.target_indices.push(tgt_idx);
            }
        }

        let has_phonetic_targets = span_buckets.iter().any(|b| !b.target_indices.is_empty());

        Self {
            aliases,
            targets,
            span_buckets,
            has_phonetic_targets,
        }
    }

    /// Apply Layers 1 & 2 (explicit aliases + conservative phonetic fuzzy matching) to a
    /// transcript segment string.
    pub fn apply(&self, text: &str) -> String {
        if text.trim().is_empty() || (self.aliases.is_empty() && !self.has_phonetic_targets) {
            return text.to_string();
        }

        let mut current: Cow<'_, str> = Cow::Borrowed(text);
        for (alias, term) in &self.aliases {
            if let Cow::Owned(replaced) = replace_whole_phrase_ci(&current, alias, term) {
                current = Cow::Owned(replaced);
            }
        }

        if !self.has_phonetic_targets {
            return current.into_owned();
        }

        self.apply_phonetic_windows(&current)
    }

    fn apply_phonetic_windows(&self, text: &str) -> String {
        // Tokenize into whitespace-separated spans while preserving original spacing.
        let mut tokens: Vec<(usize, usize)> = Vec::new();
        let mut in_tok = false;
        let mut start = 0usize;
        for (idx, ch) in text.char_indices() {
            if ch.is_whitespace() {
                if in_tok {
                    tokens.push((start, idx));
                    in_tok = false;
                }
            } else if !in_tok {
                start = idx;
                in_tok = true;
            }
        }
        if in_tok {
            tokens.push((start, text.len()));
        }
        if tokens.is_empty() {
            return text.to_string();
        }

        let mut out = String::with_capacity(text.len() + 16);
        let mut cursor = 0usize;
        let mut ti = 0usize;
        let mut scratch = LevenshteinScratch::new();

        while ti < tokens.len() {
            let mut matched: Option<(usize, &str, &str, &str)> = None; // (span_len, lead_punct, term, trail_punct)
            let max_span = (tokens.len() - ti).min(4);
            // Try longer windows first (up to 4 words) so multi-word phrases match before single words.
            'span: for span in (1..=max_span).rev() {
                let bucket = &self.span_buckets[span - 1];
                if bucket.target_indices.is_empty() {
                    continue;
                }
                let span_start = tokens[ti].0;
                let span_end = tokens[ti + span - 1].1;
                let raw_slice = &text[span_start..span_end];
                let (lead_p, core, trail_p) = split_edge_punct(raw_slice);
                if core.is_empty() {
                    continue;
                }
                let cand_norm = normalize_alpha(core);
                if cand_norm.len() < 4
                    || cand_norm.len() < bucket.min_cand_norm_len
                    || cand_norm.len() > bucket.max_cand_norm_len
                {
                    continue;
                }
                let cand_meta = metaphone(&cand_norm);
                if cand_meta.len() < 3 {
                    continue;
                }
                for &tgt_idx in &bucket.target_indices {
                    let tgt = &self.targets[tgt_idx];
                    if cand_norm.len() < tgt.min_cand_norm_len
                        || cand_norm.len() > tgt.max_cand_norm_len
                    {
                        continue;
                    }
                    if core.eq_ignore_ascii_case(&tgt.term) {
                        // Exact match already (just normalize capitalization if needed)
                        if core != tgt.term {
                            matched = Some((span, lead_p, tgt.term.as_str(), trail_p));
                            break 'span;
                        }
                        continue;
                    }
                    if phonetic_match_with_scratch(&cand_norm, &cand_meta, tgt, &mut scratch) {
                        matched = Some((span, lead_p, tgt.term.as_str(), trail_p));
                        break 'span;
                    }
                }
            }

            if let Some((span, lead_p, term, trail_p)) = matched {
                let span_start = tokens[ti].0;
                let span_end = tokens[ti + span - 1].1;
                out.push_str(&text[cursor..span_start]);
                out.push_str(lead_p);
                out.push_str(term);
                out.push_str(trail_p);
                cursor = span_end;
                ti += span;
            } else {
                ti += 1;
            }
        }
        out.push_str(&text[cursor..]);
        out
    }
}

/// Apply Layers 1 & 2 (explicit aliases + conservative phonetic fuzzy matching) to a
/// finalized transcript segment string.
pub fn apply_dictionary_to_transcript(text: &str, entries: &[DictionaryEntry]) -> String {
    if text.trim().is_empty() || entries.is_empty() {
        return text.to_string();
    }
    CompiledDictionary::new(entries).apply(text)
}

/// Format Layer 3 `Vocabulary:` prompt line for `src/enhance.rs`.
/// Returns an empty string if no dictionary entries exist.
pub fn format_vocabulary_prompt_line(entries: &[DictionaryEntry]) -> String {
    let mut items: Vec<String> = Vec::new();
    for e in entries {
        let term = e.term.trim();
        if term.is_empty() {
            continue;
        }
        let hint = e.hint.trim();
        if hint.is_empty() {
            items.push(term.to_string());
        } else {
            items.push(format!("{term} ({hint})"));
        }
    }
    if items.is_empty() {
        String::new()
    } else {
        format!(
            "Vocabulary (use these exact spellings when phonetically or contextually matched): {}\n",
            items.join(", ")
        )
    }
}

/// Only run automatic phonetic fuzzy replacement on distinctive terms (multi-word names,
/// camelCase/acronyms like `WeSpeaker`/`PyAnnote`/`GPUI`, or 6+ char technical terms) so
/// short ambiguous words like `Komma` vs `comma` are left to explicit aliases or LLM context.
fn is_distinctive_for_phonetic(term: &str) -> bool {
    let alpha_len = term.chars().filter(|c| c.is_ascii_alphabetic()).count();
    if alpha_len < 4 {
        return false;
    }
    let has_space = term.contains(' ');
    let has_interior_upper = term
        .chars()
        .skip(1)
        .any(|c| c.is_ascii_uppercase());
    has_space || has_interior_upper || alpha_len >= 6
}

fn replace_whole_phrase_ci<'a>(text: &'a str, needle: &str, replacement: &str) -> Cow<'a, str> {
    if needle.is_empty() || needle.len() > text.len() {
        return Cow::Borrowed(text);
    }
    let bytes = text.as_bytes();
    let needle_bytes = needle.as_bytes();
    let first_lower = needle_bytes[0].to_ascii_lowercase();
    let mut out: Option<String> = None;
    let mut last_copied = 0usize;
    let mut i = 0usize;
    while i + needle_bytes.len() <= bytes.len() {
        if bytes[i].to_ascii_lowercase() == first_lower
            && bytes[i..i + needle_bytes.len()].eq_ignore_ascii_case(needle_bytes)
        {
            let end = i + needle_bytes.len();
            let left_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if left_ok && right_ok {
                let buf = out.get_or_insert_with(|| String::with_capacity(text.len()));
                buf.push_str(&text[last_copied..i]);
                buf.push_str(replacement);
                i = end;
                last_copied = end;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }
    match out {
        Some(mut buf) => {
            buf.push_str(&text[last_copied..]);
            Cow::Owned(buf)
        }
        None => Cow::Borrowed(text),
    }
}

fn split_edge_punct(s: &str) -> (&str, &str, &str) {
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        if ch.is_alphanumeric() {
            start = idx;
            break;
        }
        start = idx + ch.len_utf8();
    }
    let mut end = start;
    for (idx, ch) in s[start..].char_indices() {
        if ch.is_alphanumeric() {
            end = start + idx + ch.len_utf8();
        }
    }
    (&s[..start], &s[start..end], &s[end..])
}

fn normalize_alpha(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

struct LevenshteinScratch {
    prev: Vec<usize>,
    curr: Vec<usize>,
}

impl LevenshteinScratch {
    fn new() -> Self {
        Self {
            prev: Vec::new(),
            curr: Vec::new(),
        }
    }
}

fn phonetic_match_with_scratch(
    cand_norm: &str,
    cand_meta: &str,
    tgt: &CompiledPhoneticTarget,
    scratch: &mut LevenshteinScratch,
) -> bool {
    let Some(max_meta_dist) = tgt.max_meta_dist else {
        return false;
    };
    if cand_meta.len().abs_diff(tgt.meta.len()) > max_meta_dist {
        return false;
    }
    // Reject wildly different lengths
    let len_max = cand_norm.len().max(tgt.norm.len());
    let len_min = cand_norm.len().min(tgt.norm.len());
    if len_min * 100 < len_max * 55 {
        return false;
    }

    let meta_dist = if cand_meta == tgt.meta {
        0
    } else {
        levenshtein_with_scratch(cand_meta, &tgt.meta, scratch)
    };
    if meta_dist > max_meta_dist {
        return false;
    }

    // Exact phonetic match (e.g. "we speaker" == "wespeaker", "pie a note" == "pyannote"): >= 0.50
    // 1-edit phonetic match for longer terms (e.g. "super base" -> "supabase"): >= 0.62
    // 2-edit phonetic match only for very long multi-word terms (tgt_meta.len() >= 9): >= 0.65
    let min_char_sim = match meta_dist {
        0 => 0.50_f32,
        1 => 0.62_f32,
        2 => 0.65_f32,
        _ => return false,
    };

    let char_dist = levenshtein_with_scratch(cand_norm, &tgt.norm, scratch);
    let char_sim = 1.0 - (char_dist as f32 / len_max.max(1) as f32);
    char_sim >= min_char_sim
}

/// Compact pure-Rust Metaphone encoder for English phonetic signatures.
fn metaphone(word: &str) -> String {
    let b: Vec<u8> = word.bytes().filter(|c| c.is_ascii_alphabetic()).collect();
    if b.is_empty() {
        return String::new();
    }
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut i = 0usize;

    // Leading silent letter pairs
    if n >= 2 {
        match (b[0], b[1]) {
            (b'k', b'n') | (b'g', b'n') | (b'p', b'n') | (b'a', b'e') | (b'w', b'r') => i = 1,
            _ => {}
        }
    }

    let is_vowel = |c: u8| matches!(c, b'a' | b'e' | b'i' | b'o' | b'u');

    while i < n {
        let c = b[i];
        let prev = if i > 0 { Some(b[i - 1]) } else { None };
        let next = if i + 1 < n { Some(b[i + 1]) } else { None };
        let next2 = if i + 2 < n { Some(b[i + 2]) } else { None };

        // Skip duplicate adjacent consonants (except 'c')
        if c != b'c' && prev == Some(c) {
            i += 1;
            continue;
        }

        match c {
            b'a' | b'e' | b'i' | b'o' | b'u' => {
                if i == 0 {
                    out.push(c.to_ascii_uppercase() as char);
                }
            }
            b'b' => {
                if !(i + 1 == n && prev == Some(b'm')) {
                    out.push('B');
                }
            }
            b'c' => {
                if next == Some(b'h') {
                    out.push('X');
                    i += 1;
                } else if matches!(next, Some(b'i' | b'e' | b'y')) {
                    out.push('S');
                } else {
                    out.push('K');
                }
            }
            b'd' => {
                if next == Some(b'g') && matches!(next2, Some(b'e' | b'i' | b'y')) {
                    out.push('J');
                    i += 1;
                } else {
                    out.push('T');
                }
            }
            b'f' => out.push('F'),
            b'g' => {
                if next == Some(b'h') && next2.is_some_and(|x| !is_vowel(x)) {
                    // silent gh
                } else if matches!(next, Some(b'i' | b'e' | b'y')) {
                    out.push('J');
                } else if !(i + 1 == n && prev == Some(b'n')) {
                    out.push('K');
                }
            }
            b'h' => {
                if next.is_some_and(is_vowel) && !prev.is_some_and(is_vowel) {
                    out.push('H');
                }
            }
            b'j' => out.push('J'),
            b'k' => {
                if prev != Some(b'c') {
                    out.push('K');
                }
            }
            b'l' => out.push('L'),
            b'm' => out.push('M'),
            b'n' => out.push('N'),
            b'p' => {
                if next == Some(b'h') {
                    out.push('F');
                    i += 1;
                } else {
                    out.push('P');
                }
            }
            b'q' => out.push('K'),
            b'r' => out.push('R'),
            b's' => {
                if next == Some(b'h') {
                    out.push('X');
                    i += 1;
                } else {
                    out.push('S');
                }
            }
            b't' => {
                if next == Some(b'h') {
                    out.push('0');
                    i += 1;
                } else if next == Some(b'i') && matches!(next2, Some(b'o' | b'a')) {
                    out.push('X');
                } else {
                    out.push('T');
                }
            }
            b'v' => out.push('F'),
            b'w' | b'y' => {
                if next.is_some_and(is_vowel) {
                    out.push(c.to_ascii_uppercase() as char);
                }
            }
            b'x' => {
                out.push('K');
                out.push('S');
            }
            b'z' => out.push('S'),
            _ => {}
        }
        i += 1;
    }
    out
}

fn levenshtein_with_scratch(a: &str, b: &str, scratch: &mut LevenshteinScratch) -> usize {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.is_empty() {
        return bb.len();
    }
    if bb.is_empty() {
        return ab.len();
    }
    let cols = bb.len() + 1;
    scratch.prev.clear();
    scratch.prev.extend(0..cols);
    scratch.curr.resize(cols, 0);
    for (i, &ca) in ab.iter().enumerate() {
        scratch.curr[0] = i + 1;
        for (j, &cb) in bb.iter().enumerate() {
            let cost = usize::from(ca != cb);
            scratch.curr[j + 1] = (scratch.prev[j + 1] + 1)
                .min(scratch.curr[j] + 1)
                .min(scratch.prev[j] + cost);
        }
        std::mem::swap(&mut scratch.prev, &mut scratch.curr);
    }
    scratch.prev[bb.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, term: &str, aliases: &str) -> DictionaryEntry {
        DictionaryEntry {
            id,
            term: term.to_string(),
            hint: String::new(),
            aliases: aliases.to_string(),
        }
    }

    /// Unoptimized reference implementation mirroring the pre-optimization behavior
    /// for exact parity testing.
    fn reference_apply(text: &str, entries: &[DictionaryEntry]) -> String {
        if text.trim().is_empty() || entries.is_empty() {
            return text.to_string();
        }
        let mut alias_pairs: Vec<(&str, &str)> = Vec::new();
        for e in entries {
            let term = e.term.trim();
            if term.is_empty() {
                continue;
            }
            for raw_alias in e.aliases.split(',') {
                let alias = raw_alias.trim();
                if !alias.is_empty() && !alias.eq_ignore_ascii_case(term) {
                    alias_pairs.push((alias, term));
                }
            }
        }
        alias_pairs.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

        let mut out = text.to_string();
        for (alias, term) in alias_pairs {
            let lower_text = out.to_ascii_lowercase();
            let lower_needle = alias.to_ascii_lowercase();
            if lower_text.len() != out.len() || lower_needle.len() != alias.len() || alias.is_empty() {
                continue;
            }
            let bytes = out.as_bytes();
            let mut next_out = String::with_capacity(out.len());
            let mut i = 0usize;
            while i < out.len() {
                if lower_text[i..].starts_with(&lower_needle) {
                    let end = i + alias.len();
                    let left_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                    let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
                    if left_ok && right_ok {
                        next_out.push_str(term);
                        i = end;
                        continue;
                    }
                }
                let ch = out[i..].chars().next().unwrap();
                next_out.push(ch);
                i += ch.len_utf8();
            }
            out = next_out;
        }

        let targets: Vec<(&str, String, String, usize)> = entries
            .iter()
            .filter_map(|e| {
                let term = e.term.trim();
                if !is_distinctive_for_phonetic(term) {
                    return None;
                }
                let norm = normalize_alpha(term);
                let meta = metaphone(&norm);
                if meta.len() < 3 {
                    return None;
                }
                let word_count = term.split_whitespace().count().max(1);
                Some((term, norm, meta, word_count))
            })
            .collect();
        if targets.is_empty() {
            return out;
        }

        let mut tokens: Vec<(usize, usize)> = Vec::new();
        let mut in_tok = false;
        let mut start = 0usize;
        for (idx, ch) in out.char_indices() {
            if ch.is_whitespace() {
                if in_tok {
                    tokens.push((start, idx));
                    in_tok = false;
                }
            } else if !in_tok {
                start = idx;
                in_tok = true;
            }
        }
        if in_tok {
            tokens.push((start, out.len()));
        }
        if tokens.is_empty() {
            return out;
        }

        let mut res = String::with_capacity(out.len() + 16);
        let mut cursor = 0usize;
        let mut ti = 0usize;
        let mut scratch = LevenshteinScratch::new();
        while ti < tokens.len() {
            let mut matched: Option<(usize, &str, &str, &str)> = None;
            let max_span = (tokens.len() - ti).min(4);
            'span: for span in (1..=max_span).rev() {
                let span_start = tokens[ti].0;
                let span_end = tokens[ti + span - 1].1;
                let (lead_p, core, trail_p) = split_edge_punct(&out[span_start..span_end]);
                if core.is_empty() {
                    continue;
                }
                let cand_norm = normalize_alpha(core);
                if cand_norm.len() < 4 {
                    continue;
                }
                let cand_meta = metaphone(&cand_norm);
                if cand_meta.len() < 3 {
                    continue;
                }
                for (term, tgt_norm, tgt_meta, word_count) in &targets {
                    let max_words_for_tgt = (word_count + 2).min(4);
                    let min_words_for_tgt = word_count.saturating_sub(1).max(1);
                    if span < min_words_for_tgt || span > max_words_for_tgt {
                        continue;
                    }
                    if core.eq_ignore_ascii_case(term) {
                        if core != *term {
                            matched = Some((span, lead_p, *term, trail_p));
                            break 'span;
                        }
                        continue;
                    }
                    let len_max = cand_norm.len().max(tgt_norm.len());
                    let len_min = cand_norm.len().min(tgt_norm.len());
                    if len_min * 100 < len_max * 55 {
                        continue;
                    }
                    let meta_dist = levenshtein_with_scratch(&cand_meta, tgt_meta, &mut scratch);
                    let char_dist = levenshtein_with_scratch(&cand_norm, tgt_norm, &mut scratch);
                    let char_sim = 1.0 - (char_dist as f32 / len_max.max(1) as f32);
                    let is_match = (meta_dist == 0 && tgt_meta.len() >= 4 && char_sim >= 0.50)
                        || (meta_dist == 1 && tgt_meta.len() >= 4 && char_sim >= 0.62)
                        || (meta_dist <= 2 && tgt_meta.len() >= 9 && char_sim >= 0.65);
                    if is_match {
                        matched = Some((span, lead_p, *term, trail_p));
                        break 'span;
                    }
                }
            }
            if let Some((span, lead_p, term, trail_p)) = matched {
                let span_start = tokens[ti].0;
                let span_end = tokens[ti + span - 1].1;
                res.push_str(&out[cursor..span_start]);
                res.push_str(lead_p);
                res.push_str(term);
                res.push_str(trail_p);
                cursor = span_end;
                ti += span;
            } else {
                ti += 1;
            }
        }
        res.push_str(&out[cursor..]);
        res
    }

    #[test]
    fn compiled_dictionary_aliases_and_phonetic_parity() {
        let entries = vec![
            entry(1, "GPUI", "GPU eye, GPU"),
            entry(2, "PyAnnote", "pie a note"),
            entry(3, "Supabase", ""),
            entry(4, "WeSpeaker", ""),
            entry(5, "SpongeBob SquarePants", ""),
            entry(6, "VueJS", ""),
        ];
        let compiled = CompiledDictionary::new(&entries);

        let cases = [
            // Longest alias wins ("GPU eye" before "GPU"), whole-word boundaries respected
            ("We use gpu eye and GPU, not gpuing.", "We use GPUI and GPUI, not gpuing."),
            // Alias with punctuation and case insensitivity
            ("Try (Pie A Note) today!", "Try (PyAnnote) today!"),
            // Phonetic 1-edit match across 2 words
            ("Connect to super base, please.", "Connect to Supabase, please."),
            // Exact phonetic match across 2 words
            ("Run we speaker for diarization.", "Run WeSpeaker for diarization."),
            // 2-edit phonetic match on long multi-word term (tgt_meta.len() >= 9)
            ("Watch sponjbob squar pant later.", "Watch SpongeBob SquarePants later."),
            // Case-normalization for 3-char metaphone target (VueJS -> FJS)
            ("Migrating vuejs components.", "Migrating VueJS components."),
            // Ordinary short words must not be corrupted
            ("The comma is super nice.", "The comma is super nice."),
            // UTF-8 preservation
            ("Café with super base — naïve!", "Café with Supabase — naïve!"),
        ];

        for (input, expected) in cases {
            let ref_out = reference_apply(input, &entries);
            assert_eq!(ref_out, expected, "reference mismatch for: {input}");
            assert_eq!(compiled.apply(input), ref_out, "compiled mismatch for: {input}");
            assert_eq!(
                apply_dictionary_to_transcript(input, &entries),
                ref_out,
                "one-shot mismatch for: {input}"
            );
        }

        // Also verify exact parity on a 3-word window edge case.
        let edge = "Run we speaker on audio.";
        assert_eq!(compiled.apply(edge), reference_apply(edge, &entries));
    }

    #[test]
    fn compiled_dictionary_preserves_entry_order_tie_breaking() {
        // Both targets have identical metaphone ("SPBS") and equal char similarity to "super base"
        // (both differ only in capitalization or 1 char), so the earlier entry in `entries` must win.
        let entries_a_first = vec![
            entry(1, "Supabase", ""),
            entry(2, "Supabase", ""),
        ];
        let entries_b_first = vec![
            entry(2, "Supabase", ""),
            entry(1, "Supabase", ""),
        ];

        // Use two distinct spellings that both phonetically match "super base" identically.
        let entries_order_1 = vec![
            entry(1, "Supabase", ""),
            entry(2, "Sypabase", ""),
        ];
        let entries_order_2 = vec![
            entry(2, "Sypabase", ""),
            entry(1, "Supabase", ""),
        ];

        assert_eq!(
            CompiledDictionary::new(&entries_a_first).apply("using super base"),
            "using Supabase"
        );
        assert_eq!(
            CompiledDictionary::new(&entries_b_first).apply("using super base"),
            "using Supabase"
        );
        assert_eq!(
            CompiledDictionary::new(&entries_order_1).apply("using super base"),
            "using Supabase"
        );
        assert_eq!(
            CompiledDictionary::new(&entries_order_2).apply("using super base"),
            "using Sypabase"
        );
    }

    #[test]
    fn compiled_dictionary_matches_position_zero_phonetic_edits() {
        // Position-0 metaphone difference:
        // "pyannote" -> metaphone "PYNT" (len 4)
        // "byannote" -> metaphone "BYNT" (len 4, differs at index 0 -> meta_dist == 1, char_sim = 7/8 = 0.875 >= 0.62)
        // "supabase" -> metaphone "SPBS" (len 4)
        // "fupabase" -> metaphone "FPBS" (len 4, differs at index 0 -> meta_dist == 1, char_sim = 7/8 = 0.875 >= 0.62)
        let entries = vec![
            entry(1, "PyAnnote", ""),
            entry(2, "Supabase", ""),
        ];
        let compiled = CompiledDictionary::new(&entries);

        assert_eq!(metaphone("pyannote"), "PYNT");
        assert_eq!(metaphone("byannote"), "BYNT");
        assert_eq!(compiled.apply("Testing byannote diarization"), "Testing PyAnnote diarization");

        assert_eq!(metaphone("supabase"), "SPBS");
        assert_eq!(metaphone("fupabase"), "FPBS");
        assert_eq!(compiled.apply("Querying fupabase now"), "Querying Supabase now");
    }

    #[test]
    fn compiled_dictionary_empty_and_whitespace() {
        let empty = CompiledDictionary::new(&[]);
        assert_eq!(empty.apply("hello world"), "hello world");

        let compiled = CompiledDictionary::new(&[entry(1, "Supabase", "super base")]);
        assert_eq!(compiled.apply(""), "");
        assert_eq!(compiled.apply("   "), "   ");
    }
}
