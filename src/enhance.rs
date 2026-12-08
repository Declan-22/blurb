//! On-demand local AI note enhancement backed by `llama-cpp-2` (Vulkan GPU on Windows,
//! Metal on macOS, automatic CPU fallback) + pure-Rust verbatim citation grounding.
//!
//! Memory lifecycle:
//! - LLM is NEVER loaded at startup (idle RAM stays <100 MB).
//! - Calling `EnhanceSession::start(...)` loads the GGUF model, streams header-anchored
//!   Markdown notes live into the UI, then explicitly drops `LlamaContext` + `LlamaModel`
//!   and calls `trim_working_set()` so RSS snaps back to <100 MB immediately.

use std::collections::{HashSet, VecDeque};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;

use crate::persist::{SpeakerChannel, TranscriptSegment};

static LLAMA_BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();

fn get_llama_backend() -> Result<&'static LlamaBackend, String> {
    LLAMA_BACKEND
        .get_or_init(|| LlamaBackend::init().map_err(|e| format!("llama backend init failed: {e}")))
        .as_ref()
        .map_err(|e| e.clone())
}

#[derive(Clone, Debug)]
pub enum EnhanceEvent {
    Status(String),
    Token(String),
    Finished(String),
    Error(String),
}

pub struct EnhanceSession {
    pub meeting_id: i64,
    stop_flag: Arc<AtomicBool>,
    events: Arc<Mutex<VecDeque<EnhanceEvent>>>,
}

impl EnhanceSession {
    pub fn start(
        meeting_id: i64,
        model_path: PathBuf,
        meeting_title: String,
        raw_notes: String,
        segments: Vec<TranscriptSegment>,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let events = Arc::new(Mutex::new(VecDeque::new()));

        let stop_bg = stop_flag.clone();
        let events_bg = events.clone();

        std::thread::spawn(move || {
            let push = |ev: EnhanceEvent| {
                if let Ok(mut q) = events_bg.lock() {
                    q.push_back(ev);
                }
            };

            push(EnhanceEvent::Status("Loading local model…".to_string()));

            let backend = match get_llama_backend() {
                Ok(b) => b,
                Err(e) => {
                    push(EnhanceEvent::Error(e));
                    return;
                }
            };

            // Offload all layers to Vulkan GPU on Windows (or Metal on macOS);
            // llama.cpp automatically falls back to CPU if no GPU device is present.
            let model_params = LlamaModelParams::default().with_n_gpu_layers(99);
            let model = match LlamaModel::load_from_file(backend, &model_path, &model_params) {
                Ok(m) => m,
                Err(e) => {
                    push(EnhanceEvent::Error(format!("Failed to load LLM: {e}")));
                    return;
                }
            };

            if stop_bg.load(Ordering::Relaxed) {
                drop(model);
                crate::transcribe::trim_working_set();
                push(EnhanceEvent::Finished(String::new()));
                return;
            }

            let n_ctx: u32 = 8192;
            let n_batch: u32 = 512;
            let ctx_params = LlamaContextParams::default()
                .with_n_ctx(NonZeroU32::new(n_ctx))
                .with_n_batch(n_batch);
            let mut ctx = match model.new_context(backend, ctx_params) {
                Ok(c) => c,
                Err(e) => {
                    push(EnhanceEvent::Error(format!(
                        "Failed to create LLM context: {e}"
                    )));
                    return;
                }
            };

            let vocab = model.vocab();
            let max_prompt_tokens = (n_ctx as usize).saturating_sub(1400).max(1024);
            let tokens = build_bounded_prompt_tokens(
                &vocab,
                &meeting_title,
                &raw_notes,
                &segments,
                max_prompt_tokens,
            );

            push(EnhanceEvent::Status("Reading notes & transcript…".to_string()));

            // Decode prompt in `n_batch`-sized chunks so long transcripts never overflow
            let mut batch = LlamaBatch::new(n_batch as usize, 1);
            let total_prompt = tokens.len();
            let mut offset = 0usize;
            while offset < total_prompt {
                if stop_bg.load(Ordering::Relaxed) {
                    drop(ctx);
                    drop(model);
                    crate::transcribe::trim_working_set();
                    push(EnhanceEvent::Finished(String::new()));
                    return;
                }
                let end = (offset + n_batch as usize).min(total_prompt);
                batch.clear();
                for (i, &tok) in tokens[offset..end].iter().enumerate() {
                    let pos = (offset + i) as i32;
                    let is_last = (offset + i + 1) == total_prompt;
                    if let Err(e) = batch.add(tok, pos, &[0], is_last) {
                        drop(ctx);
                        drop(model);
                        crate::transcribe::trim_working_set();
                        push(EnhanceEvent::Error(format!("Batch add failed: {e}")));
                        return;
                    }
                }
                if let Err(e) = ctx.decode(&mut batch) {
                    drop(ctx);
                    drop(model);
                    crate::transcribe::trim_working_set();
                    push(EnhanceEvent::Error(format!("Prompt decode failed: {e}")));
                    return;
                }
                offset = end;
            }

            let mut sampler = LlamaSampler::chain_simple([
                LlamaSampler::penalties(vocab.n_tokens(), 128, 1.15, 0.1, 0.1),
                LlamaSampler::temp(0.3),
                LlamaSampler::top_p(0.9, 1),
                LlamaSampler::dist(42),
            ]);

            let mut n_cur = total_prompt as i32;
            let max_gen = 1280i32;
            let mut generated = 0i32;
            let mut utf8_carry: Vec<u8> = Vec::new();
            // We pre-seed `# ` at the end of the assistant prompt so the model is guaranteed
            // to start with a Markdown heading instead of echoing the transcript.
            let mut full_text = String::from("# ");
            let mut first_token = true;
            push(EnhanceEvent::Token("# ".to_string()));

            while generated < max_gen && (n_cur as u32) < n_ctx {
                if stop_bg.load(Ordering::Relaxed) {
                    break;
                }
                let token = sampler.sample(&ctx, batch.n_tokens() - 1);
                sampler.accept(token);

                if vocab.is_eog(token) {
                    break;
                }

                let piece = vocab.token_to_piece(token, false, None);
                if !piece.is_empty() {
                    utf8_carry.extend_from_slice(&piece);
                    if let Ok(s) = std::str::from_utf8(&utf8_carry) {
                        if !s.is_empty() {
                            if first_token {
                                first_token = false;
                                push(EnhanceEvent::Status(String::new()));
                            }
                            full_text.push_str(s);
                            push(EnhanceEvent::Token(s.to_string()));
                            utf8_carry.clear();
                        }
                    } else if utf8_carry.len() > 8 {
                        let lossy = String::from_utf8_lossy(&utf8_carry).into_owned();
                        full_text.push_str(&lossy);
                        push(EnhanceEvent::Token(lossy));
                        utf8_carry.clear();
                    }
                }

                batch.clear();
                if batch.add(token, n_cur, &[0], true).is_err() {
                    break;
                }
                n_cur += 1;
                generated += 1;

                if ctx.decode(&mut batch).is_err() {
                    break;
                }
            }

            if !utf8_carry.is_empty() {
                let tail = String::from_utf8_lossy(&utf8_carry).into_owned();
                full_text.push_str(&tail);
                push(EnhanceEvent::Token(tail));
            }

            // Explicitly unload LLM context & weights and reclaim working set immediately
            drop(ctx);
            drop(model);
            crate::transcribe::trim_working_set();

            let cleaned = clean_model_output(&full_text);
            push(EnhanceEvent::Finished(cleaned));
        });

        Self {
            meeting_id,
            stop_flag,
            events,
        }
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }

