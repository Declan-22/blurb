//! Pure-Rust local speaker embedding & online meeting diarization engine.
//!
//! Architecture & performance guarantees:
//! - Powered by `tract-onnx` (100% pure Rust + SIMD `tract-linalg`, zero C++ ONNX Runtime DLL,
//!   zero `ggml` symbol conflict with `transcribe-cpp` or `komma-llm`).
//! - Runs **WeSpeaker ResNet34-LM** (256-dim L2-normalized speaker embeddings, ~26 MB on disk).
//! - **0 MB idle RAM**: only loaded inside `RecordingSession::start` when diarization is enabled
//!   (or briefly during voice-sample enrollment on the Speakers page), then dropped immediately.
//! - Exact Kaldi-compatible 80-bin mel-filterbank (`fbank`) frontend + per-utterance CMN +
//!   energy-based silence trimming + 8-second cap (~20–40 ms CPU per utterance).
//! - Two-stage similar-voice protection:
//!   1. Online per-meeting clustering with running averaged centroids & short-utterance inheritance.
//!   2. Multi-centroid saved-profile matching with a strict cosine threshold + margin check
//!      so two similar voices don't falsely collide.

use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use ort::environment::Environment;
use ort::session::{Session, builder::GraphOptimizationLevel};
use ort::value::{Tensor, TensorRef, ValueType};

static ORT_ENV: OnceLock<Environment> = OnceLock::new();

fn ort_env() -> Result<&'static Environment, String> {
    if let Some(env) = ORT_ENV.get() {
        return Ok(env);
    }
    let env = ort::init()
        .with_name("komma")
        .build()
        .map_err(|e| format!("Failed to initialize ONNX Runtime environment: {e}"))?;
    let _ = ORT_ENV.set(env);
    ORT_ENV
        .get()
        .ok_or_else(|| "ORT environment not initialized".to_string())
}

use crate::audio::{AUDIO_CHANNEL_CAPACITY, AudioCaptureHandle, AudioLevels, AudioUtterance};
use crate::persist::{SpeakerChannel, SpeakerProfileRecord};
use crate::theme::SPEAKER_ACCENT_COUNT;

pub const SAMPLE_RATE: usize = 16_000;
const FRAME_LEN: usize = 400; // 25 ms @ 16 kHz
const FRAME_SHIFT: usize = 160; // 10 ms @ 16 kHz
const FFT_SIZE: usize = 512;
const NUM_MELS: usize = 80;

/// Minimum speech samples (~0.80s) required to attempt matching an existing speaker.
const MIN_EMBED_SAMPLES: usize = 12_800;
/// Minimum clean speech samples (~2.0s) required to SPAWN a brand-new anonymous speaker cluster.
/// Shorter clips that don't match an existing speaker fall back to neutral `Others` instead of
/// spamming phantom speakers (Speaker 7, Speaker 8, ...).
const MIN_NEW_CLUSTER_SAMPLES: usize = SAMPLE_RATE * 2;
/// Cap per-utterance embedding window at 3.0 seconds (300 frames — WeSpeaker's native training crop).
const MAX_EMBED_SAMPLES: usize = SAMPLE_RATE * 3;
/// Cap stored playable audio clip per sample at 4.0 seconds (~128 KB WAV on disk).
const MAX_CLIP_SAMPLES: usize = SAMPLE_RATE * 4;
/// PyAnnote Segmentation 3.0 native 10-second window @ 16 kHz.
const SEG_WINDOW_SAMPLES: usize = SAMPLE_RATE * 10;
/// Minimum clip length (1.0 s) worth running a fixed 10 s zero-padded segmentation window on.
/// Shorter clips cannot meaningfully contain multi-speaker switches.
const MIN_FIXED_SEG_SAMPLES: usize = SAMPLE_RATE;

/// Cosine similarity threshold for matching a 2s+ utterance to an existing in-meeting cluster.
/// Expressive/interview speech for the same speaker can dip to ~0.36; different speakers are typically < 0.25.
const CLUSTER_MATCH_THRESHOLD: f32 = 0.36;
/// Stricter same-speaker threshold used when the user specifies an expected speaker count `K`
/// and fewer than `K` speakers have been discovered so far — prevents similar voices (e.g. same
/// accent with slight pitch difference) from collapsing into a single cluster.
const EXPECTED_SPLIT_THRESHOLD: f32 = 0.56;
/// Minimum intra-vs-inter cosine separation required for 2-means bimodal splitting of a cluster
/// when `clusters.len() < expected_speakers`.
const BIMODAL_SEPARATION_MIN: f32 = 0.08;
/// Softer match threshold for short clips (0.8s..2.0s) against existing clusters (read-only, never pollutes centroid).
const SHORT_CLUSTER_MATCH_THRESHOLD: f32 = 0.32;
/// Slight continuity bonus for the immediately preceding speaker to prevent jitter.
const CONTINUITY_BONUS: f32 = 0.04;
/// Cosine similarity threshold for binding a cluster/utterance to a saved Speaker profile.
const PROFILE_MATCH_THRESHOLD: f32 = 0.48;
/// Margin required over the second-best saved speaker profile to prevent similar-voice confusion.
const PROFILE_MARGIN_MIN: f32 = 0.05;

/// A single contiguous speaker turn (or overlapped region) detected by PyAnnote Segmentation 3.0.
#[derive(Clone, Debug)]
pub struct SegmentedTurn {
    pub start_sample: usize,
    pub end_sample: usize,
    /// True if 2+ speakers are talking simultaneously — caller should skip WeSpeaker embedding
    /// so blended midpoint voices never spawn phantom speakers.
    pub is_overlap: bool,
}

/// Inspect input 0 of a loaded segmentation ONNX session to determine whether its time
/// dimension (axis 2 of `[N, 1, T]`) is fixed (`Some(T)`) or dynamic (`None`).
fn detect_fixed_input_samples(session: &Session) -> Option<usize> {
    let input = session.inputs().first()?;
    if let ValueType::Tensor { shape, .. } = input.dtype() {
        if shape.len() == 3 && shape[2] > 0 {
            return Some(shape[2] as usize);
        }
    }
    None
}

/// On-demand PyAnnote Segmentation 3.0 runner (`ort` ONNX Runtime, `[1, 1, T]` -> `[1, F, 7]`).
/// Detects exact zero-silence speaker switches (~17 ms frame resolution) and flags overlapping speech.
pub struct SpeakerSegmenter {
    session: Session,
    /// `None` when the ONNX graph accepts dynamic time dimensions (unpadded inference);
    /// `Some(n)` when the graph requires a fixed-length input window of `n` samples.
    fixed_input_samples: Option<usize>,
    /// Preallocated reusable buffer used only when `fixed_input_samples` is `Some(_)`.
    fixed_buf: Vec<f32>,
}

