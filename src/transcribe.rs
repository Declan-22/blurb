//! On-demand local transcription worker backed by `transcribe-cpp`
//! (NVIDIA Parakeet TDT 0.6B v3 Q8_0 GGUF on `ggml-vulkan` / `metal`).
//!
//! Memory lifecycle:
//! - Model is NOT loaded at app startup (idle RAM stays <100 MB).
//! - Calling `RecordingSession::start(...)` loads Parakeet GGUF (offloading weights to GPU VRAM
//!   via Vulkan/Metal so CPU RAM stays <250 MB) and starts dual-channel audio capture.
//! - Calling `stop()` (or dropping `RecordingSession`) stops audio capture, drains the final
//!   utterance, and explicitly drops `Session` + `Model` so VRAM & RSS return immediately to idle.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Duration;

use transcribe_cpp::{Backend, Model, ModelOptions, RunOptions, Session};

static ASR_BACKENDS_INIT: OnceLock<()> = OnceLock::new();

/// Maximum audio window (4.0 s @ 16 kHz) decoded per live partial snapshot.
/// Caps per-partial ASR work so cumulative partial decoding scales O(N) linearly
/// with utterance duration instead of O(N^2), while finalized utterances still
/// decode the full utterance audio.
pub const MAX_PARTIAL_WINDOW_SAMPLES: usize = 16_000 * 4;

/// Return the trailing bounded slice of audio to decode for a live partial snapshot.
pub(crate) fn bounded_partial_slice(samples: &[f32]) -> &[f32] {
    let start = samples.len().saturating_sub(MAX_PARTIAL_WINDOW_SAMPLES);
    &samples[start..]
}

/// Select the audio slice passed to `session.run` for an utterance:
/// full audio for finalized segments, bounded trailing window for live partials.
pub(crate) fn select_audio_for_decode(utt: &AudioUtterance) -> &[f32] {
    if utt.is_final {
        &utt.samples
    } else {
        bounded_partial_slice(&utt.samples)
    }
}

/// Per-channel coalescing queue for the transcription worker.
///
/// Guarantees:
/// - All finalized chunks are preserved in strict arrival order.
/// - At most one latest partial is retained per channel (`Mic` and `Desktop`).
/// - Any newer partial or finalized chunk for a channel evicts any older queued partial
///   for that same channel.
/// - Finalized chunks always dequeue ahead of pending partial snapshots.
#[derive(Default)]
pub(crate) struct UtteranceQueue {
    finals: VecDeque<AudioUtterance>,
    mic_partial: Option<(u64, AudioUtterance)>,
    desktop_partial: Option<(u64, AudioUtterance)>,
    next_seq: u64,
}

impl UtteranceQueue {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Push an utterance into the queue. Returns `true` if a finalized chunk evicted a
    /// previously queued partial on the same channel.
    pub(crate) fn push(&mut self, utt: AudioUtterance) -> bool {
        if utt.is_final {
            let evicted = match utt.channel {
                SpeakerChannel::Mic => self.mic_partial.take().is_some(),
                SpeakerChannel::Desktop => self.desktop_partial.take().is_some(),
            };
            self.finals.push_back(utt);
            evicted
        } else {
            let seq = self.next_seq;
            self.next_seq = self.next_seq.wrapping_add(1);
            match utt.channel {
                SpeakerChannel::Mic => self.mic_partial = Some((seq, utt)),
                SpeakerChannel::Desktop => self.desktop_partial = Some((seq, utt)),
            }
            false
        }
    }

    pub(crate) fn has_pending_partial(&self) -> bool {
        self.mic_partial.is_some() || self.desktop_partial.is_some()
    }

    /// Drain all currently buffered utterances from `rx` into the queue.
    /// Returns `true` if any queued partial was evicted by a finalized chunk.
    pub(crate) fn drain_channel(&mut self, rx: &mpsc::Receiver<AudioUtterance>) -> bool {
        let mut evicted_any = false;
        while let Ok(utt) = rx.try_recv() {
            if self.push(utt) {
                evicted_any = true;
            }
        }
        evicted_any
    }

