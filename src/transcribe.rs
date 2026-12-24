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

use crate::audio::{AudioCaptureHandle, AudioLevels, AudioUtterance};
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
                            MeetingDiarizer::new(saved_speakers, restricted_speaker_ids),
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

            let (tx, rx) = mpsc::channel::<AudioUtterance>();
            let capture = match AudioCaptureHandle::start_with_diarize(
                tx,
                levels_bg,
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

            loop {
                drain_sync(&mut diarizer_pair);
                if stop_bg.load(Ordering::Relaxed) {
                    // Stop capture & flush any final speech chunk, then drain remaining final chunks
                    drop(capture);
                    while let Ok(utt) = rx.try_recv() {
                        drain_sync(&mut diarizer_pair);
                        if utt.is_final {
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
                    }
                    // Explicitly drop diarizer, session & model so VRAM and CPU RAM free immediately
                    drop(diarizer_pair);
                    drop(session);
                    drop(model);
                    trim_working_set();
                    push(TranscriptEvent::Stopped);
                    return;
                }

                match rx.recv_timeout(Duration::from_millis(80)) {
                    Ok(mut utt) => {
                        // If newer chunks are already queued, coalesce stale partials so live UI never lags
                        let mut pending: Vec<AudioUtterance> = Vec::new();
                        while let Ok(next) = rx.try_recv() {
                            if !utt.is_final && next.channel == utt.channel {
                                utt = next;
                            } else {
                                pending.push(next);
                            }
                        }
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
                        for p in pending {
                            drain_sync(&mut diarizer_pair);
                            if p.is_final || !stop_bg.load(Ordering::Relaxed) {
                                transcribe_utterance(
                                    &mut session,
                                    diarizer_pair.as_mut(),
                                    p,
                                    &opts,
                                    &transcribing_bg,
                                    base_offset_ms,
                                    &push,
                                );
                            }
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        drop(capture);
                        drop(diarizer_pair);
                        drop(session);
                        drop(model);
                        trim_working_set();
                        push(TranscriptEvent::Stopped);
                        return;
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
    let res = session.run(&utt.samples, opts);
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
