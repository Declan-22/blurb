//! On-demand local transcription worker backed by `transcribe-rs`
//! (NVIDIA Parakeet TDT 0.6B v3 INT8 ONNX with DirectML / CoreML).
//!
//! Memory lifecycle:
//! - Model is NOT loaded at app startup (idle RAM stays <100 MB).
//! - Calling `RecordingSession::start(...)` loads Parakeet + starts dual-channel audio capture.
//! - Calling `stop()` (or dropping `RecordingSession`) stops audio capture, drains the final
//!   utterance, and explicitly drops `ParakeetModel` so RSS returns immediately to <100 MB.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use transcribe_rs::onnx::Quantization;
use transcribe_rs::onnx::parakeet::ParakeetModel;
use transcribe_rs::{SpeechModel, TranscribeOptions};

use crate::audio::{AudioCaptureHandle, AudioLevels, AudioUtterance};
use crate::persist::SpeakerChannel;

#[derive(Clone, Debug)]
pub enum TranscriptEvent {
    Status(String),
    Ready,
    Segment {
        channel: SpeakerChannel,
        start_ms: i64,
        text: String,
    },
    Error(String),
    Stopped,
}

pub struct RecordingSession {
    pub meeting_id: i64,
    stop_flag: Arc<AtomicBool>,
    events: Arc<Mutex<VecDeque<TranscriptEvent>>>,
    levels: Arc<AudioLevels>,
}

impl RecordingSession {
    pub fn start(
        meeting_id: i64,
        model_dir: PathBuf,
        input_device: Option<String>,
        output_device: Option<String>,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let events = Arc::new(Mutex::new(VecDeque::new()));
        let levels = Arc::new(AudioLevels::default());

        let stop_bg = stop_flag.clone();
        let events_bg = events.clone();
        let levels_bg = levels.clone();

        std::thread::spawn(move || {
            let push = |ev: TranscriptEvent| {
                if let Ok(mut q) = events_bg.lock() {
                    q.push_back(ev);
                }
            };

            push(TranscriptEvent::Status(
                "Loading Parakeet TDT 0.6B v3...".to_string(),
            ));

            let mut model = match ParakeetModel::load(&model_dir, &Quantization::Int8) {
                Ok(m) => m,
                Err(e) => {
                    push(TranscriptEvent::Error(format!(
                        "Failed to load Parakeet model: {e}"
                    )));
                    push(TranscriptEvent::Stopped);
                    return;
                }
            };
            // Reclaim ONNX Runtime's temporary model-unpacking scratch pages immediately.
            trim_working_set();

            if stop_bg.load(Ordering::Relaxed) {
                drop(model);
                trim_working_set();
                push(TranscriptEvent::Stopped);
                return;
            }

            let (tx, rx) = mpsc::channel::<AudioUtterance>();
            let capture = match AudioCaptureHandle::start(
                tx,
                levels_bg,
                input_device.as_deref(),
                output_device.as_deref(),
            ) {
                Ok(c) => c,
                Err(e) => {
                    drop(model);
                    trim_working_set();
                    push(TranscriptEvent::Error(e));
                    push(TranscriptEvent::Stopped);
                    return;
                }
            };

            push(TranscriptEvent::Ready);

            let opts = TranscribeOptions::default();

            loop {
                if stop_bg.load(Ordering::Relaxed) {
                    // Stop capture & flush any final speech chunk, then drain remaining queue
                    drop(capture);
                    while let Ok(utt) = rx.try_recv() {
                        transcribe_utterance(&mut model, utt, &opts, &push);
                    }
                    // Explicitly drop the model and trim freed heap pages immediately
                    drop(model);
                    trim_working_set();
                    push(TranscriptEvent::Stopped);
                    return;
                }

                match rx.recv_timeout(Duration::from_millis(80)) {
                    Ok(utt) => {
                        transcribe_utterance(&mut model, utt, &opts, &push);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        drop(capture);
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
            levels,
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
}

impl Drop for RecordingSession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn transcribe_utterance(
    model: &mut ParakeetModel,
    utt: AudioUtterance,
    opts: &TranscribeOptions,
    push: &impl Fn(TranscriptEvent),
) {
    match model.transcribe(&utt.samples, opts) {
        Ok(res) => {
            let text = res.text.trim().to_string();
            if !text.is_empty() {
                push(TranscriptEvent::Segment {
                    channel: utt.channel,
                    start_ms: utt.start_ms,
                    text,
                });
            }
        }
        Err(e) => {
            eprintln!("[blurb::transcribe] utterance error: {e}");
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