    /// Push an utterance and release `partial_in_flight` if a final evicted the last pending partial.
    pub(crate) fn push_and_release_if_evicted(
        &mut self,
        utt: AudioUtterance,
        partial_in_flight: &AtomicBool,
    ) {
        if self.push(utt) && !self.has_pending_partial() {
            partial_in_flight.store(false, Ordering::Release);
        }
    }

    /// Drain `rx` and release `partial_in_flight` if a final evicted the last pending partial.
    pub(crate) fn drain_channel_and_release_if_evicted(
        &mut self,
        rx: &mpsc::Receiver<AudioUtterance>,
        partial_in_flight: &AtomicBool,
    ) {
        if self.drain_channel(rx) && !self.has_pending_partial() {
            partial_in_flight.store(false, Ordering::Release);
        }
    }

    pub(crate) fn pop_final(&mut self) -> Option<AudioUtterance> {
        self.finals.pop_front()
    }

    pub(crate) fn pop_next(&mut self) -> Option<AudioUtterance> {
        if let Some(final_utt) = self.finals.pop_front() {
            return Some(final_utt);
        }
        match (&self.mic_partial, &self.desktop_partial) {
            (Some((m_seq, _)), Some((d_seq, _))) => {
                if m_seq <= d_seq {
                    self.mic_partial.take().map(|(_, u)| u)
                } else {
                    self.desktop_partial.take().map(|(_, u)| u)
                }
            }
            (Some(_), None) => self.mic_partial.take().map(|(_, u)| u),
            (None, Some(_)) => self.desktop_partial.take().map(|(_, u)| u),
            (None, None) => None,
        }
    }
}

use crate::audio::{AUDIO_CHANNEL_CAPACITY, AudioCaptureHandle, AudioLevels, AudioUtterance};
use crate::diarize::{
    DiarizerSync, MeetingDiarizer, SAMPLE_RATE as DIARIZE_SR, SpeakerEmbedder, SpeakerSegmenter,
};
use crate::persist::{SpeakerChannel, SpeakerProfileRecord};

#[derive(Clone, Debug)]
pub enum TranscriptEvent {
    Status(String),
    Ready,
    Partial {
        channel: SpeakerChannel,
        text: String,
    },
    Segment {
        channel: SpeakerChannel,
        speaker_id: Option<i64>,
        speaker_label: Option<String>,
        speaker_color: Option<u32>,
        start_ms: i64,
        text: String,
    },
    AutoCreatedSpeaker {
        name: String,
        color_idx: u32,
        embeddings: Vec<Vec<f32>>,
        sample_count: i64,
        clips: Vec<Vec<f32>>,
    },
    Error(String),
    Stopped,
}

pub struct RecordingSession {
    pub meeting_id: i64,
    stop_flag: Arc<AtomicBool>,
    events: Arc<Mutex<VecDeque<TranscriptEvent>>>,
    sync_queue: Arc<Mutex<Vec<DiarizerSync>>>,
    levels: Arc<AudioLevels>,
    transcribing_ch: Arc<AtomicU8>,
}

