//! Dual-channel local audio capture via `cpal`:
//! - Default input device (Microphone) -> `SpeakerChannel::Mic` ("Me")
//! - Default output device in WASAPI loopback mode -> `SpeakerChannel::Desktop` ("Others")
//!
//! Both streams are downmixed to mono, resampled to 16 kHz `f32` PCM, gated by a
//! lightweight energy + hangover VAD with pre-roll, and emitted as `AudioUtterance`
//! chunks to the transcription worker. Dropping `AudioCaptureHandle` immediately
//! stops both streams and flushes any in-progress utterance.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};

use crate::persist::SpeakerChannel;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// One speech utterance chunk ready for ASR (16 kHz mono `f32` PCM).
/// `is_final = false` is a live in-progress snapshot of the currently spoken bubble;
/// `is_final = true` commits the completed bubble.
pub struct AudioUtterance {
    pub channel: SpeakerChannel,
    pub start_ms: i64,
    pub samples: Vec<f32>,
    pub is_final: bool,
}

/// Lock-free real-time RMS audio levels (0.0..=1.0) & VAD activity for the live UI.
#[derive(Default)]
pub struct AudioLevels {
    mic_bits: AtomicU32,
    desktop_bits: AtomicU32,
    mic_speaking: AtomicBool,
    desktop_speaking: AtomicBool,
}

impl AudioLevels {
    pub fn set(&self, channel: SpeakerChannel, rms: f32) {
        let clamped = rms.clamp(0.0, 1.0);
        let slot = match channel {
            SpeakerChannel::Mic => &self.mic_bits,
            SpeakerChannel::Desktop => &self.desktop_bits,
        };
        let prev = f32::from_bits(slot.load(Ordering::Relaxed));
        // Snappy attack & responsive decay so the 3-bar waveform shows clear amplitude
        let smoothed = if clamped > prev {
            prev * 0.22 + clamped * 0.78
        } else {
            prev * 0.62 + clamped * 0.38
        };
        slot.store(smoothed.to_bits(), Ordering::Relaxed);
    }

    pub fn set_speaking(&self, channel: SpeakerChannel, speaking: bool) {
        match channel {
            SpeakerChannel::Mic => self.mic_speaking.store(speaking, Ordering::Relaxed),
            SpeakerChannel::Desktop => self.desktop_speaking.store(speaking, Ordering::Relaxed),
        }
    }

    pub fn speaking(&self) -> Option<SpeakerChannel> {
        if self.mic_speaking.load(Ordering::Relaxed) {
            Some(SpeakerChannel::Mic)
        } else if self.desktop_speaking.load(Ordering::Relaxed) {
            Some(SpeakerChannel::Desktop)
        } else {
            None
        }
    }

    pub fn get(&self) -> (f32, f32) {
        (
            f32::from_bits(self.mic_bits.load(Ordering::Relaxed)),
            f32::from_bits(self.desktop_bits.load(Ordering::Relaxed)),
        )
    }

    pub fn reset(&self) {
        self.mic_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
        self.desktop_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
        self.mic_speaking.store(false, Ordering::Relaxed);
        self.desktop_speaking.store(false, Ordering::Relaxed);
    }
}

/// Stateful mono linear resampler to 16 kHz + energy/hangover VAD segmenter.
struct ChannelProcessor {
    channel: SpeakerChannel,
    src_rate: f64,
    channels: usize,
    /// Fractional source sample position carried across callbacks.
    pos: f64,
    prev_sample: f32,
    has_prev: bool,

    // VAD state (all counts in 16 kHz samples)
    pre_roll: VecDeque<f32>,
    active_buf: Vec<f32>,
    in_speech: bool,
    silence_samples: usize,
    samples_since_partial: usize,
    utterance_start_ms: i64,
    session_start: Instant,

    rms_threshold: f32,
    hangover_samples: usize,
    max_utterance_samples: usize,
    tx: Sender<AudioUtterance>,
    levels: Arc<AudioLevels>,
}