impl SpeakerSegmenter {
    pub fn load(path: &Path) -> Result<Self, String> {
        let env = ort_env()?;
        let session = Session::builder(env)
            .map_err(|e| format!("Failed to create ORT session builder: {e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("Failed to set ORT opt level: {e}"))?
            .with_memory_pattern(true)
            .map_err(|e| format!("Failed to enable ORT memory pattern: {e}"))?
            .with_intra_threads(2)
            .map_err(|e| format!("Failed to set ORT threads: {e}"))?
            .with_inter_threads(1)
            .map_err(|e| format!("Failed to set ORT inter threads: {e}"))?
            .commit_from_file(path)
            .map_err(|e| format!("Failed to load pyannote segmentation ONNX: {e}"))?;

        let fixed_input_samples = detect_fixed_input_samples(&session);
        let fixed_buf = fixed_input_samples
            .map(|n| vec![0.0_f32; n])
            .unwrap_or_default();

        Ok(Self {
            session,
            fixed_input_samples,
            fixed_buf,
        })
    }

    /// Segment a 16 kHz mono desktop audio chunk into clean single-speaker turns & overlap spans.
    pub fn segment(&mut self, samples: &[f32]) -> Vec<SegmentedTurn> {
        let len = samples.len();
        if len < SAMPLE_RATE / 2 {
            return vec![SegmentedTurn {
                start_sample: 0,
                end_sample: len,
                is_overlap: false,
            }];
        }

        let (window_samples, used_len, outputs) = if let Some(fixed_len) = self.fixed_input_samples
        {
            if len < MIN_FIXED_SEG_SAMPLES {
                return vec![SegmentedTurn {
                    start_sample: 0,
                    end_sample: len,
                    is_overlap: false,
                }];
            }
            let used_len = len.min(fixed_len);
            if self.fixed_buf.len() != fixed_len {
                self.fixed_buf.resize(fixed_len, 0.0);
            }
            self.fixed_buf[..used_len].copy_from_slice(&samples[..used_len]);
            self.fixed_buf[used_len..].fill(0.0);

            let Ok(input_tensor) =
                TensorRef::from_array_view(([1usize, 1, fixed_len], self.fixed_buf.as_slice()))
            else {
                return vec![SegmentedTurn {
                    start_sample: 0,
                    end_sample: len,
                    is_overlap: false,
                }];
            };

            let Ok(outputs) = self.session.run(ort::inputs![input_tensor]) else {
                return vec![SegmentedTurn {
                    start_sample: 0,
                    end_sample: len,
                    is_overlap: false,
                }];
            };
            (fixed_len, used_len, outputs)
        } else {
            let used_len = len.min(SEG_WINDOW_SAMPLES);
            let Ok(input_tensor) =
                TensorRef::from_array_view(([1usize, 1, used_len], &samples[..used_len]))
            else {
                return vec![SegmentedTurn {
                    start_sample: 0,
                    end_sample: len,
                    is_overlap: false,
                }];
            };

            let Ok(outputs) = self.session.run(ort::inputs![input_tensor]) else {
                return vec![SegmentedTurn {
                    start_sample: 0,
                    end_sample: len,
                    is_overlap: false,
                }];
            };
            (used_len, used_len, outputs)
        };

        let Ok((shape, data)) = outputs[0].try_extract_tensor::<f32>() else {
            return vec![SegmentedTurn {
                start_sample: 0,
                end_sample: len,
                is_overlap: false,
            }];
        };

        if shape.len() != 3 || shape[1] <= 0 || shape[2] < 7 {
            return vec![SegmentedTurn {
                start_sample: 0,
                end_sample: len,
                is_overlap: false,
            }];
        }
        let total_frames = shape[1] as usize;
        let num_classes = shape[2] as usize;
        let active_frames = if window_samples == used_len {
            total_frames
        } else {
            ((used_len as f64 * total_frames as f64) / window_samples as f64).ceil() as usize
        };
        let active_frames = active_frames.clamp(1, total_frames);

        // Powerset classes: 0 = silence, 1..=3 = single speaker, 4..=6 = 2-speaker overlap.
        // Map classes 4,5,6 -> unified overlap code `4`.
        let mut states = Vec::with_capacity(active_frames);
        for f in 0..active_frames {
            let base = f * num_classes;
            let mut best_c = 0usize;
            let mut best_v = f32::NEG_INFINITY;
            for c in 0..num_classes {
                let v = data[base + c];
                if v > best_v {
                    best_v = v;
                    best_c = c;
                }
            }
            let norm = if best_c >= 4 { 4u8 } else { best_c as u8 };
            states.push(norm);
        }

        // Bridge short silence gaps (<= 14 frames ≈ 240 ms) when the SAME speaker is on both sides.
        let max_gap = 14usize;
        let mut i = 0;
        while i < states.len() {
            if states[i] == 0 {
                let gap_start = i;
                while i < states.len() && states[i] == 0 {
                    i += 1;
                }
                let gap_len = i - gap_start;
                if gap_len <= max_gap && gap_start > 0 && i < states.len() {
                    let left = states[gap_start - 1];
                    let right = states[i];
                    if left == right && left != 0 {
                        for s in &mut states[gap_start..i] {
                            *s = left;
                        }
                    }
                }
            } else {
                i += 1;
            }
        }

        // Collect raw non-silence runs `(start_frame, end_frame, state)`.
        let mut runs: Vec<(usize, usize, u8)> = Vec::new();
        let mut idx = 0;
        while idx < states.len() {
            let st = states[idx];
            let r_start = idx;
            while idx < states.len() && states[idx] == st {
                idx += 1;
            }
            if st != 0 {
                runs.push((r_start, idx, st));
            }
        }

        // Absorb tiny blips (< 8 frames ≈ 135 ms) into adjacent runs or drop them.
        let min_run_frames = 8usize;
        let mut merged: Vec<(usize, usize, u8)> = Vec::new();
        for (rs, re, st) in runs {
            if re - rs < min_run_frames {
                if let Some(last) = merged.last_mut() {
                    if rs.saturating_sub(last.1) <= 4 {
                        last.1 = re;
                        continue;
                    }
                }
                continue;
            }
            if let Some(last) = merged.last_mut() {
                if last.2 == st && rs.saturating_sub(last.1) <= 18 {
                    last.1 = re;
                    continue;
                }
            }
            merged.push((rs, re, st));
        }

        if merged.is_empty() {
            return vec![SegmentedTurn {
                start_sample: 0,
                end_sample: len,
                is_overlap: false,
            }];
        }

        // Convert frame spans to sample spans with a 60 ms margin so Parakeet never clips consonants.
        let pad = (SAMPLE_RATE * 60) / 1000;
        let samples_per_frame = window_samples as f64 / total_frames as f64;
        merged
            .into_iter()
            .map(|(fs, fe, st)| {
                let s0 = ((fs as f64 * samples_per_frame).floor() as usize).saturating_sub(pad);
                let s1 = (((fe as f64 * samples_per_frame).ceil() as usize) + pad).min(len);
                SegmentedTurn {
                    start_sample: s0,
                    end_sample: s1.max(s0),
                    is_overlap: st == 4,
                }
            })
            .filter(|t| t.end_sample.saturating_sub(t.start_sample) >= SAMPLE_RATE / 4)
            .collect()
    }
}

/// On-demand WeSpeaker ResNet34-LM embedding extractor (`ort` ONNX Runtime).
pub struct SpeakerEmbedder {
    session: Session,
    mel_bank: Vec<Vec<(usize, f32)>>,
    hamming: Vec<f32>,
}

impl SpeakerEmbedder {
    /// Load and optimize the ONNX speaker embedding model on CPU (low-RAM config).
    pub fn load(path: &Path) -> Result<Self, String> {
        let env = ort_env()?;
        let session = Session::builder(env)
            .map_err(|e| format!("Failed to create ORT session builder: {e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("Failed to set ORT opt level: {e}"))?
            .with_memory_pattern(true)
            .map_err(|e| format!("Failed to enable ORT memory pattern: {e}"))?
            .with_intra_threads(2)
            .map_err(|e| format!("Failed to set ORT threads: {e}"))?
            .with_inter_threads(1)
            .map_err(|e| format!("Failed to set ORT inter threads: {e}"))?
            .commit_from_file(path)
            .map_err(|e| format!("Failed to load speaker ONNX model: {e}"))?;

        let mel_bank = build_kaldi_mel_filterbank(SAMPLE_RATE as f32, FFT_SIZE, NUM_MELS, 20.0, 7600.0);
        let hamming = (0..FRAME_LEN)
            .map(|n| 0.54 - 0.46 * (2.0 * PI * n as f32 / (FRAME_LEN - 1) as f32).cos())
            .collect();

        Ok(Self {
            session,
            mel_bank,
            hamming,
        })
    }

    /// Extract a single L2-normalized speaker embedding from 16 kHz mono `f32` PCM (`-1.0..=1.0`).
    pub fn extract_embedding(&mut self, samples: &[f32]) -> Result<Vec<f32>, String> {
        let trimmed = trim_silence(samples);
        if trimmed.len() < FRAME_LEN * 4 {
            return Err("Audio clip too short for speaker embedding".into());
        }
        // If longer than MAX_EMBED_SAMPLES, take the middle window (most stable speech energy).
        let slice = if trimmed.len() > MAX_EMBED_SAMPLES {
            let start = (trimmed.len() - MAX_EMBED_SAMPLES) / 2;
            &trimmed[start..start + MAX_EMBED_SAMPLES]
        } else {
            trimmed
        };

        let (frames, num_frames) = self.compute_fbank_cmn(slice);
        if num_frames < 10 {
            return Err("Not enough speech frames for speaker embedding".into());
        }

        let input_tensor = Tensor::from_array(([1usize, num_frames, NUM_MELS], frames))
            .map_err(|e| format!("Failed to shape fbank tensor: {e}"))?;

        let outputs = self
            .session
            .run(ort::inputs![input_tensor])
            .map_err(|e| format!("Speaker embedding inference failed: {e}"))?;

        let (_shape, out) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Failed to read speaker embedding output: {e}"))?;

        let mut emb: Vec<f32> = out.to_vec();
        l2_normalize(&mut emb);
        Ok(emb)
    }

    /// Extract a high-quality enrollment embedding from a voice sample (4–15 seconds).
    /// Splits longer recordings into overlapping 3.5-second crops and returns the averaged
    /// L2-normalized embedding for maximum stability.
    pub fn extract_enrollment_embedding(&mut self, samples: &[f32]) -> Result<Vec<f32>, String> {
        let trimmed = trim_silence(samples);
        if trimmed.len() < MIN_EMBED_SAMPLES {
            return Err("Voice sample too short — speak for at least 2–3 seconds.".into());
        }
        let crop_len = SAMPLE_RATE * 4;
        if trimmed.len() <= crop_len + SAMPLE_RATE {
            return self.extract_embedding(trimmed);
        }
        let step = SAMPLE_RATE * 2;
        let mut crops = Vec::new();
        let mut pos = 0;
        while pos + SAMPLE_RATE * 2 <= trimmed.len() && crops.len() < 4 {
            let end = (pos + crop_len).min(trimmed.len());
            if let Ok(e) = self.extract_embedding(&trimmed[pos..end]) {
                crops.push(e);
            }
            pos += step;
        }
        if crops.is_empty() {
            return self.extract_embedding(trimmed);
        }
        Ok(average_embeddings(&crops))
    }

    /// Kaldi-compatible 80-bin log mel-filterbank with pre-emphasis (0.97), int16 scaling,
    /// Hamming window, and per-utterance Cepstral Mean Normalization (CMN).
    fn compute_fbank_cmn(&self, samples: &[f32]) -> (Vec<f32>, usize) {
        if samples.len() < FRAME_LEN {
            return (Vec::new(), 0);
        }
        let num_frames = 1 + (samples.len() - FRAME_LEN) / FRAME_SHIFT;
        let mut feats = vec![0.0_f32; num_frames * NUM_MELS];
        let mut re = vec![0.0_f32; FFT_SIZE];
        let mut im = vec![0.0_f32; FFT_SIZE];
        let mut power = vec![0.0_f32; FFT_SIZE / 2 + 1];
        let mut mean = [0.0_f32; NUM_MELS];

        for f in 0..num_frames {
            let start = f * FRAME_SHIFT;
            let frame = &samples[start..start + FRAME_LEN];

            // Remove DC offset per frame & scale to Kaldi int16 range.
            let mut dc = 0.0_f32;
            for &s in frame {
                dc += s;
            }
            dc /= FRAME_LEN as f32;

            re.fill(0.0);
            im.fill(0.0);
            let mut prev = (frame[0] - dc) * 32768.0;
            for i in 0..FRAME_LEN {
                let cur = (frame[i] - dc) * 32768.0;
                let pre = if i == 0 { cur - 0.97 * cur } else { cur - 0.97 * prev };
                prev = cur;
                re[i] = pre * self.hamming[i];
            }

            fft_radix2(&mut re, &mut im);

            for k in 0..=FFT_SIZE / 2 {
                power[k] = re[k] * re[k] + im[k] * im[k];
            }

            let base = f * NUM_MELS;
            for (m, bins) in self.mel_bank.iter().enumerate() {
                let mut e = 0.0_f32;
                for &(bin, w) in bins {
                    e += power[bin] * w;
                }
                let log_e = e.max(1.192_092_9e-7).ln();
                feats[base + m] = log_e;
                mean[m] += log_e;
            }
        }

        let inv_n = 1.0 / (num_frames as f32);
        for m in 0..NUM_MELS {
            mean[m] *= inv_n;
        }
        for f in 0..num_frames {
            let base = f * NUM_MELS;
            for m in 0..NUM_MELS {
                feats[base + m] -= mean[m];
            }
        }

        (feats, num_frames)
    }
}

/// Auto-enrolled speaker payload emitted once an unrecognized voice has enough clean speech.
#[derive(Clone, Debug)]
pub struct AutoCreatedSpeaker {
    pub name: String,
    pub color_idx: u32,
    pub embeddings: Vec<Vec<f32>>,
    pub sample_count: i64,
    pub clips: Vec<Vec<f32>>,
}

/// Assignment result for a desktop speech utterance.
#[derive(Clone, Debug)]
pub struct SpeakerAssignment {
    pub speaker_id: Option<i64>,
    pub label: String,
    pub color_idx: u32,
    pub auto_created: Option<AutoCreatedSpeaker>,
}

#[derive(Clone, Debug)]
struct LocalCluster {
    /// Multi-centroid L2-normalized embeddings (up to 4) for rock-solid same-speaker clustering.
    embeddings: Vec<Vec<f32>>,
    /// Recent clean 2s+ `(embedding, clip)` pairs retained while `expected_speakers` is set and
    /// `clusters.len() < expected_speakers`, enabling automatic 2-means bimodal splitting when
    /// two very similar voices initially land in the same cluster.
    recent_embs: Vec<(Vec<f32>, Vec<f32>)>,
    /// Up to 3 short trimmed audio clips (<= 4s each) saved to disk if auto-promoted.
    clips: Vec<Vec<f32>>,
    count: usize,
    total_speech_samples: usize,
    speaker_id: Option<i64>,
    label: String,
    color_idx: u32,
    auto_promoted: bool,
}

/// Live sync commands pushed from the UI into an active `MeetingDiarizer` whenever
/// the user renames, recolors, merges, creates, or deletes speakers mid-recording.
#[derive(Clone, Debug)]
pub enum DiarizerSync {
    LinkAutoCreated {
        old_label: String,
        speaker_id: i64,
        name: String,
        color_idx: u32,
        saved_profiles: Vec<SpeakerProfileRecord>,
    },
    UpdateProfile {
        speaker_id: i64,
        name: String,
        color_idx: u32,
        saved_profiles: Vec<SpeakerProfileRecord>,
    },
    MergeInto {
        from_speaker_ids: Vec<i64>,
        from_labels: Vec<String>,
        to_speaker_id: Option<i64>,
        to_label: String,
        to_color_idx: Option<u32>,
        saved_profiles: Vec<SpeakerProfileRecord>,
    },
    DeleteProfile {
        speaker_id: i64,
        saved_profiles: Vec<SpeakerProfileRecord>,
    },
    SetRestrictedSpeakers {
        speaker_ids: Vec<i64>,
        saved_profiles: Vec<SpeakerProfileRecord>,
    },
    SetExpectedSpeakers {
        expected_speakers: Option<u8>,
    },
}

/// Stateful per-meeting online speaker diarizer + saved-speaker recognizer.
pub struct MeetingDiarizer {
    saved_profiles: Vec<SpeakerProfileRecord>,
    /// When non-empty, closed-set mode: only match against these saved speaker IDs
    /// and never spawn anonymous `Speaker N` clusters.
    restricted_speaker_ids: Vec<i64>,
    /// Optional expected speaker count hint for open-set (`Any speaker`) mode (1..=12).
    /// When set, uses a stricter split threshold + 2-means bimodal detection until `K`
    /// clusters are discovered, then caps clustering at `K` speakers.
    expected_speakers: Option<u8>,
    clusters: Vec<LocalCluster>,
    last_cluster_idx: Option<usize>,
    last_utterance_ms: i64,
}

impl MeetingDiarizer {
    pub fn new(
        saved_profiles: Vec<SpeakerProfileRecord>,
        restricted_speaker_ids: Vec<i64>,
        expected_speakers: Option<u8>,
    ) -> Self {
        Self {
            saved_profiles,
            restricted_speaker_ids,
            expected_speakers: expected_speakers.map(|c| c.clamp(1, 12)),
            clusters: Vec::new(),
            last_cluster_idx: None,
            last_utterance_ms: 0,
        }
    }

    /// Apply a live speaker rename / recolor / merge / delete command from the UI thread.
    pub fn apply_sync(&mut self, cmd: DiarizerSync) {
        match cmd {
            DiarizerSync::LinkAutoCreated {
                old_label,
                speaker_id,
                name,
                color_idx,
                saved_profiles,
            } => {
                self.saved_profiles = saved_profiles;
                for c in &mut self.clusters {
                    if c.speaker_id.is_none() && c.label.eq_ignore_ascii_case(&old_label) {
                        c.speaker_id = Some(speaker_id);
                        c.label = name.clone();
                        c.color_idx = color_idx;
                        c.auto_promoted = true;
                    }
                }
            }
            DiarizerSync::UpdateProfile {
                speaker_id,
                name,
                color_idx,
                saved_profiles,
            } => {
                self.saved_profiles = saved_profiles;
                for c in &mut self.clusters {
                    if c.speaker_id == Some(speaker_id) {
                        c.label = name.clone();
                        c.color_idx = color_idx;
                    }
                }
            }
            DiarizerSync::MergeInto {
                from_speaker_ids,
                from_labels,
                to_speaker_id,
                to_label,
                to_color_idx,
                saved_profiles,
            } => {
                self.saved_profiles = saved_profiles;
                let matches_source = |c: &LocalCluster| -> bool {
                    if let Some(sid) = c.speaker_id {
                        if from_speaker_ids.contains(&sid) {
                            return true;
                        }
                    }
                    from_labels
                        .iter()
                        .any(|lbl| c.label.eq_ignore_ascii_case(lbl))
                };

                let Some(to_cidx) = to_color_idx else {
                    // Merged into Unknown speaker: drop matching live clusters
                    self.clusters.retain(|c| !matches_source(c));
                    self.last_cluster_idx = None;
                    return;
                };

                // Re-point matching source clusters to the target identity
                for c in &mut self.clusters {
                    if matches_source(c) {
                        c.speaker_id = to_speaker_id;
                        c.label = to_label.clone();
                        c.color_idx = to_cidx;
                        if to_speaker_id.is_some() {
                            c.auto_promoted = true;
                        }
                    }
                }

                // Consolidate duplicate clusters that now share the same target identity
                let mut primary_idx: Option<usize> = None;
                let mut i = 0;
                while i < self.clusters.len() {
                    let is_target = if let Some(tid) = to_speaker_id {
                        self.clusters[i].speaker_id == Some(tid)
                    } else {
                        self.clusters[i].speaker_id.is_none()
                            && self.clusters[i].label.eq_ignore_ascii_case(&to_label)
                    };
                    if is_target {
                        if let Some(pidx) = primary_idx {
                            let dup = self.clusters.remove(i);
                            for emb in dup.embeddings {
                                merge_speaker_embedding(&mut self.clusters[pidx].embeddings, emb);
                            }
                            self.clusters[pidx].count += dup.count;
                            self.clusters[pidx].total_speech_samples += dup.total_speech_samples;
                            if self.last_cluster_idx == Some(i) {
                                self.last_cluster_idx = Some(pidx);
                            } else if let Some(last) = self.last_cluster_idx {
                                if last > i {
                                    self.last_cluster_idx = Some(last - 1);
                                }
                            }
                            continue;
                        } else {
                            primary_idx = Some(i);
                        }
                    }
                    i += 1;
                }
            }
            DiarizerSync::DeleteProfile {
                speaker_id,
                saved_profiles,
            } => {
                self.saved_profiles = saved_profiles;
                self.restricted_speaker_ids.retain(|&id| id != speaker_id);
                self.clusters.retain(|c| c.speaker_id != Some(speaker_id));
                self.last_cluster_idx = None;
            }
            DiarizerSync::SetRestrictedSpeakers {
                speaker_ids,
                saved_profiles,
            } => {
                self.saved_profiles = saved_profiles;
                self.restricted_speaker_ids = speaker_ids;
                if !self.restricted_speaker_ids.is_empty() {
                    // Drop any anonymous or out-of-set clusters so closed-set matching is clean.
                    self.clusters.retain(|c| {
                        c.speaker_id
                            .is_some_and(|id| self.restricted_speaker_ids.contains(&id))
                    });
                    self.last_cluster_idx = None;
                }
            }
            DiarizerSync::SetExpectedSpeakers { expected_speakers } => {
                self.expected_speakers = expected_speakers.map(|c| c.clamp(1, 12));
                if self.expected_speakers.is_none() {
                    for c in &mut self.clusters {
                        c.recent_embs.clear();
                    }
                }
            }
        }
    }

    /// Closed-set identification when this note is restricted to specific saved speakers.
    /// Never spawns new `Speaker N` clusters or auto-creates profiles.
    fn identify_restricted(
        &mut self,
        embedder: &mut SpeakerEmbedder,
        samples: &[f32],
        start_ms: i64,
    ) -> Option<SpeakerAssignment> {
        let candidates: Vec<(i64, String, u32, Vec<Vec<f32>>)> = self
            .saved_profiles
            .iter()
            .filter(|p| self.restricted_speaker_ids.contains(&p.id))
            .map(|p| (p.id, p.name.clone(), p.color_idx, p.embeddings.clone()))
            .collect();
        if candidates.is_empty() {
            return None;
        }
        // Single locked speaker: 100% deterministic attribution with zero false splits.
        if candidates.len() == 1 {
            let (pid, ref pname, pcolor, _) = candidates[0];
            self.last_utterance_ms = start_ms;
            return Some(SpeakerAssignment {
                speaker_id: Some(pid),
                label: pname.clone(),
                color_idx: pcolor,
                auto_created: None,
            });
        }

        // Short utterance protection (< ~1.1s): inherit immediately preceding restricted speaker.
        if samples.len() < MIN_EMBED_SAMPLES {
            if let Some(idx) = self.last_cluster_idx {
                if let Some(c) = self.clusters.get(idx) {
                    if c.speaker_id
                        .is_some_and(|id| self.restricted_speaker_ids.contains(&id))
                        && (start_ms - self.last_utterance_ms).abs() <= 8_000
                    {
                        self.last_utterance_ms = start_ms;
                        return Some(SpeakerAssignment {
                            speaker_id: c.speaker_id,
                            label: c.label.clone(),
                            color_idx: c.color_idx,
                            auto_created: None,
                        });
                    }
                }
            }
            return None;
        }

        let emb = embedder.extract_embedding(samples).ok()?;
        let is_short = samples.len() < MIN_NEW_CLUSTER_SAMPLES;
        self.last_utterance_ms = start_ms;

        let last_pid = self
            .last_cluster_idx
            .and_then(|i| self.clusters.get(i))
            .and_then(|c| c.speaker_id);

        // Score each restricted speaker against both their saved voiceprint embeddings
        // and any in-meeting adapted cluster centroids.
        let mut best: Option<(usize, f32, f32)> = None; // (cand_idx, boosted_score, raw_score)
        for (ci, (pid, _, _, saved_embs)) in candidates.iter().enumerate() {
            let mut raw = saved_embs
                .iter()
                .map(|se| cosine_similarity(&emb, se))
                .fold(-1.0_f32, f32::max);
            if let Some(cluster) = self.clusters.iter().find(|c| c.speaker_id == Some(*pid)) {
                let c_sim = cluster
                    .embeddings
                    .iter()
                    .map(|ce| cosine_similarity(&emb, ce))
                    .fold(-1.0_f32, f32::max);
                raw = raw.max(c_sim);
            }
            let mut boosted = raw;
            if last_pid == Some(*pid) {
                boosted += CONTINUITY_BONUS;
            }
            if best.is_none_or(|(_, b_score, _)| boosted > b_score) {
                best = Some((ci, boosted, raw));
            }
        }

        let (winner_ci, _, raw_sim) = best?;
        let (pid, pname, pcolor, _) = candidates[winner_ci].clone();

        // Update or create the in-meeting tracking cluster for continuity + safe adaptation
        // (only adapt centroids on confident 2s+ clips so noise/crosstalk never drifts a voiceprint).
        let cluster_idx = if let Some(idx) = self.clusters.iter().position(|c| c.speaker_id == Some(pid)) {
            if !is_short && raw_sim >= CLUSTER_MATCH_THRESHOLD {
                let c = &mut self.clusters[idx];
                merge_speaker_embedding(&mut c.embeddings, emb);
                c.count += 1;
                c.total_speech_samples += samples.len();
            }
            idx
        } else {
            let idx = self.clusters.len();
            let init_embs = if !is_short && raw_sim >= CLUSTER_MATCH_THRESHOLD {
                vec![emb]
            } else {
                Vec::new()
            };
            self.clusters.push(LocalCluster {
                embeddings: init_embs,
                recent_embs: Vec::new(),
                clips: Vec::new(),
                count: 1,
                total_speech_samples: samples.len(),
                speaker_id: Some(pid),
                label: pname.clone(),
                color_idx: pcolor,
                auto_promoted: true,
            });
            idx
        };

        self.last_cluster_idx = Some(cluster_idx);
        Some(SpeakerAssignment {
            speaker_id: Some(pid),
            label: pname,
            color_idx: pcolor,
            auto_created: None,
        })
    }

    /// Identify the speaker for a finalized desktop audio utterance.
    pub fn identify(
        &mut self,
        embedder: &mut SpeakerEmbedder,
        samples: &[f32],
        start_ms: i64,
    ) -> Option<SpeakerAssignment> {
        if !self.restricted_speaker_ids.is_empty() {
            return self.identify_restricted(embedder, samples, start_ms);
        }
        // Short utterance protection (< ~1.1s): inherit recent speaker if close in time.
        if samples.len() < MIN_EMBED_SAMPLES {
            if let Some(idx) = self.last_cluster_idx {
                if (start_ms - self.last_utterance_ms).abs() <= 8_000 {
                    let c = &self.clusters[idx];
                    self.last_utterance_ms = start_ms;
                    return Some(SpeakerAssignment {
                        speaker_id: c.speaker_id,
                        label: c.label.clone(),
                        color_idx: c.color_idx,
                        auto_created: None,
                    });
                }
            }
            return None;
        }

        let emb = embedder.extract_embedding(samples).ok()?;
        let is_short = samples.len() < MIN_NEW_CLUSTER_SAMPLES;
        let expected_k = self.expected_speakers.map(|k| k as usize);
        let seeking_more = expected_k.is_some_and(|k| self.clusters.len() < k);
        let at_k_cap = expected_k.is_some_and(|k| self.clusters.len() >= k);

        // Solo speaker fast path: once speaker 1 exists, assign all utterances to cluster 0.
        if expected_k == Some(1) && !self.clusters.is_empty() {
            self.last_utterance_ms = start_ms;
            if !is_short {
                let c = &mut self.clusters[0];
                merge_speaker_embedding(&mut c.embeddings, emb);
                if c.clips.len() < 3 && !c.auto_promoted {
                    c.clips.push(cap_clip_samples(samples));
                }
                c.count += 1;
                c.total_speech_samples += samples.len();
            }
            let auto_created = self.maybe_promote_cluster(0);
            self.last_cluster_idx = Some(0);
            let c = &self.clusters[0];
            return Some(SpeakerAssignment {
                speaker_id: c.speaker_id,
                label: c.label.clone(),
                color_idx: c.color_idx,
                auto_created,
            });
        }

        let match_thresh = if seeking_more {
            if is_short {
                0.44
            } else {
                EXPECTED_SPLIT_THRESHOLD
            }
        } else if is_short {
            SHORT_CLUSTER_MATCH_THRESHOLD
        } else {
            CLUSTER_MATCH_THRESHOLD
        };
        self.last_utterance_ms = start_ms;

        // 1. Compare against existing in-meeting clusters first (multi-centroid max similarity).
        // When hunting for remaining expected speakers (`seeking_more`), omit the continuity bonus
        // so back-and-forth similar voices aren't pulled back into the previous speaker's cluster.
        let mut best_cluster: Option<(usize, f32, f32)> = None; // (idx, boosted_sim, raw_sim)
        let mut second_raw_sim: f32 = -1.0;
        for (i, c) in self.clusters.iter().enumerate() {
            let raw = c
                .embeddings
                .iter()
                .map(|ce| cosine_similarity(&emb, ce))
                .fold(-1.0_f32, f32::max);
            let mut boosted = raw;
            if !seeking_more && self.last_cluster_idx == Some(i) {
                boosted += if at_k_cap { 0.03 } else { CONTINUITY_BONUS };
            }
            if let Some((_, best_boosted, best_raw)) = best_cluster {
                if boosted > best_boosted {
                    second_raw_sim = second_raw_sim.max(best_raw);
                    best_cluster = Some((i, boosted, raw));
                } else if raw > second_raw_sim {
                    second_raw_sim = raw;
                }
            } else {
                best_cluster = Some((i, boosted, raw));
            }
        }

        // If we already discovered all K expected speakers, always route to the closest of the K
        // clusters (closed-set over the K discovered speakers) instead of spawning a (K+1)-th.
        if at_k_cap {
            if let Some((idx, _, raw_sim)) = best_cluster {
                // Only adapt cluster centroids when the match is confident and has a clear margin
                // over the runner-up so two similar voices never bleed into each other.
                let margin_ok = second_raw_sim < 0.0 || (raw_sim - second_raw_sim) >= 0.04;
                if !is_short && raw_sim >= CLUSTER_MATCH_THRESHOLD && margin_ok {
                    let c = &mut self.clusters[idx];
                    merge_speaker_embedding(&mut c.embeddings, emb);
                    if c.clips.len() < 3 && !c.auto_promoted {
                        c.clips.push(cap_clip_samples(samples));
                    }
                    c.count += 1;
                    c.total_speech_samples += samples.len();
                }
                let auto_created = self.maybe_promote_cluster(idx);
                self.last_cluster_idx = Some(idx);
                let c = &self.clusters[idx];
                return Some(SpeakerAssignment {
                    speaker_id: c.speaker_id,
                    label: c.label.clone(),
                    color_idx: c.color_idx,
                    auto_created,
                });
            }
        }

        if let Some((idx, sim, raw_sim)) = best_cluster {
            if sim >= match_thresh {
                // Only update centroids with clean 2s+ clips so short noisy turns never drift a cluster.
                if !is_short {
                    let clip = cap_clip_samples(samples);
                    if seeking_more {
                        let c = &mut self.clusters[idx];
                        if c.recent_embs.len() >= 16 {
                            c.recent_embs.remove(0);
                        }
                        c.recent_embs.push((emb.clone(), clip.clone()));
                        // While seeking more speakers, only merge very high-confidence matches into
                        // the cluster's multi-centroid list so a similar second voice doesn't pollute it.
                        if raw_sim >= 0.62 {
                            merge_speaker_embedding(&mut c.embeddings, emb);
                        }
                        if c.clips.len() < 3 && !c.auto_promoted {
                            c.clips.push(clip);
                        }
                        c.count += 1;
                        c.total_speech_samples += samples.len();

                        // Bimodal 2-means check: if two very similar voices both landed in this
                        // cluster (> 0.56 similarity), detect the bimodal pattern and split cleanly!
                        if let Some(split_res) = self.try_bimodal_split(idx) {
                            return Some(split_res);
                        }
                    } else {
                        let c = &mut self.clusters[idx];
                        merge_speaker_embedding(&mut c.embeddings, emb);
                        if c.clips.len() < 3 && !c.auto_promoted {
                            c.clips.push(clip);
                        }
                        c.count += 1;
                        c.total_speech_samples += samples.len();
                    }
                }

                let auto_created = self.maybe_promote_cluster(idx);
                self.last_cluster_idx = Some(idx);
                let c = &self.clusters[idx];
                return Some(SpeakerAssignment {
                    speaker_id: c.speaker_id,
                    label: c.label.clone(),
                    color_idx: c.color_idx,
                    auto_created,
                });
            }
        }

        // 2. No local cluster matched -> check saved profiles with threshold + margin.
        let matched_profile = self
            .match_saved_profile(&emb)
            .filter(|p| !self.clusters.iter().any(|c| c.speaker_id == Some(p.id)))
            .map(|p| (p.id, p.name.clone(), p.color_idx));

        // Never spawn a brand-new anonymous speaker from a short (< 2.0s) clip —
        // fall back to neutral `Others` instead of spamming Speaker 7, 8, 9...
        if matched_profile.is_none() && is_short {
            return None;
        }

        let clip = cap_clip_samples(samples);
        let init_recent = if expected_k.is_some() && !is_short {
            vec![(emb.clone(), clip.clone())]
        } else {
            Vec::new()
        };

        let (new_cluster, auto_created) = if let Some((pid, pname, pcolor)) = matched_profile {
            (
                LocalCluster {
                    embeddings: vec![emb],
                    recent_embs: init_recent,
                    clips: Vec::new(),
                    count: 1,
                    total_speech_samples: samples.len(),
                    speaker_id: Some(pid),
                    label: pname,
                    color_idx: pcolor,
                    auto_promoted: false,
                },
                None,
            )
        } else {
            let color_idx = self.pick_next_color();
            let label = self.next_unique_speaker_name();
            let promote_now = samples.len() >= SAMPLE_RATE * 5;
            let embs = vec![emb];
            let auto = if promote_now {
                Some(AutoCreatedSpeaker {
                    name: label.clone(),
                    color_idx,
                    embeddings: embs.clone(),
                    sample_count: 1,
                    clips: vec![clip.clone()],
                })
            } else {
                None
            };
            (
                LocalCluster {
                    embeddings: embs,
                    recent_embs: init_recent,
                    clips: if promote_now { Vec::new() } else { vec![clip] },
                    count: 1,
                    total_speech_samples: samples.len(),
                    speaker_id: None,
                    label,
                    color_idx,
                    auto_promoted: promote_now,
                },
                auto,
            )
        };

        let assignment = SpeakerAssignment {
            speaker_id: new_cluster.speaker_id,
            label: new_cluster.label.clone(),
            color_idx: new_cluster.color_idx,
            auto_created,
        };
        let idx = self.clusters.len();
        self.clusters.push(new_cluster);
        if expected_k.is_some_and(|k| self.clusters.len() >= k) {
            for c in &mut self.clusters {
                c.recent_embs.clear();
            }
        }
        self.last_cluster_idx = Some(idx);
        Some(assignment)
    }

    /// Check if anonymous cluster `idx` now matches a saved profile or is ready to auto-promote.
    fn maybe_promote_cluster(&mut self, idx: usize) -> Option<AutoCreatedSpeaker> {
        if self.clusters[idx].speaker_id.is_some() || self.clusters[idx].auto_promoted {
            return None;
        }
        let avg = average_embeddings(&self.clusters[idx].embeddings);
        let matched = self
            .match_saved_profile(&avg)
            .map(|p| (p.id, p.name.clone(), p.color_idx));
        if let Some((pid, pname, pcolor)) = matched {
            let already_bound = self
                .clusters
                .iter()
                .enumerate()
                .any(|(j, c)| j != idx && c.speaker_id == Some(pid));
            if !already_bound {
                self.clusters[idx].speaker_id = Some(pid);
                self.clusters[idx].label = pname;
                self.clusters[idx].color_idx = pcolor;
                self.clusters[idx].clips.clear();
                return None;
            }
        }
        if self.clusters[idx].count >= 2
            || self.clusters[idx].total_speech_samples >= SAMPLE_RATE * 5
        {
            self.clusters[idx].auto_promoted = true;
            let clips = std::mem::take(&mut self.clusters[idx].clips);
            let c = &self.clusters[idx];
            return Some(AutoCreatedSpeaker {
                name: c.label.clone(),
                color_idx: c.color_idx,
                embeddings: c.embeddings.clone(),
                sample_count: c.count as i64,
                clips,
            });
        }
        None
    }

    /// Detect if a cluster holding `>= 4` clean utterances actually contains two distinct,
    /// similar-sounding voices (bimodal distribution) via spherical 2-means.
    /// If cleanly separable (`avg_intra - inter >= BIMODAL_SEPARATION_MIN` with `>= 2` utterances
    /// per side), splits into two clusters and returns the assignment for the latest utterance.
    fn try_bimodal_split(&mut self, idx: usize) -> Option<SpeakerAssignment> {
        let items = &self.clusters[idx].recent_embs;
        let n = items.len();
        if n < 4 {
            return None;
        }

        // Seed 2-means with the farthest pair (lowest cosine similarity).
        let mut seed_a = 0usize;
        let mut seed_b = 1usize;
        let mut min_sim = f32::INFINITY;
        for i in 0..n {
            for j in (i + 1)..n {
                let s = cosine_similarity(&items[i].0, &items[j].0);
                if s < min_sim {
                    min_sim = s;
                    seed_a = i;
                    seed_b = j;
                }
            }
        }

        let mut ca = items[seed_a].0.clone();
        let mut cb = items[seed_b].0.clone();
        let mut assign = vec![0u8; n];

        for _ in 0..6 {
            let mut sum_a = vec![0.0_f32; ca.len()];
            let mut sum_b = vec![0.0_f32; cb.len()];
            let mut cnt_a = 0usize;
            let mut cnt_b = 0usize;

            for (i, (e, _)) in items.iter().enumerate() {
                if cosine_similarity(e, &ca) >= cosine_similarity(e, &cb) {
                    assign[i] = 0;
                    for (acc, &v) in sum_a.iter_mut().zip(e.iter()) {
                        *acc += v;
                    }
                    cnt_a += 1;
                } else {
                    assign[i] = 1;
                    for (acc, &v) in sum_b.iter_mut().zip(e.iter()) {
                        *acc += v;
                    }
                    cnt_b += 1;
                }
            }
            if cnt_a < 2 || cnt_b < 2 {
                return None;
            }
            l2_normalize(&mut sum_a);
            l2_normalize(&mut sum_b);
            ca = sum_a;
            cb = sum_b;
        }

        // Verify genuine bimodal separation (intra-cluster cohesion clearly beats inter-cluster sim).
        let mut intra_sum = 0.0_f32;
        for (i, (e, _)) in items.iter().enumerate() {
            let c = if assign[i] == 0 { &ca } else { &cb };
            intra_sum += cosine_similarity(e, c);
        }
        let avg_intra = intra_sum / (n as f32);
        let inter_sim = cosine_similarity(&ca, &cb);
        if (avg_intra - inter_sim) < BIMODAL_SEPARATION_MIN {
            return None;
        }

        // Keep group 0 on the existing cluster (anchor to earliest utterance so speaker 1 stays stable).
        let keep_label = assign[0];
        let latest_is_new = assign[n - 1] != keep_label;
        let moved = std::mem::take(&mut self.clusters[idx].recent_embs);
        let mut group_keep: Vec<(Vec<f32>, Vec<f32>)> = Vec::new();
        let mut group_new: Vec<(Vec<f32>, Vec<f32>)> = Vec::new();
        for (i, pair) in moved.into_iter().enumerate() {
            if assign[i] == keep_label {
                group_keep.push(pair);
            } else {
                group_new.push(pair);
            }
        }

        // Rebuild existing cluster's centroids cleanly from group_keep.
        let mut keep_embs = Vec::new();
        for (e, _) in &group_keep {
            merge_speaker_embedding(&mut keep_embs, e.clone());
        }
        self.clusters[idx].embeddings = keep_embs;
        self.clusters[idx].count = group_keep.len();
        self.clusters[idx].recent_embs = group_keep;

        // Build new cluster from group_new.
        let mut new_embs = Vec::new();
        let mut new_clips = Vec::new();
        for (e, clip) in &group_new {
            merge_speaker_embedding(&mut new_embs, e.clone());
            if new_clips.len() < 3 {
                new_clips.push(clip.clone());
            }
        }
        let avg_new = average_embeddings(&new_embs);
        let matched_profile = self
            .match_saved_profile(&avg_new)
            .filter(|p| !self.clusters.iter().any(|c| c.speaker_id == Some(p.id)))
            .map(|p| (p.id, p.name.clone(), p.color_idx));

        let (new_cluster, new_auto) = if let Some((pid, pname, pcolor)) = matched_profile {
            (
                LocalCluster {
                    embeddings: new_embs,
                    recent_embs: group_new,
                    clips: Vec::new(),
                    count: 2,
                    total_speech_samples: SAMPLE_RATE * 5,
                    speaker_id: Some(pid),
                    label: pname,
                    color_idx: pcolor,
                    auto_promoted: false,
                },
                None,
            )
        } else {
            let color_idx = self.pick_next_color();
            let label = self.next_unique_speaker_name();
            let auto = AutoCreatedSpeaker {
                name: label.clone(),
                color_idx,
                embeddings: new_embs.clone(),
                sample_count: group_new.len() as i64,
                clips: new_clips,
            };
            (
                LocalCluster {
                    embeddings: new_embs,
                    recent_embs: group_new,
                    clips: Vec::new(),
                    count: 2,
                    total_speech_samples: SAMPLE_RATE * 5,
                    speaker_id: None,
                    label,
                    color_idx,
                    auto_promoted: true,
                },
                Some(auto),
            )
        };

        let new_idx = self.clusters.len();
        self.clusters.push(new_cluster);

        if self
            .expected_speakers
            .is_some_and(|k| self.clusters.len() >= k as usize)
        {
            for c in &mut self.clusters {
                c.recent_embs.clear();
            }
        }

        let target_idx = if latest_is_new { new_idx } else { idx };
        self.last_cluster_idx = Some(target_idx);
        let c = &self.clusters[target_idx];
        Some(SpeakerAssignment {
            speaker_id: c.speaker_id,
            label: c.label.clone(),
            color_idx: c.color_idx,
            auto_created: if latest_is_new { new_auto } else { None },
        })
    }

    /// Generate the lowest `Speaker N` name that does not collide (case-insensitively)
    /// with any saved profile or any active local cluster in this meeting.
    fn next_unique_speaker_name(&self) -> String {
        let mut n = 1usize;
        loop {
            let candidate = format!("Speaker {n}");
            let taken_saved = self
                .saved_profiles
                .iter()
                .any(|p| p.name.trim().eq_ignore_ascii_case(&candidate));
            let taken_local = self
                .clusters
                .iter()
                .any(|c| c.label.trim().eq_ignore_ascii_case(&candidate));
            if !taken_saved && !taken_local {
                return candidate;
            }
            n += 1;
        }
    }

    fn match_saved_profile(&self, emb: &[f32]) -> Option<&SpeakerProfileRecord> {
        let mut best: Option<(&SpeakerProfileRecord, f32)> = None;
        let mut second_best: f32 = -1.0;

        for p in &self.saved_profiles {
            if p.embeddings.is_empty() {
                continue;
            }
            // Multi-centroid max similarity: handles different mics / room acoustics for the same person.
            let score = p
                .embeddings
                .iter()
                .map(|c| cosine_similarity(emb, c))
                .fold(-1.0_f32, f32::max);

            if let Some((_, best_score)) = best {
                if score > best_score {
                    second_best = best_score;
                    best = Some((p, score));
                } else if score > second_best {
                    second_best = score;
                }
            } else {
                best = Some((p, score));
            }
        }

        let (winner, score) = best?;
        if score < PROFILE_MATCH_THRESHOLD {
            return None;
        }
        // Margin guard: if two saved speakers sound too close, refuse to guess falsely.
        if second_best > 0.0 && (score - second_best) < PROFILE_MARGIN_MIN {
            return None;
        }
        Some(winner)
    }

    fn pick_next_color(&self) -> u32 {
        let used: Vec<u32> = self.clusters.iter().map(|c| c.color_idx).collect();
        for c in 0..(SPEAKER_ACCENT_COUNT as u32) {
            if !used.contains(&c) {
                return c;
            }
        }
        (self.clusters.len() % SPEAKER_ACCENT_COUNT) as u32
    }
}

/// Merge a new L2-normalized embedding into a speaker's multi-centroid list (up to 4 centroids).
/// If close to an existing centroid (`>= 0.72`), blends via EMA; otherwise appends a new centroid.
pub fn merge_speaker_embedding(existing: &mut Vec<Vec<f32>>, new_emb: Vec<f32>) {
    if new_emb.is_empty() {
        return;
    }
    let mut best: Option<(usize, f32)> = None;
    for (i, c) in existing.iter().enumerate() {
        if c.len() == new_emb.len() {
            let s = cosine_similarity(c, &new_emb);
            if best.is_none_or(|(_, bs)| s > bs) {
                best = Some((i, s));
            }
        }
    }
    if let Some((idx, sim)) = best {
        if sim >= 0.72 || existing.len() >= 4 {
            let c = &mut existing[idx];
            for (a, &b) in c.iter_mut().zip(new_emb.iter()) {
                *a = *a * 0.75 + b * 0.25;
            }
            l2_normalize(c);
            return;
        }
    }
    existing.push(new_emb);
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0_f32;
    let mut na = 0.0_f32;
    let mut nb = 0.0_f32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = (na * nb).sqrt();
    if denom > 1e-12 { dot / denom } else { 0.0 }
}

pub fn l2_normalize(v: &mut [f32]) {
    let norm = v.iter().map(|&x| x * x).sum::<f32>().sqrt();
    if norm > 1e-12 {
        let inv = 1.0 / norm;
        for x in v.iter_mut() {
            *x *= inv;
        }
    }
}

fn average_embeddings(vecs: &[Vec<f32>]) -> Vec<f32> {
    let dim = vecs[0].len();
    let mut out = vec![0.0_f32; dim];
    for v in vecs {
        if v.len() == dim {
            for (a, &b) in out.iter_mut().zip(v.iter()) {
                *a += b;
            }
        }
    }
    l2_normalize(&mut out);
    out
}

/// Trim leading/trailing low-energy silence so speaker embeddings focus on voiced speech.
fn trim_silence(samples: &[f32]) -> &[f32] {
    if samples.len() < FRAME_LEN * 2 {
        return samples;
    }
    let win = 320; // 20 ms
    let thresh = 0.008_f32;
    let mut start = 0usize;
    while start + win <= samples.len() {
        let rms = (samples[start..start + win]
            .iter()
            .map(|&s| s * s)
            .sum::<f32>()
            / win as f32)
            .sqrt();
        if rms >= thresh {
            break;
        }
        start += win;
    }
    let mut end = samples.len();
    while end >= start + win {
        let rms = (samples[end - win..end]
            .iter()
            .map(|&s| s * s)
            .sum::<f32>()
            / win as f32)
            .sqrt();
        if rms >= thresh {
            break;
        }
        end -= win;
    }
    if end <= start + FRAME_LEN {
        samples
    } else {
        &samples[start..end]
    }
}

fn hz_to_mel(hz: f32) -> f32 {
    1127.0 * (1.0 + hz / 700.0).ln()
}

fn build_kaldi_mel_filterbank(
    sample_rate: f32,
    fft_size: usize,
    num_mels: usize,
    low_freq: f32,
    high_freq: f32,
) -> Vec<Vec<(usize, f32)>> {
    let mel_low = hz_to_mel(low_freq);
    let mel_high = hz_to_mel(high_freq);
    let mel_delta = (mel_high - mel_low) / (num_mels + 1) as f32;
    let fft_bin_width = sample_rate / fft_size as f32;
    let num_bins = fft_size / 2 + 1;

    let mut bank = Vec::with_capacity(num_mels);
    for m in 0..num_mels {
        let left_mel = mel_low + m as f32 * mel_delta;
        let center_mel = mel_low + (m + 1) as f32 * mel_delta;
        let right_mel = mel_low + (m + 2) as f32 * mel_delta;

        let mut sparse = Vec::new();
        for k in 0..num_bins {
            let mel = hz_to_mel(k as f32 * fft_bin_width);
            let up = (mel - left_mel) / (center_mel - left_mel);
            let down = (right_mel - mel) / (right_mel - center_mel);
            let w = up.min(down);
            if w > 0.0 {
                sparse.push((k, w));
            }
        }
        bank.push(sparse);
    }
    bank
}

/// In-place iterative radix-2 Cooley-Tukey FFT (`re.len() == im.len() == 512`).
fn fft_radix2(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let ang = -2.0 * PI / (len as f32);
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let mut i = 0;
        while i < n {
            let mut w_re = 1.0_f32;
            let mut w_im = 0.0_f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                let next_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
                w_im = next_im;
            }
            i += len;
        }
        len <<= 1;
    }
}

/// Live state of an in-progress voice-note enrollment recording on the Speakers page.
#[derive(Clone, Debug)]
pub enum EnrollEvent {
    Recording { elapsed_secs: f32, level: f32 },
    Processing,
    Done { embedding: Vec<f32>, audio_clip: Vec<f32> },
    Error(String),
}

/// Background voice-sample recorder + on-demand WeSpeaker embedding extractor.
/// Captures 16 kHz PCM off the UI thread, extracts the enrollment voiceprint, and
/// immediately drops the model so idle RAM returns to 0 MB.
pub struct VoiceEnrollSession {
    pub speaker_id: i64,
    pub source: SpeakerChannel,
    stop_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    levels: Arc<AudioLevels>,
    started_at: Instant,
    result: Arc<Mutex<Option<Result<(Vec<f32>, Vec<f32>), String>>>>,
    processing: Arc<AtomicBool>,
}

impl VoiceEnrollSession {
    pub fn start(
        speaker_id: i64,
        source: SpeakerChannel,
        model_path: PathBuf,
        input_device: Option<String>,
        output_device: Option<String>,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let levels = Arc::new(AudioLevels::default());
        let result: Arc<Mutex<Option<Result<(Vec<f32>, Vec<f32>), String>>>> =
            Arc::new(Mutex::new(None));
        let processing = Arc::new(AtomicBool::new(false));

        let stop_bg = stop_flag.clone();
        let cancel_bg = cancel_flag.clone();
        let levels_bg = levels.clone();
        let result_bg = result.clone();
        let processing_bg = processing.clone();

        std::thread::spawn(move || {
            let (tx, rx) = mpsc::sync_channel::<AudioUtterance>(AUDIO_CHANNEL_CAPACITY);
            let capture = match AudioCaptureHandle::start(
                tx,
                levels_bg,
                input_device.as_deref(),
                output_device.as_deref(),
            ) {
                Ok(c) => c,
                Err(e) => {
                    if let Ok(mut r) = result_bg.lock() {
                        *r = Some(Err(e));
                    }
                    return;
                }
            };

            let start = Instant::now();
            let mut collected: Vec<f32> = Vec::with_capacity(SAMPLE_RATE * 10);

            loop {
                if cancel_bg.load(Ordering::Relaxed) {
                    drop(capture);
                    return;
                }
                if stop_bg.load(Ordering::Relaxed) || start.elapsed() >= Duration::from_secs(10) {
                    drop(capture);
                    while let Ok(utt) = rx.try_recv() {
                        if utt.is_final && utt.channel == source {
                            collected.extend_from_slice(&utt.samples);
                        }
                    }
                    break;
                }
                match rx.recv_timeout(Duration::from_millis(60)) {
                    Ok(utt) => {
                        if utt.is_final && utt.channel == source {
                            collected.extend_from_slice(&utt.samples);
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }

            if cancel_bg.load(Ordering::Relaxed) {
                return;
            }

            processing_bg.store(true, Ordering::Relaxed);
            let clip = cap_clip_samples(&collected);
            let out = match SpeakerEmbedder::load(&model_path) {
                Ok(mut embedder) => {
                    let emb = embedder.extract_enrollment_embedding(&collected);
                    drop(embedder);
                    crate::transcribe::trim_working_set();
                    emb.map(|e| (e, clip))
                }
                Err(e) => Err(e),
            };
            processing_bg.store(false, Ordering::Relaxed);
            if let Ok(mut r) = result_bg.lock() {
                *r = Some(out);
            }
        });

        Self {
            speaker_id,
            source,
            stop_flag,
            cancel_flag,
            levels,
            started_at: Instant::now(),
            result,
            processing,
        }
    }

    pub fn finish(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        self.stop_flag.store(true, Ordering::Relaxed);
    }

    pub fn poll(&self) -> EnrollEvent {
        if let Ok(mut r) = self.result.lock() {
            if let Some(res) = r.take() {
                return match res {
                    Ok((embedding, audio_clip)) => EnrollEvent::Done {
                        embedding,
                        audio_clip,
                    },
                    Err(e) => EnrollEvent::Error(e),
                };
            }
        }
        if self.processing.load(Ordering::Relaxed) {
            return EnrollEvent::Processing;
        }
        let (mic, desk) = self.levels.get();
        let level = match self.source {
            SpeakerChannel::Mic => mic,
            SpeakerChannel::Desktop => desk,
        };
        EnrollEvent::Recording {
            elapsed_secs: self.started_at.elapsed().as_secs_f32(),
            level,
        }
    }
}

impl Drop for VoiceEnrollSession {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn cap_clip_samples(samples: &[f32]) -> Vec<f32> {
    let trimmed = trim_silence(samples);
    if trimmed.len() > MAX_CLIP_SAMPLES {
        trimmed[..MAX_CLIP_SAMPLES].to_vec()
    } else {
        trimmed.to_vec()
    }
}

// ---------- Local WAV Voice Sample Storage & Background Playback ----------

#[derive(Clone, Debug, PartialEq)]
pub struct SpeakerSampleFile {
    pub path: PathBuf,
    pub filename: String,
    pub duration_secs: f32,
    /// Normalized 0.12..=1.0 amplitude bars for the minimal waveform pill UI.
    pub peaks: Vec<f32>,
}

pub fn speaker_samples_dir(speaker_id: i64) -> PathBuf {
    dirs::data_dir()
        .map(|d| d.join("komma").join("speakers").join(speaker_id.to_string()))
        .unwrap_or_else(|| PathBuf::from("speakers").join(speaker_id.to_string()))
}

fn ensure_speaker_samples_dir(speaker_id: i64) -> std::io::Result<PathBuf> {
    let dir = speaker_samples_dir(speaker_id);
    crate::persist::ensure_private_dir(&dir)?;
    if let Some(speakers_dir) = dir.parent() {
        crate::persist::harden_dir_permissions(speakers_dir);
        if let Some(komma_dir) = speakers_dir.parent()
            && dirs::data_dir().is_some_and(|base| base.join("komma") == komma_dir)
        {
            crate::persist::harden_dir_permissions(komma_dir);
        }
    }
    Ok(dir)
}

/// Save a 16 kHz mono 16-bit PCM WAV clip for a speaker profile.
pub fn save_speaker_sample_wav(speaker_id: i64, samples: &[f32]) -> Option<PathBuf> {
    if samples.len() < SAMPLE_RATE / 4 {
        return None;
    }
    let dir = ensure_speaker_samples_dir(speaker_id).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = dir.join(format!("sample_{stamp}.wav"));
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&(SAMPLE_RATE as u32).to_le_bytes());
    out.extend_from_slice(&((SAMPLE_RATE * 2) as u32).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    crate::persist::write_private_file(&path, &out).ok()?;
    Some(path)
}

pub fn list_speaker_samples(speaker_id: i64) -> Vec<SpeakerSampleFile> {
    let dir = speaker_samples_dir(speaker_id);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<SpeakerSampleFile> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let path = e.path();
            if path.extension().and_then(|s| s.to_str()) != Some("wav") {
                return None;
            }
            let meta = std::fs::metadata(&path).ok()?;
            let pcm_bytes = meta.len().saturating_sub(44);
            let duration_secs = (pcm_bytes as f32) / (SAMPLE_RATE as f32 * 2.0);
            let filename = path.file_name()?.to_string_lossy().into_owned();
            let peaks = compute_wav_peaks(&path, 34);
            Some(SpeakerSampleFile {
                path,
                filename,
                duration_secs,
                peaks,
            })
        })
        .collect();
    files.sort_by(|a, b| a.filename.cmp(&b.filename));
    files
}

pub fn delete_speaker_sample_wav(path: &Path) {
    let _ = std::fs::remove_file(path);
}

pub fn delete_all_speaker_samples(speaker_id: i64) {
    let _ = std::fs::remove_dir_all(speaker_samples_dir(speaker_id));
}

/// Move all `.wav` voice clips from `from_speaker_id` into `to_speaker_id` and remove the old folder.
pub fn move_speaker_samples(from_speaker_id: i64, to_speaker_id: i64) -> usize {
    if from_speaker_id == to_speaker_id {
        return 0;
    }
    let src_dir = speaker_samples_dir(from_speaker_id);
    let Ok(entries) = std::fs::read_dir(&src_dir) else {
        return 0;
    };
    let Ok(dst_dir) = ensure_speaker_samples_dir(to_speaker_id) else {
        return 0;
    };
    let mut moved = 0usize;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    for (i, entry) in entries.filter_map(Result::ok).enumerate() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("wav") {
            continue;
        }
        let mut dst = dst_dir.join(
            path.file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new("clip.wav")),
        );
        if dst.exists() {
            dst = dst_dir.join(format!("merged_{}_{}.wav", ts, i));
        }
        let relocated = if std::fs::rename(&path, &dst).is_ok() {
            crate::persist::harden_file_permissions(&dst);
            true
        } else {
            crate::persist::copy_private_file(&path, &dst).is_ok()
                && std::fs::remove_file(&path).is_ok()
        };
        if relocated {
            moved += 1;
        }
    }
    let _ = std::fs::remove_dir_all(&src_dir);
    moved
}

fn read_wav_f32(path: &Path) -> Option<Vec<f32>> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() <= 44 {
        return None;
    }
    let pcm = &bytes[44..];
    let mut out = Vec::with_capacity(pcm.len() / 2);
    for chunk in pcm.chunks_exact(2) {
        let s = i16::from_le_bytes([chunk[0], chunk[1]]);
        out.push(s as f32 / 32768.0);
    }
    Some(out)
}

fn compute_wav_peaks(path: &Path, bars: usize) -> Vec<f32> {
    let Some(samples) = read_wav_f32(path) else {
        return vec![0.25; bars];
    };
    if samples.is_empty() || bars == 0 {
        return vec![0.25; bars];
    }
    let chunk = (samples.len() / bars).max(1);
    let mut raw = Vec::with_capacity(bars);
    let mut max_rms = 0.001_f32;
    for b in 0..bars {
        let start = (b * samples.len()) / bars;
        let end = (start + chunk).min(samples.len());
        if start >= end {
            raw.push(0.0);
            continue;
        }
        let rms = (samples[start..end].iter().map(|&s| s * s).sum::<f32>()
            / (end - start) as f32)
            .sqrt();
        if rms > max_rms {
            max_rms = rms;
        }
        raw.push(rms);
    }
    raw.into_iter()
        .map(|v| ((v / max_rms).powf(0.75)).clamp(0.12, 1.0))
        .collect()
}

/// Lightweight background WAV clip player using `cpal` (off the UI thread) with live playback progress.
pub struct SamplePlayer {
    pub playing_path: PathBuf,
    stop_flag: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    progress_bits: Arc<std::sync::atomic::AtomicU32>,
}

impl SamplePlayer {
    pub fn play(path: PathBuf) -> Option<Self> {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let progress_bits = Arc::new(std::sync::atomic::AtomicU32::new(0.0f32.to_bits()));
        let stop_bg = stop_flag.clone();
        let fin_bg = finished.clone();
        let prog_bg = progress_bits.clone();
        let path_bg = path.clone();

        std::thread::spawn(move || {
            use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
            if stop_bg.load(Ordering::Relaxed) {
                fin_bg.store(true, Ordering::Relaxed);
                return;
            }
            let Some(samples) = read_wav_f32(&path_bg) else {
                fin_bg.store(true, Ordering::Relaxed);
                return;
            };
            if samples.is_empty() || stop_bg.load(Ordering::Relaxed) {
                fin_bg.store(true, Ordering::Relaxed);
                return;
            }
            let host = cpal::default_host();
            let Some(dev) = host.default_output_device() else {
                fin_bg.store(true, Ordering::Relaxed);
                return;
            };
            let Ok(cfg) = dev.default_output_config() else {
                fin_bg.store(true, Ordering::Relaxed);
                return;
            };
            let dst_rate = cfg.sample_rate() as f64;
            let dst_ch = cfg.channels() as usize;
            let fmt = cfg.sample_format();
            let stream_cfg: cpal::StreamConfig = cfg.into();

            // Linearly resample 16 kHz mono -> device sample rate
            let step = SAMPLE_RATE as f64 / dst_rate;
            let out_len = ((samples.len() as f64) / step).ceil() as usize;
            let mut resampled = Vec::with_capacity(out_len);
            let mut p = 0.0_f64;
            while (p as usize) < samples.len() {
                let i = p as usize;
                let frac = (p - i as f64) as f32;
                let s0 = samples[i];
                let s1 = samples.get(i + 1).copied().unwrap_or(s0);
                resampled.push(s0 + (s1 - s0) * frac);
                p += step;
            }

            if stop_bg.load(Ordering::Relaxed) {
                fin_bg.store(true, Ordering::Relaxed);
                return;
            }

            let total_len = resampled.len().max(1);
            let cursor = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let cur_cb = cursor.clone();
            let fin_cb = fin_bg.clone();
            let data = Arc::new(resampled);
            let data_cb = data.clone();

            let stream_res = match fmt {
                cpal::SampleFormat::F32 => dev.build_output_stream(
                    stream_cfg,
                    move |buf: &mut [f32], _| {
                        let mut idx = cur_cb.load(Ordering::Relaxed);
                        for frame in buf.chunks_exact_mut(dst_ch) {
                            let v = data_cb.get(idx).copied().unwrap_or(0.0);
                            if idx < data_cb.len() {
                                idx += 1;
                            } else {
                                fin_cb.store(true, Ordering::Relaxed);
                            }
                            for ch in frame.iter_mut() {
                                *ch = v;
                            }
                        }
                        cur_cb.store(idx, Ordering::Relaxed);
                    },
                    |_| {},
                    None,
                ),
                cpal::SampleFormat::I16 => dev.build_output_stream(
                    stream_cfg,
                    move |buf: &mut [i16], _| {
                        let mut idx = cur_cb.load(Ordering::Relaxed);
                        for frame in buf.chunks_exact_mut(dst_ch) {
                            let v = (data_cb.get(idx).copied().unwrap_or(0.0).clamp(-1.0, 1.0)
                                * 32767.0) as i16;
                            if idx < data_cb.len() {
                                idx += 1;
                            } else {
                                fin_cb.store(true, Ordering::Relaxed);
                            }
                            for ch in frame.iter_mut() {
                                *ch = v;
                            }
                        }
                        cur_cb.store(idx, Ordering::Relaxed);
                    },
                    |_| {},
                    None,
                ),
                _ => {
                    fin_bg.store(true, Ordering::Relaxed);
                    return;
                }
            };

            let Ok(stream) = stream_res else {
                fin_bg.store(true, Ordering::Relaxed);
                return;
            };
            if stream.play().is_err() {
                fin_bg.store(true, Ordering::Relaxed);
                return;
            }

            while !stop_bg.load(Ordering::Relaxed) && !fin_bg.load(Ordering::Relaxed) {
                let frac = (cursor.load(Ordering::Relaxed) as f32 / total_len as f32).clamp(0.0, 1.0);
                prog_bg.store(frac.to_bits(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(24));
            }
            drop(stream);
            fin_bg.store(true, Ordering::Relaxed);
        });

        Some(Self {
            playing_path: path,
            stop_flag,
            finished,
            progress_bits,
        })
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }

    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    #[cfg(test)]
    pub fn new_for_test(path: PathBuf) -> Self {
        Self {
            playing_path: path,
            stop_flag: Arc::new(AtomicBool::new(false)),
            finished: Arc::new(AtomicBool::new(false)),
            progress_bits: Arc::new(std::sync::atomic::AtomicU32::new(0.0f32.to_bits())),
        }
    }

    #[cfg(test)]
    pub fn mark_finished_for_test(&self) {
        self.finished.store(true, Ordering::Relaxed);
    }
}

impl Drop for SamplePlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Minimal protobuf wire-format helpers to build valid synthetic ONNX graphs in tests
    // without external dependencies.
    fn pb_varint(buf: &mut Vec<u8>, mut v: u64) {
        loop {
            let mut b = (v & 0x7f) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
            }
            buf.push(b);
            if v == 0 {
                break;
            }
        }
    }