impl RecordingSession {
    pub fn start(
        meeting_id: i64,
        model_path: PathBuf,
        diarize_model_path: Option<PathBuf>,
        seg_model_path: Option<PathBuf>,
        saved_speakers: Vec<SpeakerProfileRecord>,
        restricted_speaker_ids: Vec<i64>,
        expected_speakers: Option<u8>,
        input_device: Option<String>,
        output_device: Option<String>,
        base_offset_ms: i64,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let events = Arc::new(Mutex::new(VecDeque::new()));
        let sync_queue = Arc::new(Mutex::new(Vec::new()));
        let levels = Arc::new(AudioLevels::default());
        let transcribing_ch = Arc::new(AtomicU8::new(0));

        let stop_bg = stop_flag.clone();
        let events_bg = events.clone();
        let sync_bg = sync_queue.clone();
        let levels_bg = levels.clone();
        let transcribing_bg = transcribing_ch.clone();

        let _ = std::thread::Builder::new()
            .name("komma-asr".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
            let push = |ev: TranscriptEvent| {
                if let Ok(mut q) = events_bg.lock() {
                    q.push_back(ev);
                }
            };

            let model_name = model_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("ASR model")
                .to_string();
            push(TranscriptEvent::Status(format!(
                "Loading {model_name} (GGUF)..."
            )));

            ASR_BACKENDS_INIT.get_or_init(|| {
                let _ = transcribe_cpp::init_backends_default();
            });

            let is_cohere = model_name.to_ascii_lowercase().contains("cohere");
            let load_opts = if is_cohere {
                ModelOptions {
                    backend: Backend::Cpu,
                    no_mmap: true,
                    ..Default::default()
                }
            } else {
                ModelOptions::default()
            };
            eprintln!(
                "[komma::asr] loading {} (backend={:?}, no_mmap={})",
                model_path.display(),
                load_opts.backend,
                load_opts.no_mmap
            );
            let model = match Model::load_with(&model_path, &load_opts) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("komma-asr: failed to load {model_name}: {e}");
                    push(TranscriptEvent::Error(format!(
                        "Failed to load {model_name}: {e}"
                    )));
                    push(TranscriptEvent::Stopped);
                    return;
                }
            };
            eprintln!(
                "[komma::asr] loaded arch={} variant={} backend={}",
                model.arch(),
                model.variant(),
                model.backend()
            );
            let mut session = match model.session() {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("komma-asr: failed to create session for {model_name}: {e}");
                    drop(model);
                    trim_working_set();
                    push(TranscriptEvent::Error(format!(
                        "Failed to create transcription session: {e}"
                    )));
                    push(TranscriptEvent::Stopped);
                    return;
                }
            };
            eprintln!("[komma::asr] ready");

            if stop_bg.load(Ordering::Relaxed) {
                drop(session);
                drop(model);
                trim_working_set();
                push(TranscriptEvent::Stopped);
                return;
            }

            let mut diarizer_pair: Option<(
                SpeakerEmbedder,
                Option<SpeakerSegmenter>,
                MeetingDiarizer,
            )> = if let Some(d_path) = diarize_model_path {
                push(TranscriptEvent::Status(
                    "Loading speaker diarization models...".to_string(),
                ));
                match SpeakerEmbedder::load(&d_path) {
                    Ok(emb) => {
                        let seg = seg_model_path.and_then(|sp| match SpeakerSegmenter::load(&sp) {
                            Ok(s) => {
                                eprintln!("[komma::diarize] pyannote-segmentation-3.0 ready");
                                Some(s)
                            }
                            Err(e) => {
                                eprintln!("[komma::diarize] segmentation load failed: {e}");
                                None
                            }
                        });
                        eprintln!(
                            "[komma::diarize] WeSpeaker ready ({} saved profiles, seg={})",
                            saved_speakers.len(),
                            seg.is_some()
                        );
                        // Shed temporary ONNX protobuf parse scratch buffers immediately after load
                        trim_working_set();
                        Some((
                            emb,
                            seg,
                            MeetingDiarizer::new(
                                saved_speakers,
                                restricted_speaker_ids,
                                expected_speakers,
                            ),
                        ))
                    }
                    Err(e) => {
                        eprintln!("[komma::diarize] failed to load: {e}");
                        None
                    }
                }
            } else {
                None
            };

            let (tx, rx) = mpsc::sync_channel::<AudioUtterance>(AUDIO_CHANNEL_CAPACITY);
            let partial_in_flight = Arc::new(AtomicBool::new(false));
            let capture = match AudioCaptureHandle::start_with_diarize(
                tx,
                levels_bg,
                partial_in_flight.clone(),
                input_device.as_deref(),
                output_device.as_deref(),
                diarizer_pair.is_some(),
            ) {
                Ok(c) => c,
                Err(e) => {
                    drop(diarizer_pair);
                    drop(session);
                    drop(model);
                    trim_working_set();
                    push(TranscriptEvent::Error(e));
                    push(TranscriptEvent::Stopped);
                    return;
                }
            };

            push(TranscriptEvent::Ready);

            let opts = RunOptions::default();

            let drain_sync =
                |diarizer_pair: &mut Option<(SpeakerEmbedder, Option<SpeakerSegmenter>, MeetingDiarizer)>| {
                    if let Ok(mut q) = sync_bg.lock() {
                        if !q.is_empty() {
                            if let Some((_, _, diarizer)) = diarizer_pair.as_mut() {
                                for cmd in q.drain(..) {
                                    diarizer.apply_sync(cmd);
                                }
                            } else {
                                q.clear();
                            }
                        }
                    }
                };

            let mut queue = UtteranceQueue::new();

            loop {
                drain_sync(&mut diarizer_pair);
                if stop_bg.load(Ordering::Relaxed) {
                    // Stop capture & flush any final speech chunk, then drain remaining final chunks
                    drop(capture);
                    queue.drain_channel(&rx);
                    while let Some(utt) = queue.pop_final() {
                        drain_sync(&mut diarizer_pair);
                        transcribe_utterance(
                            &mut session,
                            diarizer_pair.as_mut(),
                            utt,
                            &opts,
                            &transcribing_bg,
                            base_offset_ms,
                            &push,
                        );
                    }
                    // Explicitly drop diarizer, session & model so VRAM and CPU RAM free immediately
                    drop(diarizer_pair);
                    drop(session);
                    drop(model);
                    trim_working_set();
                    push(TranscriptEvent::Stopped);
                    return;
                }

                // Coalesce everything currently buffered before picking the next job so stale
                // partials are dropped across both channels and finals always run first.
                queue.drain_channel_and_release_if_evicted(&rx, &partial_in_flight);
                let next_utt = if let Some(utt) = queue.pop_next() {
                    Some(utt)
                } else {
                    match rx.recv_timeout(Duration::from_millis(80)) {
                        Ok(utt) => {
                            queue.push_and_release_if_evicted(utt, &partial_in_flight);
                            queue.drain_channel_and_release_if_evicted(&rx, &partial_in_flight);
                            queue.pop_next()
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            drop(capture);
                            while let Some(utt) = queue.pop_final() {
                                drain_sync(&mut diarizer_pair);
                                transcribe_utterance(
                                    &mut session,
                                    diarizer_pair.as_mut(),
                                    utt,
                                    &opts,
                                    &transcribing_bg,
                                    base_offset_ms,
                                    &push,
                                );
                            }
                            drop(diarizer_pair);
                            drop(session);
                            drop(model);
                            trim_working_set();
                            push(TranscriptEvent::Stopped);
                            return;
                        }
                    }
                };

                if let Some(utt) = next_utt {
                    let is_partial = !utt.is_final;
                    if utt.is_final || !stop_bg.load(Ordering::Relaxed) {
                        drain_sync(&mut diarizer_pair);
                        transcribe_utterance(
                            &mut session,
                            diarizer_pair.as_mut(),
                            utt,
                            &opts,
                            &transcribing_bg,
                            base_offset_ms,
                            &push,
                        );
                    }
                    if is_partial && !queue.has_pending_partial() {
                        partial_in_flight.store(false, Ordering::Release);
                    }
                }
            }
        });

        Self {
            meeting_id,
            stop_flag,
            events,
            sync_queue,
            levels,
            transcribing_ch,
        }
    }

    pub fn push_diarizer_sync(&self, cmd: DiarizerSync) {
        if let Ok(mut q) = self.sync_queue.lock() {
            q.push(cmd);
        }
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }

    pub fn drain_events(&self) -> Vec<TranscriptEvent> {
        let Ok(mut q) = self.events.lock() else {
            return Vec::new();
        };
        q.drain(..).collect()
    }

    pub fn levels(&self) -> (f32, f32) {
        self.levels.get()
    }

    /// Returns whichever channel currently has detected voice or an active transcription job.
    pub fn active_channel(&self) -> Option<SpeakerChannel> {
        match self.transcribing_ch.load(Ordering::Relaxed) {
            1 => Some(SpeakerChannel::Mic),
            2 => Some(SpeakerChannel::Desktop),
            _ => self.levels.speaking(),
        }
    }

    #[cfg(test)]
    pub fn new_for_test(meeting_id: i64) -> Self {
        Self {
            meeting_id,
            stop_flag: Arc::new(AtomicBool::new(false)),
            events: Arc::new(Mutex::new(VecDeque::new())),
            sync_queue: Arc::new(Mutex::new(Vec::new())),
            levels: Arc::new(AudioLevels::default()),
            transcribing_ch: Arc::new(AtomicU8::new(0)),
        }
    }

    #[cfg(test)]
    pub fn push_event_for_test(&self, ev: TranscriptEvent) {
        if let Ok(mut q) = self.events.lock() {
            q.push_back(ev);
        }
    }

    #[cfg(test)]
    pub fn set_level_for_test(&self, channel: SpeakerChannel, rms: f32) {
        self.levels.set(channel, rms);
    }

    #[cfg(test)]
    pub fn is_stopped_for_test(&self) -> bool {
        self.stop_flag.load(Ordering::Relaxed)
    }
}