const PRE_ROLL_SAMPLES: usize = 4_000; // 250 ms
const HANGOVER_SAMPLES: usize = 32_000; // 2.0 s silence ends utterance & starts a new bubble
const DIARIZE_DESKTOP_HANGOVER_SAMPLES: usize = 9_600; // 0.60 s silence splits fast-paced turns cleanly
const MIN_UTTERANCE_SAMPLES: usize = 6_400; // 400 ms minimum speech
const PARTIAL_INTERVAL_SAMPLES: usize = 35_200; // emit live partial snapshot every ~2.2 s (low CPU)
const MAX_UTTERANCE_SAMPLES: usize = 16_000 * 16; // 16 s max single bubble length
const DIARIZE_MAX_UTTERANCE_SAMPLES: usize = 16_000 * 6; // 6 s max bubble when diarizing (snappy speaker turns)

impl ChannelProcessor {
    fn new(
        channel: SpeakerChannel,
        src_rate: u32,
        channels: usize,
        session_start: Instant,
        hangover_samples: usize,
        max_utterance_samples: usize,
        tx: Sender<AudioUtterance>,
        levels: Arc<AudioLevels>,
    ) -> Self {
        let rms_threshold = match channel {
            SpeakerChannel::Mic => 0.012,
            SpeakerChannel::Desktop => 0.008,
        };
        Self {
            channel,
            src_rate: src_rate.max(8_000) as f64,
            channels: channels.max(1),
            pos: 0.0,
            prev_sample: 0.0,
            has_prev: false,
            pre_roll: VecDeque::with_capacity(PRE_ROLL_SAMPLES + 1024),
            active_buf: Vec::with_capacity(TARGET_SAMPLE_RATE as usize * 4),
            in_speech: false,
            silence_samples: 0,
            samples_since_partial: 0,
            utterance_start_ms: 0,
            session_start,
            rms_threshold,
            hangover_samples,
            max_utterance_samples,
            tx,
            levels,
        }
    }

    fn push_interleaved_f32(&mut self, data: &[f32]) {
        if data.is_empty() {
            return;
        }
        let ch = self.channels;
        let frames = data.len() / ch;
        if frames == 0 {
            return;
        }

        // 1. Downmix to mono
        let mut mono = Vec::with_capacity(frames);
        let inv_ch = 1.0 / ch as f32;
        for frame in data.chunks_exact(ch) {
            let mut sum = 0.0f32;
            for &s in frame {
                sum += s;
            }
            mono.push(sum * inv_ch);
        }

        // 2. Resample to 16 kHz mono
        let step = self.src_rate / TARGET_SAMPLE_RATE as f64;
        let mut out_16k = Vec::with_capacity(((frames as f64 / step) as usize) + 4);

        if (self.src_rate - TARGET_SAMPLE_RATE as f64).abs() < 1.0 {
            out_16k.extend_from_slice(&mono);
        } else {
            let mut p = self.pos;
            let len_f = mono.len() as f64;
            while p < len_f {
                let idx = p.floor() as isize;
                let frac = (p - p.floor()) as f32;
                let s0 = if idx < 0 {
                    if self.has_prev {
                        self.prev_sample
                    } else {
                        mono[0]
                    }
                } else {
                    mono[idx as usize]
                };
                let s1 = if (idx + 1) < mono.len() as isize {
                    mono[(idx + 1).max(0) as usize]
                } else {
                    s0
                };
                out_16k.push(s0 + (s1 - s0) * frac);
                p += step;
            }
            self.pos = p - len_f;
            if let Some(&last) = mono.last() {
                self.prev_sample = last;
                self.has_prev = true;
            }
        }

        if out_16k.is_empty() {
            return;
        }

        // 3. Compute chunk RMS for waveform + VAD
        let mut sq_sum = 0.0f32;
        for &s in &out_16k {
            sq_sum += s * s;
        }
        let rms = (sq_sum / out_16k.len() as f32).sqrt();
        // Perceptual boost so normal speech drives high, clearly visible waveform amplitude
        let visual = if rms < 0.004 {
            0.0
        } else {
            (rms * 18.0).min(1.0).powf(0.55)
        };
        self.levels.set(self.channel, visual);

        // 4. Energy + hangover VAD segmentation
        let is_voiced = rms >= self.rms_threshold;

        if !self.in_speech {
            if is_voiced {
                self.in_speech = true;
                self.levels.set_speaking(self.channel, true);
                self.silence_samples = 0;
                self.samples_since_partial = 0;
                let elapsed_ms = self.session_start.elapsed().as_millis() as i64;
                self.utterance_start_ms = (elapsed_ms - 250).max(0);
                self.active_buf.clear();
                self.active_buf.extend(self.pre_roll.drain(..));
                self.active_buf.extend_from_slice(&out_16k);
            } else {
                for &s in &out_16k {
                    if self.pre_roll.len() >= PRE_ROLL_SAMPLES {
                        self.pre_roll.pop_front();
                    }
                    self.pre_roll.push_back(s);
                }
            }
        } else {
            self.active_buf.extend_from_slice(&out_16k);
            self.samples_since_partial += out_16k.len();
            if is_voiced {
                self.silence_samples = 0;
            } else {
                self.silence_samples += out_16k.len();
            }

            if self.silence_samples >= self.hangover_samples
                || self.active_buf.len() >= self.max_utterance_samples
            {
                self.emit_active();
            } else if self.samples_since_partial >= PARTIAL_INTERVAL_SAMPLES
                && self.active_buf.len() >= MIN_UTTERANCE_SAMPLES
            {
                self.samples_since_partial = 0;
                let partial_samples =
                    crate::transcribe::bounded_partial_slice(&self.active_buf).to_vec();
                let _ = self.tx.send(AudioUtterance {
                    channel: self.channel,
                    start_ms: self.utterance_start_ms,
                    samples: partial_samples,
                    is_final: false,
                });
            }
        }
    }