    pub fn drain_events(&self) -> Vec<EnhanceEvent> {
        let Ok(mut q) = self.events.lock() else {
            return Vec::new();
        };
        q.drain(..).collect()
    }
}

impl Drop for EnhanceSession {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Strip any accidental `<think>...</think>` wrapper, normalize `##`/`###` headings to `# `,
/// remove `**bold**` markdown markers, preserve nested `  - ` indentation, deduplicate any
/// repeated headings/bullets, and drop stray blank lines between items.
pub fn normalize_enhanced_markdown(raw: &str) -> String {
    let s = if let Some(end) = raw.find("</think>") {
        &raw[end + "</think>".len()..]
    } else {
        raw
    };
    let mut lines: Vec<String> = s
        .trim()
        .lines()
        .map(|l| l.replace("**", ""))
        .collect();
    while let Some(first) = lines.first() {
        let f = first.trim();
        if f.is_empty()
            || f.starts_with("Meeting Title:")
            || f.starts_with("Title:")
            || f.starts_with("```")
        {
            lines.remove(0);
        } else {
            break;
        }
    }
    while let Some(last) = lines.last() {
        if last.trim().starts_with("```") || last.trim().is_empty() {
            lines.pop();
        } else {
            break;
        }
    }

    let mut normalized: Vec<String> = Vec::with_capacity(lines.len());
    let mut seen_headings: HashSet<String> = HashSet::new();
    let mut seen_lines: HashSet<String> = HashSet::new();
    let mut skipping_dup_section = false;

    for raw_line in lines {
        let leading_spaces = raw_line.bytes().take_while(|&b| b == b' ').count();
        let trimmed = raw_line[leading_spaces..].trim();
        if trimmed.is_empty() {
            continue;
        }
        // Collapse `## Heading`, `### Heading`, etc. into single `# Heading`
        let hash_count = trimmed.bytes().take_while(|&b| b == b'#').count();
        if hash_count >= 1
            && hash_count <= 6
            && trimmed.as_bytes().get(hash_count) == Some(&b' ')
        {
            let rest = trimmed[hash_count + 1..].trim();
            let key = rest.to_ascii_lowercase();
            if !seen_headings.insert(key) {
                skipping_dup_section = true;
                continue;
            }
            skipping_dup_section = false;
            if !normalized.is_empty() {
                normalized.push(String::new());
            }
            normalized.push(format!("# {rest}"));
            continue;
        }

        if skipping_dup_section {
            continue;
        }

        let norm_key = trimmed.to_ascii_lowercase();
        if norm_key.len() > 16 && !seen_lines.insert(norm_key) {
            continue;
        }

        // Preserve nested indentation for bullets/checklists (2 spaces per level, max 2 levels)
        let indent_levels = (leading_spaces / 2).min(2);
        let indent_prefix = "  ".repeat(indent_levels);
        normalized.push(format!("{indent_prefix}{trimmed}"));
    }
    normalized.join("\n")
}

fn clean_model_output(raw: &str) -> String {
    normalize_enhanced_markdown(raw)
}

/// Format a millisecond offset as `MM:SS`.
pub fn format_timestamp_ms(ms: i64) -> String {
    let secs = (ms.max(0)) / 1000;
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Build tokenized Qwen3 ChatML prompt with `/no_think` that NEVER truncates the
/// closing `<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n` suffix (truncating
/// only the transcript body if it exceeds `max_prompt_tokens`) and has zero example leakage.
fn build_bounded_prompt_tokens(
    vocab: &llama_cpp_2::vocab::LlamaVocab<'_>,
    title: &str,
    raw_notes: &str,
    segments: &[TranscriptSegment],
    max_prompt_tokens: usize,
) -> Vec<llama_cpp_2::token::LlamaToken> {
    let user_headings: Vec<&str> = raw_notes
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("# ") && l.len() > 2)
        .collect();

    let headings_rule = if user_headings.is_empty() {
        "Create as many `# Heading` sections as needed to thoroughly cover every distinct topic and point in the transcript from beginning to end.".to_string()
    } else {
        format!(
            "Replicate these exact `# Heading` sections from the user's rough notes and expand them using the transcript: {}. Also add as many additional `# Heading` sections as needed for every other topic covered in the transcript.",
            user_headings.join(", ")
        )
    };

    let system = format!(
        "You turn audio transcripts (videos, lectures, meetings, podcasts, or voice memos) and rough notes into crisp, specific, high-signal plain Markdown notes. /no_think\n\
        Rules:\n\
        1. {headings_rule}\n\
        2. Follow the transcript chronologically from start to finish. Capture concrete details: specific names, places, numbers, tools, examples, and takeaways — NEVER write vague filler like \"The system will...\".\n\
        3. ALWAYS use a single `# ` for every heading (NEVER `## ` or `### `).\n\
        4. Mix short plain paragraphs, `- ` bullets, and indented `  - ` sub-bullets naturally — not everything needs to be a bullet point, and NEVER start lines with robotic `Topic:` or `Goal:` labels.\n\
        5. Only use `[ ] ` checklists when concrete action items or tasks were actually mentioned.\n\
        6. NEVER repeat a heading or restate the same point twice. NEVER use `**bold**`, `*italic*`, speaker labels (`Me:`, `Others:`), or timestamps.\n\
        7. Only use facts from the transcript and rough notes. Start immediately with the first `# Heading`."
    );

    let title_str = if title.trim().is_empty() {
        "Untitled note"
    } else {
        title.trim()
    };
    let notes_str = if raw_notes.trim().is_empty() {
        "(none)"
    } else {
        raw_notes.trim()
    };

    let has_mic = segments.iter().any(|s| s.channel == SpeakerChannel::Mic);
    let has_desktop = segments.iter().any(|s| s.channel == SpeakerChannel::Desktop);
    let multi_channel = has_mic && has_desktop;

    let prefix = format!(
        "<|im_start|>system\n{system}<|im_end|>\n\
         <|im_start|>user\n\
         Topic: {title_str}\n\n\
         Rough Notes:\n{notes_str}\n\n\
         Transcript:\n"
    );
    // Recency-anchored closing instruction + pre-seeded `# ` heading forces synthesis mode
    // and prevents small models from ever echoing the transcript.
    let suffix = "\n\nNow write the structured Markdown notes covering all key points from the transcript above (starting with `# `):\n<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n# ";

    let mut prefix_toks = vocab.tokenize(prefix.as_bytes(), false, true);
    let suffix_toks = vocab.tokenize(suffix.as_bytes(), false, true);

    // Merge consecutive segments from the same speaker into coherent paragraphs.
    // Omit speaker prefixes completely for single-channel audio (e.g. YouTube videos / lectures)
    // so the model reads clean prose and never parrots `Others:`.
    let mut transcript_block = String::new();
    let mut last_speaker: Option<&str> = None;
    let mut para_len = 0usize;
    for seg in segments {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        let who = match seg.channel {
            SpeakerChannel::Mic => "Me",
            SpeakerChannel::Desktop => {
                if seg.speaker_label.trim().is_empty() {
                    "Speaker"
                } else {
                    seg.speaker_label.as_str()
                }
            }
        };
        if last_speaker == Some(who) && para_len < 420 {
            transcript_block.push(' ');
            transcript_block.push_str(text);
            para_len += text.len() + 1;
        } else {
            if !transcript_block.is_empty() {
                transcript_block.push('\n');
            }
            if multi_channel {
                transcript_block.push_str(who);
                transcript_block.push_str(": ");
            }
            transcript_block.push_str(text);
            last_speaker = Some(who);
            para_len = text.len();
        }
    }
    if transcript_block.trim().is_empty() {
        transcript_block.push_str("(no transcript recorded)\n");
    }

    let mut body_toks = vocab.tokenize(transcript_block.as_bytes(), false, true);
    let budget_for_body = max_prompt_tokens.saturating_sub(prefix_toks.len() + suffix_toks.len());
    if body_toks.len() > budget_for_body {
        body_toks.truncate(budget_for_body);
    }

    prefix_toks.extend(body_toks);
    prefix_toks.extend(suffix_toks);
    prefix_toks
}

// ---------- Pure-Rust Verbatim Quote Grounding ----------

#[derive(Clone, Debug)]
pub struct GroundedQuote {
    pub speaker: String,
    pub timestamp: String,
    pub quote: String,
}

/// Pure-Rust BM25-inspired token-overlap matcher that links an enhanced note bullet
/// to its strongest verbatim `TranscriptSegment` (0 MB extra RAM, <1 ms).
pub fn ground_bullet(bullet: &str, segments: &[TranscriptSegment]) -> Option<GroundedQuote> {
    if segments.is_empty() {
        return None;
    }
    let bullet_tokens = content_tokens(bullet);
    if bullet_tokens.len() < 2 {
        return None;
    }

    let mut best_score = 0.0_f32;
    let mut best_seg: Option<&TranscriptSegment> = None;

    for seg in segments {
        let seg_tokens = content_tokens(&seg.text);
        if seg_tokens.is_empty() {
            continue;
        }
        let mut shared_weight = 0.0_f32;
        let mut shared_count = 0usize;
        for tok in &bullet_tokens {
            if seg_tokens.contains(tok) {
                shared_count += 1;
                // Longer content words carry stronger specificity
                shared_weight += 1.0 + (tok.len().min(10) as f32 * 0.12);
            }
        }
        if shared_count == 0 {
            continue;
        }
        let coverage = shared_count as f32 / bullet_tokens.len() as f32;
        let score = shared_weight * (0.5 + coverage);
        if (shared_count >= 2 || coverage >= 0.45) && score > best_score {
            best_score = score;
            best_seg = Some(seg);
        }
    }

    best_seg.map(|seg| {
        let speaker = match seg.channel {
            SpeakerChannel::Mic => "Me".to_string(),
            SpeakerChannel::Desktop => {
                if seg.speaker_label.trim().is_empty() {
                    "Others".to_string()
                } else {
                    seg.speaker_label.clone()
                }
            }
        };
        GroundedQuote {
            speaker,
            timestamp: format_timestamp_ms(seg.start_ms),
            quote: seg.text.trim().to_string(),
        }
    })
}

fn content_tokens(text: &str) -> HashSet<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "that", "this", "with", "from", "have", "were", "been", "will",
        "would", "could", "should", "about", "there", "their", "they", "them", "then", "than",
        "into", "just", "like", "your", "ours", "some", "more", "very", "also", "what", "when",
        "where", "which", "while", "yeah", "okay", "sure", "really", "think", "going",
    ];
    text.split(|c: char| !c.is_alphanumeric())
        .filter_map(|w| {
            let lw = w.to_ascii_lowercase();
            if lw.len() >= 3 && !STOP.contains(&lw.as_str()) {
                Some(lw)
            } else {
                None
            }
        })
        .collect()
}