impl Drop for RecordingSession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn transcribe_utterance(
    session: &mut Session,
    diarizer_pair: Option<&mut (SpeakerEmbedder, Option<SpeakerSegmenter>, MeetingDiarizer)>,
    utt: AudioUtterance,
    opts: &RunOptions,
    transcribing_ch: &AtomicU8,
    base_offset_ms: i64,
    push: &impl Fn(TranscriptEvent),
) {
    let ch_code = match utt.channel {
        SpeakerChannel::Mic => 1,
        SpeakerChannel::Desktop => 2,
    };

    // When PyAnnote Segmentation 3.0 is loaded on a finalized Desktop utterance, segment exact
    // single-speaker turns (even with 0 ms silence) and route overlapped frames cleanly to Others.
    if utt.is_final && utt.channel == SpeakerChannel::Desktop {
        if let Some((embedder, Some(segmenter), diarizer)) = diarizer_pair {
            let turns = segmenter.segment(&utt.samples);
            for turn in turns {
                let slice = &utt.samples[turn.start_sample..turn.end_sample];
                if slice.len() < 3_200 {
                    continue;
                }
                transcribing_ch.store(ch_code, Ordering::Relaxed);
                let res = session.run(slice, opts);
                transcribing_ch.store(0, Ordering::Relaxed);
                match res {
                    Ok(res) => {
                        let text = res.text.trim().to_string();
                        if text.is_empty() {
                            continue;
                        }
                        let offset_ms = (turn.start_sample as i64 * 1000) / (DIARIZE_SR as i64);
                        let start_ms = base_offset_ms + utt.start_ms + offset_ms;
                        // Skip WeSpeaker embedding on overlapped speech so blended voices never create phantom speakers.
                        let (speaker_id, speaker_label, speaker_color) = if turn.is_overlap {
                            (None, None, None)
                        } else if let Some(a) = diarizer.identify(embedder, slice, start_ms) {
                            if let Some(auto) = a.auto_created {
                                push(TranscriptEvent::AutoCreatedSpeaker {
                                    name: auto.name,
                                    color_idx: auto.color_idx,
                                    embeddings: auto.embeddings,
                                    sample_count: auto.sample_count,
                                    clips: auto.clips,
                                });
                            }
                            (a.speaker_id, Some(a.label), Some(a.color_idx))
                        } else {
                            (None, None, None)
                        };
                        push(TranscriptEvent::Segment {
                            channel: utt.channel,
                            speaker_id,
                            speaker_label,
                            speaker_color,
                            start_ms,
                            text,
                        });
                    }
                    Err(e) => {
                        eprintln!("[komma::transcribe] utterance error: {e}");
                    }
                }
            }
            return;
        }
    }

    transcribing_ch.store(ch_code, Ordering::Relaxed);
    let decode_samples = select_audio_for_decode(&utt);
    let res = session.run(decode_samples, opts);
    transcribing_ch.store(0, Ordering::Relaxed);
    match res {
        Ok(res) => {
            let text = res.text.trim().to_string();
            if !text.is_empty() {
                if utt.is_final {
                    let start_ms = base_offset_ms + utt.start_ms;
                    let (speaker_id, speaker_label, speaker_color) =
                        if utt.channel == SpeakerChannel::Desktop {
                            if let Some((embedder, _, diarizer)) = diarizer_pair {
                                if let Some(a) = diarizer.identify(embedder, &utt.samples, start_ms)
                                {
                                    if let Some(auto) = a.auto_created {
                                        push(TranscriptEvent::AutoCreatedSpeaker {
                                            name: auto.name,
                                            color_idx: auto.color_idx,
                                            embeddings: auto.embeddings,
                                            sample_count: auto.sample_count,
                                            clips: auto.clips,
                                        });
                                    }
                                    (a.speaker_id, Some(a.label), Some(a.color_idx))
                                } else {
                                    (None, None, None)
                                }
                            } else {
                                (None, None, None)
                            }
                        } else {
                            (None, None, None)
                        };
                    push(TranscriptEvent::Segment {
                        channel: utt.channel,
                        speaker_id,
                        speaker_label,
                        speaker_color,
                        start_ms,
                        text,
                    });
                } else {
                    push(TranscriptEvent::Partial {
                        channel: utt.channel,
                        text,
                    });
                }
            }
        }
        Err(e) => {
            eprintln!("[komma::transcribe] utterance error: {e}");
        }
    }
}