    fn emit_active(&mut self) {
        if self.active_buf.len() >= MIN_UTTERANCE_SAMPLES {
            let samples = std::mem::take(&mut self.active_buf);
            let _ = self.tx.send(AudioUtterance {
                channel: self.channel,
                start_ms: self.utterance_start_ms,
                samples,
                is_final: true,
            });
        } else {
            self.active_buf.clear();
        }
        self.in_speech = false;
        self.silence_samples = 0;
        self.samples_since_partial = 0;
        self.levels.set_speaking(self.channel, false);
    }

    fn flush(&mut self) {
        if self.in_speech {
            self.emit_active();
        }
    }
}

/// Active dual-channel audio capture streams. Dropping stops capture and flushes
/// any in-progress speech utterances.
pub struct AudioCaptureHandle {
    _mic_stream: Option<Stream>,
    _desktop_stream: Option<Stream>,
    mic_proc: Option<Arc<Mutex<ChannelProcessor>>>,
    desktop_proc: Option<Arc<Mutex<ChannelProcessor>>>,
    levels: Arc<AudioLevels>,
}

/// Enumerate available input (microphone) and output (desktop loopback) device names.
pub fn list_audio_devices() -> (Vec<String>, Vec<String>) {
    let host = cpal::default_host();
    let mut inputs = Vec::new();
    if let Ok(devs) = host.input_devices() {
        for d in devs {
            if let Ok(desc) = d.description() {
                let name = desc.name().to_string();
                if !name.is_empty() && !inputs.contains(&name) {
                    inputs.push(name);
                }
            }
        }
    }
    let mut outputs = Vec::new();
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            if let Ok(desc) = d.description() {
                let name = desc.name().to_string();
                if !name.is_empty() && !outputs.contains(&name) {
                    outputs.push(name);
                }
            }
        }
    }
    (inputs, outputs)
}

impl AudioCaptureHandle {
    pub fn start(
        tx: Sender<AudioUtterance>,
        levels: Arc<AudioLevels>,
        preferred_input: Option<&str>,
        preferred_output: Option<&str>,
    ) -> Result<Self, String> {
        Self::start_with_diarize(tx, levels, preferred_input, preferred_output, false)
    }

