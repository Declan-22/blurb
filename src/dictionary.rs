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

use crate::persist::DictionaryEntry;

/// Apply Layers 1 & 2 (explicit aliases + conservative phonetic fuzzy matching) to a
/// finalized transcript segment string.
pub fn apply_dictionary_to_transcript(text: &str, entries: &[DictionaryEntry]) -> String {
    if text.trim().is_empty() || entries.is_empty() {
        return text.to_string();
    }

    // Layer 1: Deterministic explicit "Sounds like" aliases (longest alias first).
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
        out = replace_whole_phrase_ci(&out, alias, term);
    }

    // Layer 2: Phonetic fuzzy matching for distinctive jargon / proper nouns.
    let phonetic_targets: Vec<PhoneticTarget<'_>> = entries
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
            Some(PhoneticTarget {
                term,
                norm,
                meta,
                word_count,
            })
        })
        .collect();

    if phonetic_targets.is_empty() {
        return out;
    }

    apply_phonetic_windows(&out, &phonetic_targets)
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

struct PhoneticTarget<'a> {
    term: &'a str,
    norm: String,
    meta: String,
    word_count: usize,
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

fn replace_whole_phrase_ci(text: &str, needle: &str, replacement: &str) -> String {
    let lower_text = text.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    if lower_text.len() != text.len() || lower_needle.len() != needle.len() || needle.is_empty() {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < text.len() {
        if lower_text[i..].starts_with(&lower_needle) {
            let end = i + needle.len();
            let left_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if left_ok && right_ok {
                out.push_str(replacement);
                i = end;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn apply_phonetic_windows(text: &str, targets: &[PhoneticTarget<'_>]) -> String {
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
    while ti < tokens.len() {
        let mut matched: Option<(usize, &str, &str, &str)> = None; // (span_len, lead_punct, term, trail_punct)
        let max_span = (tokens.len() - ti).min(4);
        // Try longer windows first (up to 4 words) so multi-word phrases match before single words.
        'span: for span in (1..=max_span).rev() {
            let span_start = tokens[ti].0;
            let span_end = tokens[ti + span - 1].1;
            let raw_slice = &text[span_start..span_end];
            let (lead_p, core, trail_p) = split_edge_punct(raw_slice);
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
            for tgt in targets {
                // Keep window size plausible relative to target word count (e.g. "Supabase" can split
                // into 1-3 words like "super base", "SpongeBob SquarePants" into 2-4 words).
                let max_words_for_tgt = (tgt.word_count + 2).min(4);
                let min_words_for_tgt = tgt.word_count.saturating_sub(1).max(1);
                if span < min_words_for_tgt || span > max_words_for_tgt {
                    continue;
                }
                if core.eq_ignore_ascii_case(tgt.term) {
                    // Exact match already (just normalize capitalization if needed)
                    if core != tgt.term {
                        matched = Some((span, lead_p, tgt.term, trail_p));
                        break 'span;
                    }
                    continue;
                }
                if phonetic_match(&cand_norm, &cand_meta, &tgt.norm, &tgt.meta) {
                    matched = Some((span, lead_p, tgt.term, trail_p));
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

fn phonetic_match(cand_norm: &str, cand_meta: &str, tgt_norm: &str, tgt_meta: &str) -> bool {
    // Reject wildly different lengths
    let len_max = cand_norm.len().max(tgt_norm.len());
    let len_min = cand_norm.len().min(tgt_norm.len());
    if len_min * 100 < len_max * 55 {
        return false;
    }
    let meta_dist = levenshtein(cand_meta, tgt_meta);
    let char_dist = levenshtein(cand_norm, tgt_norm);
    let char_sim = 1.0 - (char_dist as f32 / len_max.max(1) as f32);

    // Exact phonetic match (e.g. "we speaker" == "wespeaker", "pie a note" == "pyannote")
    if meta_dist == 0 && tgt_meta.len() >= 4 && char_sim >= 0.50 {
        return true;
    }
    // 1-edit phonetic match for longer terms (e.g. "super base" -> "supabase")
    if meta_dist == 1 && tgt_meta.len() >= 4 && char_sim >= 0.62 {
        return true;
    }
    // 2-edit phonetic match only for very long multi-word terms (e.g. "scoundable square pants" -> "spongebob squarepants")
    if meta_dist <= 2 && tgt_meta.len() >= 9 && char_sim >= 0.65 {
        return true;
    }
    false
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

fn levenshtein(a: &str, b: &str) -> usize {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.is_empty() {
        return bb.len();
    }
    if bb.is_empty() {
        return ab.len();
    }
    let mut prev: Vec<usize> = (0..=bb.len()).collect();
    let mut curr = vec![0usize; bb.len() + 1];
    for (i, &ca) in ab.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in bb.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bb.len()]
}