/// Ask Windows to immediately trim freed/unused pages from this process's working set
/// (called right after ONNX model load to shed protobuf scratch buffers, and right after
/// model drop on Stop so Task Manager immediately reflects <100 MB idle RAM).
#[cfg(target_os = "windows")]
pub fn trim_working_set() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn SetProcessWorkingSetSize(
            h_process: *mut std::ffi::c_void,
            dw_minimum_working_set_size: usize,
            dw_maximum_working_set_size: usize,
        ) -> i32;
    }
    unsafe {
        let proc = GetCurrentProcess();
        let _ = SetProcessWorkingSetSize(proc, usize::MAX, usize::MAX);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn trim_working_set() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_utt(channel: SpeakerChannel, start_ms: i64, len: usize, is_final: bool) -> AudioUtterance {
        AudioUtterance {
            channel,
            start_ms,
            samples: vec![0.1; len],
            is_final,
        }
    }

    #[test]
    fn coalesces_interleaved_mic_and_desktop_partials_to_latest_per_channel() {
        let mut q = UtteranceQueue::new();
        q.push(make_utt(SpeakerChannel::Mic, 100, 1000, false));
        q.push(make_utt(SpeakerChannel::Desktop, 200, 1500, false));
        q.push(make_utt(SpeakerChannel::Mic, 300, 2000, false));
        q.push(make_utt(SpeakerChannel::Desktop, 400, 2500, false));
        q.push(make_utt(SpeakerChannel::Mic, 500, 3000, false));

        // Only 2 partials should remain: latest Desktop (start_ms=400) and latest Mic (start_ms=500)
        let first = q.pop_next().expect("first partial");
        let second = q.pop_next().expect("second partial");
        assert!(q.pop_next().is_none(), "stale partials must be dropped");

        assert_eq!(first.channel, SpeakerChannel::Desktop);
        assert_eq!(first.start_ms, 400);
        assert_eq!(first.samples.len(), 2500);
        assert!(!first.is_final);

        assert_eq!(second.channel, SpeakerChannel::Mic);
        assert_eq!(second.start_ms, 500);
        assert_eq!(second.samples.len(), 3000);
        assert!(!second.is_final);
    }

    #[test]
    fn final_chunk_evicts_same_channel_partial_and_runs_before_other_channel_partial() {
        let mut q = UtteranceQueue::new();
        q.push(make_utt(SpeakerChannel::Mic, 100, 1000, false));
        q.push(make_utt(SpeakerChannel::Desktop, 200, 1500, false));
        // Final Mic chunk should evict Mic partial (start_ms=100) but keep Desktop partial (start_ms=200)
        q.push(make_utt(SpeakerChannel::Mic, 100, 4000, true));

        let first = q.pop_next().expect("final should pop first");
        assert!(first.is_final);
        assert_eq!(first.channel, SpeakerChannel::Mic);
        assert_eq!(first.samples.len(), 4000);

        let second = q.pop_next().expect("desktop partial should remain");
        assert!(!second.is_final);
        assert_eq!(second.channel, SpeakerChannel::Desktop);
        assert_eq!(second.start_ms, 200);

        assert!(q.pop_next().is_none(), "evicted mic partial must not run");
    }

    #[test]
    fn finals_preserve_arrival_order_and_preempt_post_final_partials() {
        let mut q = UtteranceQueue::new();
        q.push(make_utt(SpeakerChannel::Desktop, 100, 2000, true));
        // Multiple stale partials arriving after a final chunk
        q.push(make_utt(SpeakerChannel::Mic, 200, 1000, false));
        q.push(make_utt(SpeakerChannel::Mic, 250, 2000, false));
        q.push(make_utt(SpeakerChannel::Mic, 300, 3000, true));
        // New partial for a subsequent Mic utterance after Mic's final
        q.push(make_utt(SpeakerChannel::Mic, 400, 1200, false));
        q.push(make_utt(SpeakerChannel::Desktop, 500, 3500, true));

        // All 3 finals must dequeue first, in strict arrival order
        let f1 = q.pop_next().unwrap();
        assert!(f1.is_final && f1.channel == SpeakerChannel::Desktop && f1.start_ms == 100);
        let f2 = q.pop_next().unwrap();
        assert!(f2.is_final && f2.channel == SpeakerChannel::Mic && f2.start_ms == 300);
        let f3 = q.pop_next().unwrap();
        assert!(f3.is_final && f3.channel == SpeakerChannel::Desktop && f3.start_ms == 500);

        // Only the post-final Mic partial (start_ms=400) remains
        let p = q.pop_next().unwrap();
        assert!(!p.is_final && p.channel == SpeakerChannel::Mic && p.start_ms == 400);
        assert!(q.pop_next().is_none());
    }

    #[test]
    fn partial_in_flight_released_when_final_evicts_last_partial() {
        let (tx, rx) = mpsc::sync_channel::<AudioUtterance>(AUDIO_CHANNEL_CAPACITY);
        let partial_in_flight = AtomicBool::new(true);
        let mut q = UtteranceQueue::new();

        tx.try_send(make_utt(SpeakerChannel::Mic, 100, 1000, false))
            .unwrap();
        tx.try_send(make_utt(SpeakerChannel::Mic, 100, 4000, true))
            .unwrap();

        q.drain_channel_and_release_if_evicted(&rx, &partial_in_flight);

        assert!(
            !partial_in_flight.load(Ordering::Acquire),
            "evicting the only pending partial with a final must release partial_in_flight"
        );
        let utt = q.pop_next().expect("final utterance");
        assert!(utt.is_final);
        assert!(q.pop_next().is_none());
    }

    #[test]
    fn bounded_partial_decoding_is_linear_on_16s_speech_while_final_is_full() {
        let partial_interval = 35_200usize; // 2.2 s @ 16 kHz
        let full_16s = 16_000 * 16; // 256,000 samples

        let mut cumulative_partial_samples = 0usize;
        let mut baseline_quadratic_samples = 0usize;
        let mut prefix_len = partial_interval;
        let mut num_partials = 0usize;

        while prefix_len < full_16s {
            let utt = make_utt(SpeakerChannel::Mic, 0, prefix_len, false);
            let decoded = select_audio_for_decode(&utt);
            assert!(
                decoded.len() <= MAX_PARTIAL_WINDOW_SAMPLES,
                "each partial must be capped to MAX_PARTIAL_WINDOW_SAMPLES"
            );
            cumulative_partial_samples += decoded.len();
            baseline_quadratic_samples += prefix_len;
            num_partials += 1;
            prefix_len += partial_interval;
        }

        // Linear bound: at most num_partials * MAX_PARTIAL_WINDOW_SAMPLES (448,000),
        // strictly less than half of quadratic baseline (985,600).
        assert_eq!(num_partials, 7);
        assert!(cumulative_partial_samples <= num_partials * MAX_PARTIAL_WINDOW_SAMPLES);
        assert!(
            cumulative_partial_samples * 2 < baseline_quadratic_samples,
            "bounded partial samples ({cumulative_partial_samples}) should drop dramatically vs quadratic baseline ({baseline_quadratic_samples})"
        );

        // Final utterance must still pass the complete 16 s audio unchanged.
        let final_utt = make_utt(SpeakerChannel::Mic, 0, full_16s, true);
        assert_eq!(select_audio_for_decode(&final_utt).len(), full_16s);
    }
}