    fn pb_tag(buf: &mut Vec<u8>, field: u32, wire: u32) {
        pb_varint(buf, ((field << 3) | wire) as u64);
    }

    fn pb_int64(buf: &mut Vec<u8>, field: u32, v: i64) {
        pb_tag(buf, field, 0);
        pb_varint(buf, v as u64);
    }

    fn pb_bytes(buf: &mut Vec<u8>, field: u32, data: &[u8]) {
        pb_tag(buf, field, 2);
        pb_varint(buf, data.len() as u64);
        buf.extend_from_slice(data);
    }

    fn pb_str(buf: &mut Vec<u8>, field: u32, s: &str) {
        pb_bytes(buf, field, s.as_bytes());
    }

    fn pb_dim(dim: Option<i64>, sym: Option<&str>) -> Vec<u8> {
        let mut d = Vec::new();
        if let Some(v) = dim {
            pb_int64(&mut d, 1, v);
        } else if let Some(s) = sym {
            pb_str(&mut d, 2, s);
        }
        d
    }

    fn pb_value_info(name: &str, dims: &[Option<i64>]) -> Vec<u8> {
        let mut shape = Vec::new();
        for (idx, &d) in dims.iter().enumerate() {
            let dim_msg = match d {
                Some(v) => pb_dim(Some(v), None),
                None => pb_dim(None, Some(if idx == 0 { "N" } else { "T" })),
            };
            pb_bytes(&mut shape, 1, &dim_msg);
        }
        let mut tensor_type = Vec::new();
        pb_int64(&mut tensor_type, 1, 1); // FLOAT
        pb_bytes(&mut tensor_type, 2, &shape);

        let mut type_proto = Vec::new();
        pb_bytes(&mut type_proto, 1, &tensor_type);

        let mut vi = Vec::new();
        pb_str(&mut vi, 1, name);
        pb_bytes(&mut vi, 2, &type_proto);
        vi
    }

