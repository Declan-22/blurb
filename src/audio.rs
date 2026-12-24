//! Dual-channel local audio capture via `cpal`:
//! - Default input device (Microphone) -> `SpeakerChannel::Mic` ("Me")
//! - Default output device in WASAPI loopback mode -> `SpeakerChannel::Desktop` ("Others")
//!
//! Both streams are downmixed to mono, resampled to 16 kHz `f32` PCM, gated by a
//! lightweight energy + hangover VAD with pre-roll, and emitted as `AudioUtterance`
//! chunks to the transcription worker. Dropping `AudioCaptureHandle` immediately
//! stops both streams and flushes any in-progress utterance.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::SyncSender;
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};

use crate::persist::SpeakerChannel;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
pub const AUDIO_CHANNEL_CAPACITY: usize = 32;

trait SampleToF32: Copy {
    fn to_f32(self) -> f32;
}

impl SampleToF32 for f32 {
    #[inline]
    fn to_f32(self) -> f32 {
        self
    }
}

impl SampleToF32 for i16 {
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32 / i16::MAX as f32
    }
}

impl SampleToF32 for u16 {
    #[inline]
    fn to_f32(self) -> f32 {
        (self as f32 - 32768.0) / 32768.0
    }
}

impl SampleToF32 for i32 {
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32 / i32::MAX as f32
    }
}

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

    // Reusable scratch buffers so steady-state callbacks perform zero heap allocations
    mono_buf: Vec<f32>,
    out_16k_buf: Vec<f32>,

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
    tx: SyncSender<AudioUtterance>,
    levels: Arc<AudioLevels>,
    partial_in_flight: Arc<AtomicBool>,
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
        tx: SyncSender<AudioUtterance>,
        levels: Arc<AudioLevels>,
        partial_in_flight: Arc<AtomicBool>,
    ) -> Self {
        let rms_threshold = match channel {
            SpeakerChannel::Mic => 0.012,
            SpeakerChannel::Desktop => 0.008,
        };
        let clamped_rate = src_rate.max(8_000);
        Self {
            channel,
            src_rate: clamped_rate as f64,
            channels: channels.max(1),
            pos: 0.0,
            prev_sample: 0.0,
            has_prev: false,
            mono_buf: Vec::with_capacity((clamped_rate as usize / 10).max(2048)),
            out_16k_buf: Vec::with_capacity((TARGET_SAMPLE_RATE as usize / 10).max(1024)),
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
            partial_in_flight,
        }
    }

    fn push_interleaved<T: SampleToF32>(&mut self, data: &[T]) {
        if data.is_empty() {
            return;
        }
        let ch = self.channels;
        let frames = data.len() / ch;
        if frames == 0 {
            return;
        }

        // 1. Convert & downmix directly into reusable mono scratch buffer
        self.mono_buf.clear();
        self.mono_buf.reserve(frames);
        let inv_ch = 1.0 / ch as f32;
        for frame in data.chunks_exact(ch) {
            let mut sum = 0.0f32;
            for &s in frame {
                sum += s.to_f32();
            }
            self.mono_buf.push(sum * inv_ch);
        }

        // 2. Resample to 16 kHz mono into reusable output scratch buffer
        let step = self.src_rate / TARGET_SAMPLE_RATE as f64;
        self.out_16k_buf.clear();
        self.out_16k_buf
            .reserve(((frames as f64 / step) as usize) + 4);

        if (self.src_rate - TARGET_SAMPLE_RATE as f64).abs() < 1.0 {
            self.out_16k_buf.extend_from_slice(&self.mono_buf);
        } else {
            let mut p = self.pos;
            let len_f = self.mono_buf.len() as f64;
            while p < len_f {
                let idx = p.floor() as isize;
                let frac = (p - p.floor()) as f32;
                let s0 = if idx < 0 {
                    if self.has_prev {
                        self.prev_sample
                    } else {
                        self.mono_buf[0]
                    }
                } else {
                    self.mono_buf[idx as usize]
                };
                let s1 = if (idx + 1) < self.mono_buf.len() as isize {
                    self.mono_buf[(idx + 1).max(0) as usize]
                } else {
                    s0
                };
                self.out_16k_buf.push(s0 + (s1 - s0) * frac);
                p += step;
            }
            self.pos = p - len_f;
            if let Some(&last) = self.mono_buf.last() {
                self.prev_sample = last;
                self.has_prev = true;
            }
        }

        if self.out_16k_buf.is_empty() {
            return;
        }

        // 3. Compute chunk RMS for waveform + VAD
        let mut sq_sum = 0.0f32;
        for &s in &self.out_16k_buf {
            sq_sum += s * s;
        }
        let rms = (sq_sum / self.out_16k_buf.len() as f32).sqrt();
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
                self.active_buf.extend_from_slice(&self.out_16k_buf);
            } else {
                for &s in &self.out_16k_buf {
                    if self.pre_roll.len() >= PRE_ROLL_SAMPLES {
                        self.pre_roll.pop_front();
                    }
                    self.pre_roll.push_back(s);
                }
            }
        } else {
            let chunk_len = self.out_16k_buf.len();
            self.active_buf.extend_from_slice(&self.out_16k_buf);
            self.samples_since_partial += chunk_len;
            if is_voiced {
                self.silence_samples = 0;
            } else {
                self.silence_samples += chunk_len;
            }

            if self.silence_samples >= self.hangover_samples
                || self.active_buf.len() >= self.max_utterance_samples
            {
                self.emit_active();
            } else if self.samples_since_partial >= PARTIAL_INTERVAL_SAMPLES
                && self.active_buf.len() >= MIN_UTTERANCE_SAMPLES
            {
                self.samples_since_partial = 0;
                if self
                    .partial_in_flight
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    let partial_samples =
                        crate::transcribe::bounded_partial_slice(&self.active_buf).to_vec();
                    if self
                        .tx
                        .try_send(AudioUtterance {
                            channel: self.channel,
                            start_ms: self.utterance_start_ms,
                            samples: partial_samples,
                            is_final: false,
                        })
                        .is_err()
                    {
                        self.partial_in_flight.store(false, Ordering::Release);
                    }
                }
            }
        }
    }

    fn emit_active(&mut self) {
        if self.active_buf.len() >= MIN_UTTERANCE_SAMPLES {
            let samples = self.active_buf.to_vec();
            self.active_buf.clear();
            let _ = self.tx.try_send(AudioUtterance {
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

/// Owns a `ChannelProcessor` directly inside a `cpal` callback closure and flushes
/// any in-progress utterance when the `Stream` is dropped.
struct CallbackGuard {
    proc: ChannelProcessor,
}

impl Drop for CallbackGuard {
    fn drop(&mut self) {
        self.proc.flush();
    }
}

/// Active dual-channel audio capture streams. Dropping stops capture and flushes
/// any in-progress speech utterances.
pub struct AudioCaptureHandle {
    mic_stream: Option<Stream>,
    desktop_stream: Option<Stream>,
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
        tx: SyncSender<AudioUtterance>,
        levels: Arc<AudioLevels>,
        preferred_input: Option<&str>,
        preferred_output: Option<&str>,
    ) -> Result<Self, String> {
        // Callers of `start` (e.g. voice enrollment) only consume finalized utterances,
        // so pre-setting `partial_in_flight` avoids redundant partial clones.
        Self::start_with_diarize(
            tx,
            levels,
            Arc::new(AtomicBool::new(true)),
            preferred_input,
            preferred_output,
            false,
        )
    }

    pub fn start_with_diarize(
        tx: SyncSender<AudioUtterance>,
        levels: Arc<AudioLevels>,
        partial_in_flight: Arc<AtomicBool>,
        preferred_input: Option<&str>,
        preferred_output: Option<&str>,
        desktop_diarize: bool,
    ) -> Result<Self, String> {
        let host = cpal::default_host();
        let session_start = Instant::now();

        let mut mic_stream = None;
        let mut desktop_stream = None;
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
                    let proc = ChannelProcessor::new(
                        SpeakerChannel::Mic,
                        rate,
                        ch,
                        session_start,
                        HANGOVER_SAMPLES,
                        MAX_UTTERANCE_SAMPLES,
                        tx.clone(),
                        levels.clone(),
                        partial_in_flight.clone(),
                    );
                    match build_stream(&dev, stream_cfg, fmt, proc) {
                        Ok(s) => {
                            if let Err(e) = s.play() {
                                errors.push(format!("Mic play failed: {e}"));
                            } else {
                                mic_stream = Some(s);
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
                    let proc = ChannelProcessor::new(
                        SpeakerChannel::Desktop,
                        rate,
                        ch,
                        session_start,
                        desktop_hangover,
                        desktop_max_utt,
                        tx,
                        levels.clone(),
                        partial_in_flight,
                    );
                    match build_stream(&dev, stream_cfg, fmt, proc) {
                        Ok(s) => {
                            if let Err(e) = s.play() {
                                errors.push(format!("Desktop loopback play failed: {e}"));
                            } else {
                                desktop_stream = Some(s);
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
            mic_stream,
            desktop_stream,
            levels,
        })
    }
}

impl Drop for AudioCaptureHandle {
    fn drop(&mut self) {
        // Stop and drop both streams first so each callback's CallbackGuard flushes
        // in-progress speech before callers drain final chunks or levels reset.
        drop(self.mic_stream.take());
        drop(self.desktop_stream.take());
        self.levels.reset();
    }
}

fn build_stream(
    device: &cpal::Device,
    config: StreamConfig,
    format: SampleFormat,
    proc: ChannelProcessor,
) -> Result<Stream, String> {
    let mut guard = CallbackGuard { proc };
    let err_fn = |err| {
        eprintln!("[komma::audio] stream error: {err}");
    };
    let res = match format {
        SampleFormat::F32 => device.build_input_stream(
            config,
            move |data: &[f32], _| guard.proc.push_interleaved(data),
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            config,
            move |data: &[i16], _| guard.proc.push_interleaved(data),
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            config,
            move |data: &[u16], _| guard.proc.push_interleaved(data),
            err_fn,
            None,
        ),
        SampleFormat::I32 => device.build_input_stream(
            config,
            move |data: &[i32], _| guard.proc.push_interleaved(data),
            err_fn,
            None,
        ),
        _ => device.build_input_stream(
            config,
            move |data: &[f32], _| guard.proc.push_interleaved(data),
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

    fn make_processor(
        src_rate: u32,
        channels: usize,
        hangover_samples: usize,
        channel_cap: usize,
    ) -> (
        ChannelProcessor,
        mpsc::Receiver<AudioUtterance>,
        Arc<AtomicBool>,
    ) {
        let (tx, rx) = mpsc::sync_channel::<AudioUtterance>(channel_cap);
        let levels = Arc::new(AudioLevels::default());
        let partial_in_flight = Arc::new(AtomicBool::new(false));
        let proc = ChannelProcessor::new(
            SpeakerChannel::Mic,
            src_rate,
            channels,
            Instant::now(),
            hangover_samples,
            MAX_UTTERANCE_SAMPLES,
            tx,
            levels,
            partial_in_flight.clone(),
        );
        (proc, rx, partial_in_flight)
    }

    #[test]
    fn test_downmix_stereo_and_integer_formats() {
        // Stereo 16 kHz: L = 0.5, R = 0.1 -> mono = 0.3
        let (mut p_f32, _, _) = make_processor(16_000, 2, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);
        let (mut p_i16, _, _) = make_processor(16_000, 2, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);
        let (mut p_u16, _, _) = make_processor(16_000, 2, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);
        let (mut p_i32, _, _) = make_processor(16_000, 2, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);

        let frames = 256usize;
        let f32_data: Vec<f32> = (0..frames).flat_map(|_| [0.5_f32, 0.1_f32]).collect();
        let i16_data: Vec<i16> = f32_data
            .iter()
            .map(|&s| (s * i16::MAX as f32).round() as i16)
            .collect();
        let u16_data: Vec<u16> = f32_data
            .iter()
            .map(|&s| (s * 32768.0 + 32768.0).round() as u16)
            .collect();
        let i32_data: Vec<i32> = f32_data
            .iter()
            .map(|&s| (s as f64 * i32::MAX as f64).round() as i32)
            .collect();

        p_f32.push_interleaved(&f32_data);
        p_i16.push_interleaved(&i16_data);
        p_u16.push_interleaved(&u16_data);
        p_i32.push_interleaved(&i32_data);

        for (name, p) in [
            ("f32", &p_f32),
            ("i16", &p_i16),
            ("u16", &p_u16),
            ("i32", &p_i32),
        ] {
            assert_eq!(p.mono_buf.len(), frames, "{name} mono_buf len");
            assert_eq!(p.out_16k_buf.len(), frames, "{name} out_16k_buf len");
            for &v in &p.out_16k_buf {
                assert!(
                    (v - 0.3).abs() < 1e-3,
                    "{name} expected ~0.3, got {v}"
                );
            }
        }
    }

    #[test]
    fn test_resample_48khz_to_16khz_continuity() {
        let (mut proc, _, _) = make_processor(48_000, 2, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);
        let mono_ptr = proc.mono_buf.as_ptr();
        let out_ptr = proc.out_16k_buf.as_ptr();

        // Feed 10 callbacks of 480 stereo frames (10 ms each at 48 kHz -> 160 samples at 16 kHz)
        let chunk: Vec<f32> = (0..480).flat_map(|_| [0.25_f32, 0.25_f32]).collect();
        let mut total_out = 0usize;
        for _ in 0..10 {
            proc.push_interleaved(&chunk);
            assert_eq!(proc.out_16k_buf.len(), 160);
            for &s in &proc.out_16k_buf {
                assert!((s - 0.25).abs() < 1e-5, "expected 0.25, got {s}");
            }
            total_out += proc.out_16k_buf.len();
        }
        assert_eq!(total_out, 1_600);
        // Scratch buffers must not reallocate in steady state
        assert_eq!(proc.mono_buf.as_ptr(), mono_ptr);
        assert_eq!(proc.out_16k_buf.as_ptr(), out_ptr);
    }

    #[test]
    fn test_active_buf_retains_capacity_after_emit_active() {
        let (mut proc, rx, _) = make_processor(16_000, 1, 1_600, AUDIO_CHANNEL_CAPACITY);
        let initial_cap = proc.active_buf.capacity();
        assert!(initial_cap >= TARGET_SAMPLE_RATE as usize * 4);

        // Push 0.5 s of voiced speech (8,000 samples >= MIN_UTTERANCE_SAMPLES)
        let voiced = vec![0.2_f32; 8_000];
        proc.push_interleaved(&voiced);
        assert!(proc.in_speech);

        // Push hangover silence (1,600 samples) to trigger emit_active
        let silence = vec![0.0_f32; 1_600];
        proc.push_interleaved(&silence);
        assert!(!proc.in_speech);
        assert!(proc.active_buf.is_empty());
        assert!(
            proc.active_buf.capacity() >= initial_cap,
            "active_buf capacity dropped from {} to {}",
            initial_cap,
            proc.active_buf.capacity()
        );

        let utt = rx.try_recv().expect("expected final utterance");
        assert!(utt.is_final);
        assert_eq!(utt.samples.len(), 9_600);
    }

    #[test]
    fn test_callback_guard_flushes_on_drop() {
        let (proc, rx, _) = make_processor(16_000, 1, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);
        let mut guard = CallbackGuard { proc };
        let voiced = vec![0.2_f32; MIN_UTTERANCE_SAMPLES];
        guard.proc.push_interleaved(&voiced);
        assert!(rx.try_recv().is_err(), "should not emit before hangover/drop");

        drop(guard);
        let utt = rx.try_recv().expect("expected flushed utterance on drop");
        assert!(utt.is_final);
        assert_eq!(utt.samples.len(), MIN_UTTERANCE_SAMPLES);
    }

    #[test]
    fn test_try_send_non_blocking_when_channel_full() {
        let (mut proc, rx, _) = make_processor(16_000, 1, 800, 2);
        let voiced = vec![0.2_f32; MIN_UTTERANCE_SAMPLES];
        let silence = vec![0.0_f32; 800];

        // Emit 5 utterances into a channel of capacity 2 without draining; must never block.
        for _ in 0..5 {
            proc.push_interleaved(&voiced);
            proc.push_interleaved(&silence);
        }

        let mut received = 0;
        while rx.try_recv().is_ok() {
            received += 1;
        }
        assert_eq!(received, 2);
    }

    #[test]
    fn test_partial_gated_by_atomic_flag() {
        let (mut proc, rx, partial_in_flight) =
            make_processor(16_000, 1, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);
        let chunk = vec![0.2_f32; PARTIAL_INTERVAL_SAMPLES];

        // First partial interval sets partial_in_flight and emits one partial
        proc.push_interleaved(&chunk);
        proc.push_interleaved(&chunk);
        assert!(partial_in_flight.load(Ordering::Acquire));
        let u1 = rx.try_recv().expect("expected first partial");
        assert!(!u1.is_final);
        assert!(rx.try_recv().is_err());

        // While partial_in_flight remains true, additional partial intervals must be skipped
        proc.push_interleaved(&chunk);
        assert!(
            rx.try_recv().is_err(),
            "should skip redundant partial while consumer is busy"
        );

        // Once consumer clears the flag, the next partial interval emits again
        partial_in_flight.store(false, Ordering::Release);
        proc.push_interleaved(&chunk);
        let u2 = rx.try_recv().expect("expected next partial after clear");
        assert!(!u2.is_final);
    }

    #[test]
    fn channel_processor_bounds_partials_linearly_and_preserves_full_16s_final() {
        let (mut proc, rx, partial_in_flight) =
            make_processor(TARGET_SAMPLE_RATE, 1, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);

        let mut partials = Vec::new();
        let mut finals = Vec::new();

        // Feed 16 seconds of voiced 440 Hz tone in 100 ms chunks (1600 samples each),
        // simulating the worker consuming each partial and clearing `partial_in_flight`.
        let chunk_len = 1_600usize;
        let total_samples = MAX_UTTERANCE_SAMPLES;
        let mut t = 0usize;
        while t < total_samples {
            let chunk: Vec<f32> = (0..chunk_len)
                .map(|i| 0.25 * (2.0 * PI * 440.0 * ((t + i) as f32) / 16_000.0).sin())
                .collect();
            proc.push_interleaved(&chunk);
            while let Ok(utt) = rx.try_recv() {
                if utt.is_final {
                    finals.push(utt);
                } else {
                    partial_in_flight.store(false, Ordering::Release);
                    partials.push(utt);
                }
            }
            t += chunk_len;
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

    #[test]
    fn bench_steady_state_callback_throughput() {
        let (mut proc, _rx, _) =
            make_processor(48_000, 2, HANGOVER_SAMPLES, AUDIO_CHANNEL_CAPACITY);

        // 480 stereo frames = 10 ms at 48 kHz (quiet signal for steady-state)
        let i16_buf: Vec<i16> = (0..960).map(|i| ((i % 7) as i16 - 3) * 10).collect();
        let f32_buf: Vec<f32> = i16_buf.iter().map(|&s| s.to_f32()).collect();

        // Warmup
        for _ in 0..1_000 {
            proc.push_interleaved(&i16_buf);
        }

        let mono_ptr = proc.mono_buf.as_ptr();
        let out_ptr = proc.out_16k_buf.as_ptr();

        let iters = 50_000usize;
        let t0 = Instant::now();
        for _ in 0..iters {
            proc.push_interleaved(&i16_buf);
        }
        let i16_elapsed = t0.elapsed();

        let t1 = Instant::now();
        for _ in 0..iters {
            proc.push_interleaved(&f32_buf);
        }
        let f32_elapsed = t1.elapsed();

        // Confirm zero scratch-buffer reallocations across 100,000 steady-state callbacks
        assert_eq!(proc.mono_buf.as_ptr(), mono_ptr);
        assert_eq!(proc.out_16k_buf.as_ptr(), out_ptr);

        println!(
            "[optimized] I16 48kHz stereo (480 frames): {} iters in {:?} ({:.1} ns/cb, {:.0} cb/s)",
            iters,
            i16_elapsed,
            i16_elapsed.as_nanos() as f64 / iters as f64,
            iters as f64 / i16_elapsed.as_secs_f64()
        );
        println!(
            "[optimized] F32 48kHz stereo (480 frames): {} iters in {:?} ({:.1} ns/cb, {:.0} cb/s)",
            iters,
            f32_elapsed,
            f32_elapsed.as_nanos() as f64 / iters as f64,
            iters as f64 / f32_elapsed.as_secs_f64()
        );
    }
}
