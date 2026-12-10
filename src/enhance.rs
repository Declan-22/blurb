//! On-demand local AI note enhancement backed by the isolated `blurb-llm` worker binary
//! (`llama-cpp-2` + Vulkan GPU on Windows / Metal on macOS) + pure-Rust verbatim citation grounding.
//!
//! Memory lifecycle:
//! - LLM is NEVER loaded at startup (idle RAM stays <100 MB).
//! - Calling `EnhanceSession::start(...)` spawns `blurb-llm`, pipes the structured prompt,
//!   and streams Markdown tokens live into the UI.
//! - The instant generation finishes or is cancelled, `blurb-llm` exits so the OS reclaims
//!   100% of GPU VRAM and CPU RAM immediately, with zero `ggml` symbol conflict with `transcribe-cpp`.

use std::collections::{HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::persist::{SpeakerChannel, TranscriptSegment};

fn resolve_llm_worker_path() -> PathBuf {
    let exe_name = if cfg!(target_os = "windows") {
        "blurb-llm.exe"
    } else {
        "blurb-llm"
    };
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let sibling = dir.join(exe_name);
            if sibling.exists() {
                return sibling;
            }
        }
    }
    PathBuf::from(exe_name)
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

            let worker_path = resolve_llm_worker_path();
            if !worker_path.exists() {
                push(EnhanceEvent::Error(
                    "blurb-llm worker not built yet — run `cargo build --workspace` once."
                        .to_string(),
                ));
                return;
            }

            let mut cmd = Command::new(&worker_path);
            cmd.arg(&model_path)
                .env_remove("GGML_VK_DISABLE_HOST_VISIBLE_VIDMEM")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    push(EnhanceEvent::Error(format!(
                        "Failed to start blurb-llm worker: {e}"
                    )));
                    return;
                }
            };

            let (prefix, body, suffix) =
                build_prompt_parts(&meeting_title, &raw_notes, &segments);
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(prefix.as_bytes());
                let _ = stdin.write_all(&[0]);
                let _ = stdin.write_all(body.as_bytes());
                let _ = stdin.write_all(&[0]);
                let _ = stdin.write_all(suffix.as_bytes());
                // Drop stdin to send EOF so blurb-llm starts immediately
            }

            // Stream @@STATUS: / @@ERROR: lines from stderr on a tiny helper thread
            let err_events = events_bg.clone();
            let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
            let last_err_bg = last_error.clone();
            let stderr_handle = child.stderr.take().map(|stderr| {
                std::thread::spawn(move || {
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().map_while(Result::ok) {
                        if let Some(st) = line.strip_prefix("@@STATUS:") {
                            if let Ok(mut q) = err_events.lock() {
                                q.push_back(EnhanceEvent::Status(st.to_string()));
                            }
                        } else if let Some(er) = line.strip_prefix("@@ERROR:") {
                            if let Ok(mut slot) = last_err_bg.lock() {
                                *slot = Some(er.to_string());
                            }
                        }
                    }
                })
            });

            // Stream raw UTF-8 tokens from stdout live into the UI
            let mut full_text = String::new();
            let mut utf8_carry: Vec<u8> = Vec::new();
            if let Some(mut stdout) = child.stdout.take() {
                let mut buf = [0u8; 256];
                loop {
                    if stop_bg.load(Ordering::Relaxed) {
                        let _ = child.kill();
                        break;
                    }
                    match stdout.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            utf8_carry.extend_from_slice(&buf[..n]);
                            let valid_up_to = match std::str::from_utf8(&utf8_carry) {
                                Ok(_) => utf8_carry.len(),
                                Err(e) => e.valid_up_to(),
                            };
                            if valid_up_to > 0 {
                                let chunk = String::from_utf8_lossy(&utf8_carry[..valid_up_to])
                                    .into_owned();
                                utf8_carry.drain(..valid_up_to);
                                if !chunk.is_empty() {
                                    full_text.push_str(&chunk);
                                    push(EnhanceEvent::Token(chunk));
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
            }

            if !utf8_carry.is_empty() {
                let tail = String::from_utf8_lossy(&utf8_carry).into_owned();
                full_text.push_str(&tail);
                push(EnhanceEvent::Token(tail));
            }

            let status = child.wait();
            if let Some(h) = stderr_handle {
                let _ = h.join();
            }

            if stop_bg.load(Ordering::Relaxed) {
                push(EnhanceEvent::Finished(String::new()));
                return;
            }

            if let Ok(Some(err_msg)) = last_error.lock().map(|g| g.clone()) {
                push(EnhanceEvent::Error(err_msg));
                return;
            }

            if !status.map(|s| s.success()).unwrap_or(false) && full_text.trim().is_empty() {
                push(EnhanceEvent::Error(
                    "LLM worker exited unexpectedly".to_string(),
                ));
                return;
            }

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
        if trimmed.is_empty()
            || trimmed.starts_with("Others:")
            || trimmed.starts_with("Me:")
            || trimmed.starts_with("Topic:")
        {
            continue;
        }
        // Collapse `## Heading`, `### Heading`, etc. into single `# Heading` and strip
        // leading numbering like `1. `, `2) `, `3: `.
        let hash_count = trimmed.bytes().take_while(|&b| b == b'#').count();
        if hash_count >= 1
            && hash_count <= 6
            && trimmed.as_bytes().get(hash_count) == Some(&b' ')
        {
            let rest = strip_heading_number(trimmed[hash_count + 1..].trim());
            if rest.is_empty() {
                continue;
            }
            let key = rest.to_ascii_lowercase();
            if !seen_headings.insert(key) {
                skipping_dup_section = true;
                continue;
            }
            skipping_dup_section = false;
            // If the previous emitted entry was also an empty `# Heading` with no body lines
            // underneath it, replace that empty parent heading instead of stacking double headers.
            if normalized.last().is_some_and(|l| l.starts_with("# ")) {
                normalized.pop();
            } else if !normalized.is_empty() {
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
    // Drop any trailing empty heading at the very end of the document
    while normalized.last().is_some_and(|l| l.starts_with("# ") || l.is_empty()) {
        normalized.pop();
    }
    normalized.join("\n")
}

/// Strip leading numbering prefixes from headings (`1. Foo`, `2) Foo`, `3: Foo` -> `Foo`).
fn strip_heading_number(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i < bytes.len() && matches!(bytes[i], b'.' | b')' | b':') {
        s[i + 1..].trim_start()
    } else {
        s
    }
}

fn clean_model_output(raw: &str) -> String {
    normalize_enhanced_markdown(raw)
}

/// Format a millisecond offset as `MM:SS`.
pub fn format_timestamp_ms(ms: i64) -> String {
    let secs = (ms.max(0)) / 1000;
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Build the `(prefix, transcript_body, suffix)` Qwen3 ChatML parts sent to `blurb-llm`
/// so `blurb-llm` can tokenize and truncate only the transcript body if needed.
fn build_prompt_parts(
    title: &str,
    raw_notes: &str,
    segments: &[TranscriptSegment],
) -> (String, String, String) {
    let user_headings: Vec<&str> = raw_notes
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("# ") && l.len() > 2)
        .collect();

    let headings_rule = if user_headings.is_empty() {
        "Organize the summary into clear `# Heading` sections covering every key topic.".to_string()
    } else {
        format!(
            "Include these `# Heading` sections from the rough notes: {}, plus additional `# Heading` sections for other topics discussed.",
            user_headings.join(", ")
        )
    };

    let system = format!(
        "You summarize spoken transcripts and rough notes into concise, well-written Markdown notes. /no_think\n\
        - {headings_rule}\n\
        - Synthesize and paraphrase into clean notes — NEVER copy or echo raw transcript lines.\n\
        - Use clean, unnumbered `# Heading` lines (NEVER number headings like `1. ...` and NEVER output a heading without text underneath it). Mix short plain paragraphs with `- ` bullets (and `  - ` sub-bullets where helpful), and use `[ ] ` only for real action items.\n\
        - Keep concrete names, dates, numbers, and decisions. No `**bold**`, no repeated points, no filler."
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

    let prefix = format!(
        "<|im_start|>system\n{system}<|im_end|>\n\
         <|im_start|>user\n\
         Summarize the following recording into structured Markdown notes.\n\n\
         Title: {title_str}\n\
         Rough Notes:\n{notes_str}\n\n\
         Spoken Content:\n"
    );
    let suffix = "\n\nWrite the summarized Markdown notes now (do NOT copy raw sentences verbatim; start directly with `# `):\n<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n# ".to_string();

    // Merge consecutive segments into clean prose paragraphs without `Me:`/`Others:` prefixes
    // so small models never parrot transcript speaker lines.
    let mut transcript_block = String::new();
    let mut last_channel: Option<SpeakerChannel> = None;
    let mut para_len = 0usize;
    for seg in segments {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        if last_channel == Some(seg.channel) && para_len < 420 {
            transcript_block.push(' ');
            transcript_block.push_str(text);
            para_len += text.len() + 1;
        } else {
            if !transcript_block.is_empty() {
                transcript_block.push('\n');
            }
            transcript_block.push_str(text);
            last_channel = Some(seg.channel);
            para_len = text.len();
        }
    }
    if transcript_block.trim().is_empty() {
        transcript_block.push_str("(no transcript recorded)\n");
    }

    (prefix, transcript_block, suffix)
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