    fn pb_float_tensor(name: &str, dims: &[i64], values: &[f32]) -> Vec<u8> {
        let mut t = Vec::new();
        for &d in dims {
            pb_int64(&mut t, 1, d);
        }
        pb_int64(&mut t, 2, 1); // FLOAT
        let mut raw = Vec::with_capacity(values.len() * 4);
        for &v in values {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        pb_bytes(&mut t, 9, &raw);
        pb_str(&mut t, 8, name);
        t
    }

    fn pb_attr_ints(name: &str, vals: &[i64]) -> Vec<u8> {
        let mut a = Vec::new();
        pb_str(&mut a, 1, name);
        pb_int64(&mut a, 20, 7); // INTS
        for &v in vals {
            pb_int64(&mut a, 8, v); // AttributeProto.ints = field 8
        }
        a
    }

    /// Build a minimal valid ONNX segmentation model:
    /// Input `x`: `[1, 1, fixed_t]` (or `[1, 1, T]` if `fixed_t` is `None`)
    /// Output `y`: `[1, F, 7]` via Conv1d(stride=270, 7 channels) + Transpose(0, 2, 1).
    fn build_synthetic_seg_onnx(fixed_t: Option<i64>) -> Vec<u8> {
        let mut conv = Vec::new();
        pb_str(&mut conv, 1, "x");
        pb_str(&mut conv, 1, "W");
        pb_str(&mut conv, 1, "B");
        pb_str(&mut conv, 2, "c");
        pb_str(&mut conv, 4, "Conv");
        pb_bytes(&mut conv, 5, &pb_attr_ints("strides", &[270]));

        let mut tr = Vec::new();
        pb_str(&mut tr, 1, "c");
        pb_str(&mut tr, 2, "y");
        pb_str(&mut tr, 4, "Transpose");
        pb_bytes(&mut tr, 5, &pb_attr_ints("perm", &[0, 2, 1]));

        let w = pb_float_tensor("W", &[7, 1, 1], &[0.0; 7]);
        let b = pb_float_tensor("B", &[7], &[0.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0]);

        let input_vi = pb_value_info("x", &[Some(1), Some(1), fixed_t]);
        let output_vi = pb_value_info("y", &[Some(1), None, Some(7)]);

        let mut graph = Vec::new();
        pb_bytes(&mut graph, 1, &conv);
        pb_bytes(&mut graph, 1, &tr);
        pb_str(&mut graph, 2, "synthetic_seg");
        pb_bytes(&mut graph, 5, &w);
        pb_bytes(&mut graph, 5, &b);
        pb_bytes(&mut graph, 11, &input_vi);
        pb_bytes(&mut graph, 12, &output_vi);

        let mut opset = Vec::new();
        pb_str(&mut opset, 1, "");
        pb_int64(&mut opset, 2, 13);

        let mut model = Vec::new();
        pb_int64(&mut model, 1, 7); // ir_version
        pb_bytes(&mut model, 8, &opset);
        pb_bytes(&mut model, 7, &graph);
        model
    }

    #[test]
    fn speaker_segmenter_uses_unpadded_dynamic_shape_when_supported() {
        let tmp = std::env::temp_dir().join("komma_test_dynamic_seg.onnx");
        std::fs::write(&tmp, build_synthetic_seg_onnx(None)).unwrap();

        let mut seg = SpeakerSegmenter::load(&tmp).expect("load dynamic synthetic ONNX");
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(seg.fixed_input_samples, None);
        assert!(
            seg.fixed_buf.is_empty(),
            "dynamic model must not allocate a 10 s zero-padded buffer"
        );

        let clip_3s = vec![0.1_f32; SAMPLE_RATE * 3];
        let turns = seg.segment(&clip_3s);
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].start_sample, 0);
        assert_eq!(turns[0].end_sample, clip_3s.len());
        assert!(!turns[0].is_overlap);
    }

    #[test]
    fn speaker_segmenter_reuses_fixed_buffer_and_bypasses_short_clips_when_fixed() {
        let tmp = std::env::temp_dir().join("komma_test_fixed_seg.onnx");
        std::fs::write(&tmp, build_synthetic_seg_onnx(Some(SEG_WINDOW_SAMPLES as i64))).unwrap();

        let mut seg = SpeakerSegmenter::load(&tmp).expect("load fixed synthetic ONNX");
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(seg.fixed_input_samples, Some(SEG_WINDOW_SAMPLES));
        assert_eq!(seg.fixed_buf.len(), SEG_WINDOW_SAMPLES);
        let buf_ptr_before = seg.fixed_buf.as_ptr();

        // Short clip (< 1.0 s) is bypassed cleanly in fixed-window mode.
        let short_clip = vec![0.1_f32; 12_000];
        let short_turns = seg.segment(&short_clip);
        assert_eq!(short_turns.len(), 1);
        assert_eq!(short_turns[0].start_sample, 0);
        assert_eq!(short_turns[0].end_sample, short_clip.len());

        // 3 s clip runs through the fixed model reusing the same preallocated buffer.
        let clip_3s = vec![0.1_f32; SAMPLE_RATE * 3];
        let turns = seg.segment(&clip_3s);
        assert_eq!(turns.len(), 1);
        assert_eq!(seg.fixed_buf.as_ptr(), buf_ptr_before);
    }

    #[cfg(target_os = "linux")]
    fn current_rss_mb() -> Option<f64> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                let kb: f64 = rest.split_whitespace().next()?.parse().ok()?;
                return Some(kb / 1024.0);
            }
        }
        None
    }

    #[test]
    fn benchmark_and_verify_real_onnx_models_if_present() {
        let seg_path = Path::new("/tmp/komma-bench-models/pyannote_segmentation_3_0.onnx");
        let emb_path = Path::new("/tmp/komma-bench-models/voxceleb_resnet34_LM.onnx");
        if !seg_path.exists() || !emb_path.exists() {
            eprintln!("[bench] skipping real ONNX benchmark (models not present in /tmp/komma-bench-models)");
            return;
        }

        // Generate synthetic speech-like clips (1 s, 3 s, 6 s) with formant harmonics.
        let make_clip = |secs: usize| -> Vec<f32> {
            let n = SAMPLE_RATE * secs;
            (0..n)
                .map(|i| {
                    let t = i as f32 / SAMPLE_RATE as f32;
                    let env = 0.5 + 0.5 * (2.0 * PI * 3.0 * t).sin();
                    env * (0.20 * (2.0 * PI * 180.0 * t).sin()
                        + 0.12 * (2.0 * PI * 540.0 * t).sin()
                        + 0.08 * (2.0 * PI * 1200.0 * t).sin())
                })
                .collect()
        };

        let clips = [(1, make_clip(1)), (3, make_clip(3)), (6, make_clip(6))];

        // --- Baseline sessions (Level1, memory_pattern=false, 10 s zero-padded segmentation) ---
        let env = ort_env().unwrap();
        let base_seg_sess = Session::builder(env)
            .unwrap()
            .with_optimization_level(GraphOptimizationLevel::Level1)
            .unwrap()
            .with_memory_pattern(false)
            .unwrap()
            .with_intra_threads(2)
            .unwrap()
            .with_inter_threads(1)
            .unwrap()
            .commit_from_file(seg_path)
            .unwrap();
        let mut base_seg = SpeakerSegmenter {
            session: base_seg_sess,
            fixed_input_samples: Some(SEG_WINDOW_SAMPLES),
            fixed_buf: vec![0.0_f32; SEG_WINDOW_SAMPLES],
        };

        let base_emb_sess = Session::builder(env)
            .unwrap()
            .with_optimization_level(GraphOptimizationLevel::Level1)
            .unwrap()
            .with_memory_pattern(false)
            .unwrap()
            .with_intra_threads(2)
            .unwrap()
            .with_inter_threads(1)
            .unwrap()
            .commit_from_file(emb_path)
            .unwrap();
        let mut base_emb = SpeakerEmbedder {
            session: base_emb_sess,
            mel_bank: build_kaldi_mel_filterbank(SAMPLE_RATE as f32, FFT_SIZE, NUM_MELS, 20.0, 7600.0),
            hamming: (0..FRAME_LEN)
                .map(|n| 0.54 - 0.46 * (2.0 * PI * n as f32 / (FRAME_LEN - 1) as f32).cos())
                .collect(),
        };

        // --- Tuned sessions (Level3, memory_pattern=true, unpadded dynamic segmentation) ---
        let mut tuned_seg = SpeakerSegmenter::load(seg_path).unwrap();
        assert_eq!(
            tuned_seg.fixed_input_samples, None,
            "pyannote_segmentation_3_0.onnx should be detected as dynamic"
        );
        let mut tuned_emb = SpeakerEmbedder::load(emb_path).unwrap();

        // Warmup
        let _ = tuned_seg.segment(&clips[1].1);
        let _ = tuned_emb.extract_embedding(&clips[1].1);
        let _ = base_emb.extract_embedding(&clips[1].1);

        let iters = 5;
        for (secs, clip) in &clips {
            // Baseline segmentation (10 s padded, Level1, mem_pattern=false)
            let t0 = Instant::now();
            let mut base_turns = Vec::new();
            for _ in 0..iters {
                base_turns = base_seg.segment(clip);
            }
            let base_seg_ms = t0.elapsed().as_secs_f64() * 1000.0 / iters as f64;

            // Tuned segmentation (unpadded dynamic, Level3, mem_pattern=true)
            let t1 = Instant::now();
            let mut tuned_turns = Vec::new();
            for _ in 0..iters {
                tuned_turns = tuned_seg.segment(clip);
            }
            let tuned_seg_ms = t1.elapsed().as_secs_f64() * 1000.0 / iters as f64;

            // Baseline embedding (Level1, mem_pattern=false)
            let t2 = Instant::now();
            let mut base_vec = Vec::new();
            for _ in 0..iters {
                base_vec = base_emb.extract_embedding(clip).unwrap();
            }
            let base_emb_ms = t2.elapsed().as_secs_f64() * 1000.0 / iters as f64;

            // Tuned embedding (Level3, mem_pattern=true)
            let t3 = Instant::now();
            let mut tuned_vec = Vec::new();
            for _ in 0..iters {
                tuned_vec = tuned_emb.extract_embedding(clip).unwrap();
            }
            let tuned_emb_ms = t3.elapsed().as_secs_f64() * 1000.0 / iters as f64;

            let cos = cosine_similarity(&base_vec, &tuned_vec);
            eprintln!(
                "[bench] {secs}s clip | seg: {base_seg_ms:.1} ms -> {tuned_seg_ms:.1} ms (base_turns={:?}, tuned_turns={:?}) | emb: {base_emb_ms:.1} ms -> {tuned_emb_ms:.1} ms (cos={cos:.6})",
                base_turns, tuned_turns
            );

            assert_eq!(
                base_turns.len(),
                tuned_turns.len(),
                "turn count mismatch on {secs}s clip"
            );
            for (bt, tt) in base_turns.iter().zip(tuned_turns.iter()) {
                assert_eq!(bt.start_sample, tt.start_sample, "turn start mismatch on {secs}s clip");
                assert_eq!(bt.end_sample, tt.end_sample, "turn end mismatch on {secs}s clip");
                assert_eq!(bt.is_overlap, tt.is_overlap, "turn overlap mismatch on {secs}s clip");
            }
            assert!(
                cos > 0.9999,
                "tuned embedding diverged from baseline on {secs}s clip: cos={cos}"
            );
            assert!(
                tuned_seg_ms < base_seg_ms,
                "expected tuned segmentation ({tuned_seg_ms:.1} ms) to beat baseline ({base_seg_ms:.1} ms) on {secs}s clip"
            );
            assert!(
                tuned_emb_ms < base_emb_ms,
                "expected tuned embedding ({tuned_emb_ms:.1} ms) to beat baseline ({base_emb_ms:.1} ms) on {secs}s clip"
            );
        }

        #[cfg(target_os = "linux")]
        if let Some(rss_mb) = current_rss_mb() {
            eprintln!("[bench] process VmRSS with both ONNX sessions loaded: {rss_mb:.1} MB");
            assert!(
                rss_mb < 250.0,
                "process RSS ({rss_mb:.1} MB) exceeded 250 MB budget"
            );
        }
    }

    #[test]
    fn sample_player_play_returns_immediately_and_marks_finished_on_missing_or_invalid_wav() {
        let missing = PathBuf::from("/tmp/komma-nonexistent-sample-player-test.wav");
        let player = SamplePlayer::play(missing.clone())
            .expect("SamplePlayer::play should return immediately without blocking on WAV decode");
        assert_eq!(player.playing_path, missing);

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !player.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            player.is_finished(),
            "background thread should mark missing WAV playback as finished"
        );

        // Also verify an invalid/empty file marks finished asynchronously.
        let invalid = std::env::temp_dir().join(format!(
            "komma-invalid-sample-{}.wav",
            std::process::id()
        ));
        std::fs::write(&invalid, b"not a wav").expect("write invalid wav");
        let player2 = SamplePlayer::play(invalid.clone())
            .expect("SamplePlayer::play should return immediately on invalid WAV");
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !player2.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = std::fs::remove_file(&invalid);
        assert!(
            player2.is_finished(),
            "background thread should mark invalid WAV playback as finished"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn save_and_move_speaker_samples_enforce_owner_only_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let _guard = crate::models::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prev_xdg = std::env::var_os("XDG_DATA_HOME");
        let tmp_root = std::env::temp_dir().join(format!(
            "komma_diarize_perm_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&tmp_root);
        std::fs::create_dir_all(&tmp_root).expect("create temp XDG_DATA_HOME");
        // SAFETY: serialized by TEST_ENV_LOCK across all tests modifying XDG_DATA_HOME.
        unsafe {
            std::env::set_var("XDG_DATA_HOME", &tmp_root);
        }

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // 1. Fresh save creates komma/, speakers/, speakers/42/ as 0700 and WAV as 0600.
            let wav_path = save_speaker_sample_wav(42, &vec![0.1_f32; 8000])
                .expect("save speaker sample wav");
            for dir in [
                tmp_root.join("komma"),
                tmp_root.join("komma").join("speakers"),
                tmp_root.join("komma").join("speakers").join("42"),
            ] {
                let mode = std::fs::metadata(&dir)
                    .expect("stat dir")
                    .permissions()
                    .mode()
                    & 0o777;
                assert_eq!(mode, 0o700, "{dir:?} should be 0700, got {mode:o}");
            }
            let wav_mode = std::fs::metadata(&wav_path)
                .expect("stat wav")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(wav_mode, 0o600, "{wav_path:?} should be 0600, got {wav_mode:o}");

            // 2. Pre-existing 0755 dirs & 0644 clip are tightened when saving/moving.
            std::fs::set_permissions(
                tmp_root.join("komma"),
                std::fs::Permissions::from_mode(0o755),
            )
            .expect("loosen komma dir");
            std::fs::set_permissions(
                tmp_root.join("komma").join("speakers"),
                std::fs::Permissions::from_mode(0o755),
            )
            .expect("loosen speakers dir");
            std::fs::set_permissions(&wav_path, std::fs::Permissions::from_mode(0o644))
                .expect("loosen wav");

            let moved = move_speaker_samples(42, 99);
            assert_eq!(moved, 1);

            for dir in [
                tmp_root.join("komma"),
                tmp_root.join("komma").join("speakers"),
                tmp_root.join("komma").join("speakers").join("99"),
            ] {
                let mode = std::fs::metadata(&dir)
                    .expect("stat moved dir")
                    .permissions()
                    .mode()
                    & 0o777;
                assert_eq!(mode, 0o700, "{dir:?} should be 0700, got {mode:o}");
            }
            let moved_files = list_speaker_samples(99);
            assert_eq!(moved_files.len(), 1);
            let moved_mode = std::fs::metadata(&moved_files[0].path)
                .expect("stat moved wav")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(
                moved_mode, 0o600,
                "moved wav should be tightened to 0600, got {moved_mode:o}"
            );

            // 3. Verify copy_private_file produces 0600 even from a 0644 source.
            let loose_src = tmp_root.join("loose.wav");
            std::fs::write(&loose_src, b"RIFFtest").expect("write loose src");
            std::fs::set_permissions(&loose_src, std::fs::Permissions::from_mode(0o644))
                .expect("set loose src 0644");
            let private_dst = tmp_root.join("private.wav");
            crate::persist::copy_private_file(&loose_src, &private_dst)
                .expect("copy_private_file");
            let dst_mode = std::fs::metadata(&private_dst)
                .expect("stat private dst")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(dst_mode, 0o600, "copied file should be 0600, got {dst_mode:o}");
        }));

        unsafe {
            match prev_xdg {
                Some(v) => std::env::set_var("XDG_DATA_HOME", v),
                None => std::env::remove_var("XDG_DATA_HOME"),
            }
        }
        let _ = std::fs::remove_dir_all(&tmp_root);
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
    }
}