    pub fn start_with_diarize(
        tx: Sender<AudioUtterance>,
        levels: Arc<AudioLevels>,
        preferred_input: Option<&str>,
        preferred_output: Option<&str>,
        desktop_diarize: bool,
    ) -> Result<Self, String> {
        let host = cpal::default_host();
        let session_start = Instant::now();

        let mut mic_stream = None;
        let mut mic_proc = None;
        let mut desktop_stream = None;
        let mut desktop_proc = None;
        let mut errors = Vec::new();

        // 1. Microphone stream -> SpeakerChannel::Mic ("Me")
        let input_dev = preferred_input
            .and_then(|wanted| {
                host.input_devices().ok().and_then(|mut devs| {
                    devs.find(|d| d.description().map(|desc| desc.name() == wanted).unwrap_or(false))
                })
            })
            .or_else(|| host.default_input_device());

        match input_dev {
            Some(dev) => match dev.default_input_config() {
                Ok(cfg) => {
                    let fmt = cfg.sample_format();
                    let rate = cfg.sample_rate();
                    let ch = cfg.channels() as usize;
                    let stream_cfg: StreamConfig = cfg.into();
                    let proc = Arc::new(Mutex::new(ChannelProcessor::new(
                        SpeakerChannel::Mic,
                        rate,
                        ch,
                        session_start,
                        HANGOVER_SAMPLES,
                        MAX_UTTERANCE_SAMPLES,
                        tx.clone(),
                        levels.clone(),
                    )));
                    match build_stream(&dev, stream_cfg, fmt, proc.clone()) {
                        Ok(s) => {
                            if let Err(e) = s.play() {
                                errors.push(format!("Mic play failed: {e}"));
                            } else {
                                mic_stream = Some(s);
                                mic_proc = Some(proc);
                            }
                        }
                        Err(e) => errors.push(format!("Mic stream failed: {e}")),
                    }
                }
                Err(e) => errors.push(format!("Mic config failed: {e}")),
            },
            None => errors.push("No default microphone found".to_string()),
        }

        // 2. System loopback stream -> SpeakerChannel::Desktop ("Others")
        // On Windows, building an input stream on the output device enables
        // WASAPI AUDCLNT_STREAMFLAGS_LOOPBACK automatically in CPAL.
        let output_dev = preferred_output
            .and_then(|wanted| {
                host.output_devices().ok().and_then(|mut devs| {
                    devs.find(|d| d.description().map(|desc| desc.name() == wanted).unwrap_or(false))
                })
            })
            .or_else(|| host.default_output_device());

        match output_dev {
            Some(dev) => match dev.default_output_config() {
                Ok(cfg) => {
                    let fmt = cfg.sample_format();
                    let rate = cfg.sample_rate();
                    let ch = cfg.channels() as usize;
                    let stream_cfg: StreamConfig = cfg.into();
                    let (desktop_hangover, desktop_max_utt) = if desktop_diarize {
                        (DIARIZE_DESKTOP_HANGOVER_SAMPLES, DIARIZE_MAX_UTTERANCE_SAMPLES)
                    } else {
                        (HANGOVER_SAMPLES, MAX_UTTERANCE_SAMPLES)
                    };
                    let proc = Arc::new(Mutex::new(ChannelProcessor::new(
                        SpeakerChannel::Desktop,
                        rate,
                        ch,
                        session_start,
                        desktop_hangover,
                        desktop_max_utt,
                        tx,
                        levels.clone(),
                    )));
                    match build_stream(&dev, stream_cfg, fmt, proc.clone()) {
                        Ok(s) => {
                            if let Err(e) = s.play() {
                                errors.push(format!("Desktop loopback play failed: {e}"));
                            } else {
                                desktop_stream = Some(s);
                                desktop_proc = Some(proc);
                            }
                        }
                        Err(e) => errors.push(format!("Desktop loopback stream failed: {e}")),
                    }
                }
                Err(e) => errors.push(format!("Desktop output config failed: {e}")),
            },
            None => errors.push("No default output device found".to_string()),
        }

        if mic_stream.is_none() && desktop_stream.is_none() {
            return Err(format!("Could not start audio capture: {}", errors.join("; ")));
        }

        Ok(Self {
            _mic_stream: mic_stream,
            _desktop_stream: desktop_stream,
            mic_proc,
            desktop_proc,
            levels,
        })
    }

    pub fn flush(&self) {
        if let Some(p) = &self.mic_proc {
            if let Ok(mut guard) = p.lock() {
                guard.flush();
            }
        }
        if let Some(p) = &self.desktop_proc {
            if let Ok(mut guard) = p.lock() {
                guard.flush();
            }
        }
    }
}

impl Drop for AudioCaptureHandle {
    fn drop(&mut self) {
        self.flush();
        self.levels.reset();
    }
}

fn build_stream(
    device: &cpal::Device,
    config: StreamConfig,
    format: SampleFormat,
    proc: Arc<Mutex<ChannelProcessor>>,
) -> Result<Stream, String> {
    let err_fn = |err| {
        eprintln!("[komma::audio] stream error: {err}");
    };
    let res = match format {
        SampleFormat::F32 => device.build_input_stream(
            config,
            move |data: &[f32], _| {
                if let Ok(mut p) = proc.lock() {
                    p.push_interleaved_f32(data);
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            config,
            move |data: &[i16], _| {
                let f32s: Vec<f32> = data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                if let Ok(mut p) = proc.lock() {
                    p.push_interleaved_f32(&f32s);
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            config,
            move |data: &[u16], _| {
                let f32s: Vec<f32> = data
                    .iter()
                    .map(|&s| (s as f32 - 32768.0) / 32768.0)
                    .collect();
                if let Ok(mut p) = proc.lock() {
                    p.push_interleaved_f32(&f32s);
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I32 => device.build_input_stream(
            config,
            move |data: &[i32], _| {
                let f32s: Vec<f32> = data.iter().map(|&s| s as f32 / i32::MAX as f32).collect();
                if let Ok(mut p) = proc.lock() {
                    p.push_interleaved_f32(&f32s);
                }
            },
            err_fn,
            None,
        ),
        _ => device.build_input_stream(
            config,
            move |data: &[f32], _| {
                if let Ok(mut p) = proc.lock() {
                    p.push_interleaved_f32(data);
                }
            },
            err_fn,
            None,
        ),
    };
    res.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;
    use std::sync::mpsc;

    #[test]
    fn channel_processor_bounds_partials_linearly_and_preserves_full_16s_final() {
        let (tx, rx) = mpsc::channel();
        let levels = Arc::new(AudioLevels::default());
        let mut proc = ChannelProcessor::new(
            SpeakerChannel::Mic,
            TARGET_SAMPLE_RATE,
            1,
            Instant::now(),
            HANGOVER_SAMPLES,
            MAX_UTTERANCE_SAMPLES,
            tx,
            levels,
        );

        // Feed 16 seconds of voiced 440 Hz tone in 100 ms chunks (1600 samples each).
        let chunk_len = 1_600usize;
        let total_samples = MAX_UTTERANCE_SAMPLES;
        let mut t = 0usize;
        while t < total_samples {
            let chunk: Vec<f32> = (0..chunk_len)
                .map(|i| 0.25 * (2.0 * PI * 440.0 * ((t + i) as f32) / 16_000.0).sin())
                .collect();
            proc.push_interleaved_f32(&chunk);
            t += chunk_len;
        }

        let mut partials = Vec::new();
        let mut finals = Vec::new();
        while let Ok(utt) = rx.try_recv() {
            if utt.is_final {
                finals.push(utt);
            } else {
                partials.push(utt);
            }
        }

        assert!(
            partials.len() >= 6,
            "expected multiple partial snapshots over 16 s, got {}",
            partials.len()
        );
        let cumulative_partial_samples: usize = partials.iter().map(|p| p.samples.len()).sum();
        for p in &partials {
            assert!(
                p.samples.len() <= crate::transcribe::MAX_PARTIAL_WINDOW_SAMPLES,
                "partial length {} exceeded MAX_PARTIAL_WINDOW_SAMPLES ({})",
                p.samples.len(),
                crate::transcribe::MAX_PARTIAL_WINDOW_SAMPLES
            );
        }
        assert!(
            cumulative_partial_samples
                <= partials.len() * crate::transcribe::MAX_PARTIAL_WINDOW_SAMPLES
        );
        // Quadratic baseline over 16 s is ~985,600 samples; bounded linear partials stay < 450,000.
        assert!(
            cumulative_partial_samples < 500_000,
            "cumulative partial samples ({cumulative_partial_samples}) should not grow quadratically"
        );

        assert_eq!(finals.len(), 1, "expected exactly one 16 s finalized utterance");
        assert_eq!(
            finals[0].samples.len(),
            MAX_UTTERANCE_SAMPLES,
            "finalized utterance must preserve the complete 16 s audio"
        );
    }
}
