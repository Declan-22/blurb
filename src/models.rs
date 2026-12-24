//! Local model storage & background Hugging Face downloader.
//! Models live under `dirs::data_dir()/komma/models/<model_id>/` and are never
//! loaded into RAM until recording or enhancement starts.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const PARAKEET_V3_ID: &str = "parakeet-tdt-0.6b-v3";
pub const COHERE_NANO_Q8_ID: &str = "cohere-transcribe-2.0-nano-q8";
pub const COHERE_NANO_Q4_ID: &str = "cohere-transcribe-2.0-nano-q4";
pub const WESPEAKER_RESNET34_ID: &str = "wespeaker-resnet34-lm";
pub const KOMMA_JOT_0_6B_ID: &str = "komma-jot-0.6b-q4";
pub const KOMMA_BRIEF_1_7B_ID: &str = "komma-brief-1.7b-q8";
pub const QWEN3_0_6B_ID: &str = "qwen3-0.6b-q4";
pub const QWEN3_1_7B_ID: &str = "qwen3-1.7b-q4";
pub const QWEN3_4B_ID: &str = "qwen3-4b-q4";

pub const ALL_MODEL_IDS: &[&str] = &[
    PARAKEET_V3_ID,
    COHERE_NANO_Q8_ID,
    COHERE_NANO_Q4_ID,
    WESPEAKER_RESNET34_ID,
    KOMMA_JOT_0_6B_ID,
    KOMMA_BRIEF_1_7B_ID,
    QWEN3_0_6B_ID,
    QWEN3_1_7B_ID,
    QWEN3_4B_ID,
];

pub struct ModelFileSpec {
    pub filename: &'static str,
    pub url: &'static str,
    pub approx_bytes: u64,
}

const PARAKEET_V3_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "parakeet-tdt-0.6b-v3-Q8_0.gguf",
    url: "https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/main/parakeet-tdt-0.6b-v3-Q8_0.gguf",
    approx_bytes: 711_000_000,
}];

const COHERE_NANO_Q8_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "cohere-transcribe-2.0-nano-Q8_0.gguf",
    url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/main/cohere-transcribe-2.0-nano-Q8_0.gguf",
    approx_bytes: 504_000_000,
}];

const COHERE_NANO_Q4_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "cohere-transcribe-2.0-nano-OutlierSafe-Q4_K_M.gguf",
    url: "https://huggingface.co/Abdelkareem/cohere-transcribe-2.0-nano-gguf/resolve/main/cohere-transcribe-2.0-nano-OutlierSafe-Q4_K_M.gguf",
    approx_bytes: 367_000_000,
}];

const WESPEAKER_RESNET34_FILES: &[ModelFileSpec] = &[
    ModelFileSpec {
        filename: "voxceleb_resnet34_LM.onnx",
        url: "https://huggingface.co/Wespeaker/wespeaker-voxceleb-resnet34-LM/resolve/main/voxceleb_resnet34_LM.onnx",
        approx_bytes: 26_600_000,
    },
    ModelFileSpec {
        filename: "pyannote_segmentation_3_0.onnx",
        url: "https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/main/model.onnx",
        approx_bytes: 5_990_000,
    },
];

const QWEN3_0_6B_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "Qwen3-0.6B-Q4_K_M.gguf",
    url: "https://huggingface.co/unsloth/Qwen3-0.6B-GGUF/resolve/main/Qwen3-0.6B-Q4_K_M.gguf",
    approx_bytes: 397_000_000,
}];

const QWEN3_1_7B_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "Qwen3-1.7B-Q4_K_M.gguf",
    url: "https://huggingface.co/unsloth/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf",
    approx_bytes: 1_280_000_000,
}];

const QWEN3_4B_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "Qwen3-4B-Q4_K_M.gguf",
    url: "https://huggingface.co/unsloth/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf",
    approx_bytes: 2_500_000_000,
}];

pub fn is_asr_model_id(model_id: &str) -> bool {
    matches!(
        model_id,
        PARAKEET_V3_ID | COHERE_NANO_Q8_ID | COHERE_NANO_Q4_ID
    )
}

pub fn asr_display_name(model_id: &str) -> &'static str {
    match model_id {
        COHERE_NANO_Q8_ID => "Cohere Transcribe 2.0 Nano (Q8_0)",
        COHERE_NANO_Q4_ID => "Cohere Transcribe 2.0 Nano (Q4)",
        _ => "Parakeet TDT 0.6B v3",
    }
}

pub fn asr_short_name(model_id: &str) -> &'static str {
    match model_id {
        COHERE_NANO_Q8_ID => "Cohere Nano Q8",
        COHERE_NANO_Q4_ID => "Cohere Nano Q4",
        "moonshine-base" => "Moonshine Base",
        "whisper-base-en" => "Whisper base.en",
        _ => "Parakeet v3",
    }
}

pub fn files_for_model(model_id: &str) -> &'static [ModelFileSpec] {
    match model_id {
        PARAKEET_V3_ID => PARAKEET_V3_FILES,
        COHERE_NANO_Q8_ID => COHERE_NANO_Q8_FILES,
        COHERE_NANO_Q4_ID => COHERE_NANO_Q4_FILES,
        WESPEAKER_RESNET34_ID => WESPEAKER_RESNET34_FILES,
        QWEN3_0_6B_ID => QWEN3_0_6B_FILES,
        QWEN3_1_7B_ID => QWEN3_1_7B_FILES,
        QWEN3_4B_ID => QWEN3_4B_FILES,
        _ => &[],
    }
}

pub fn asr_gguf_path(model_id: &str) -> Option<PathBuf> {
    let spec = files_for_model(model_id).first()?;
    Some(model_dir(model_id).join(spec.filename))
}

pub fn diarize_onnx_path(model_id: &str) -> Option<PathBuf> {
    let spec = files_for_model(model_id).first()?;
    let path = model_dir(model_id).join(spec.filename);
    if fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false) {
        Some(path)
    } else {
        None
    }
}

pub fn diarize_segmentation_onnx_path(model_id: &str) -> Option<PathBuf> {
    let spec = files_for_model(model_id).get(1)?;
    let path = model_dir(model_id).join(spec.filename);
    if fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false) {
        Some(path)
    } else {
        None
    }
}

fn find_first_gguf_in_dir(dir: &std::path::Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter_map(|p| {
            let is_gguf = p
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("gguf"));
            if !is_gguf {
                return None;
            }
            let meta = fs::metadata(&p).ok()?;
            if meta.len() == 0 {
                return None;
            }
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            Some((modified, p))
        })
        .collect();
    // Pick the most recently modified GGUF so dropping a new fine-tune into the folder wins automatically
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates.into_iter().next().map(|(_, p)| p)
}

pub fn llm_gguf_path(model_id: &str) -> Option<PathBuf> {
    if let Some(spec) = files_for_model(model_id).first() {
        let exact = model_dir(model_id).join(spec.filename);
        if fs::metadata(&exact).map(|m| m.len() > 0).unwrap_or(false) {
            return Some(exact);
        }
    }
    find_first_gguf_in_dir(&model_dir(model_id))
}

pub fn models_root_dir() -> PathBuf {
    dirs::data_dir()
        .map(|d| d.join("komma").join("models"))
        .unwrap_or_else(|| PathBuf::from("models"))
}

/// Ensure the models root folder exists and open it in the OS file manager
/// (File Explorer on Windows, Finder on macOS, xdg-open on Linux).
pub fn open_models_folder() {
    let dir = models_root_dir();
    let _ = fs::create_dir_all(&dir);
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&dir).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
    }
}

pub fn model_dir(model_id: &str) -> PathBuf {
    let root = models_root_dir();
    let candidates: &[&str] = match model_id {
        KOMMA_JOT_0_6B_ID => &[
            "komma-jot-0.6b-q4",
            "komma-jot-0.6b",
            "komma-jot",
            "blurb-jot-0.6b-q4",
        ],
        KOMMA_BRIEF_1_7B_ID => &[
            "komma-brief-1.7b-q8",
            "komma-brief-1.7b-q4",
            "komma-brief-1.7b",
            "komma-brief-0.6b-q8",
            "komma-brief",
            "blurb-brief-0.6b-q8",
        ],
        _ => &[],
    };
    for name in candidates {
        let dir = root.join(name);
        if find_first_gguf_in_dir(&dir).is_some() {
            return dir;
        }
    }
    for name in candidates {
        let dir = root.join(name);
        if dir.exists() {
            return dir;
        }
    }
    root.join(model_id)
}

/// Remove all downloaded files for `model_id` from disk.
pub fn delete_model_files(model_id: &str) {
    let dir = model_dir(model_id);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
}

pub fn is_model_downloaded(model_id: &str) -> bool {
    let specs = files_for_model(model_id);
    let dir = model_dir(model_id);
    if specs.is_empty() {
        return matches!(model_id, KOMMA_JOT_0_6B_ID | KOMMA_BRIEF_1_7B_ID)
            && find_first_gguf_in_dir(&dir).is_some();
    }
    specs.iter().all(|f| {
        let path = dir.join(f.filename);
        fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false)
    })
}

/// Probe readiness for all known local models off the UI thread.
pub fn probe_all_models_readiness() -> HashMap<String, bool> {
    ALL_MODEL_IDS
        .iter()
        .map(|&id| (id.to_string(), is_model_downloaded(id)))
        .collect()
}

#[derive(Clone, Debug)]
pub struct DownloadProgress {
    pub model_id: String,
    pub current_file: String,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub done: bool,
    pub error: Option<String>,
}

impl DownloadProgress {
    pub fn fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.bytes_downloaded as f32 / self.total_bytes as f32).clamp(0.0, 1.0)
        }
    }
}

/// Spawns a background thread to download all missing files for `model_id` into
/// `model_dir(model_id)`. Writes each file to `<name>.part` first and renames
/// atomically on completion so partial downloads are never treated as valid.
pub fn spawn_model_download(model_id: &str) -> Arc<Mutex<DownloadProgress>> {
    let specs = files_for_model(model_id);
    let total_est: u64 = specs.iter().map(|f| f.approx_bytes).sum();
    let progress = Arc::new(Mutex::new(DownloadProgress {
        model_id: model_id.to_string(),
        current_file: String::new(),
        bytes_downloaded: 0,
        total_bytes: total_est,
        done: false,
        error: None,
    }));

    let progress_bg = progress.clone();
    let id_owned = model_id.to_string();

    std::thread::spawn(move || {
        let dir = model_dir(&id_owned);
        if let Err(e) = fs::create_dir_all(&dir) {
            if let Ok(mut p) = progress_bg.lock() {
                p.error = Some(format!("Failed to create model folder: {e}"));
                p.done = true;
            }
            return;
        }

        let specs = files_for_model(&id_owned);
        if specs.is_empty() {
            if let Ok(mut p) = progress_bg.lock() {
                p.error = Some(format!("No download manifest for '{id_owned}'"));
                p.done = true;
            }
            return;
        }

        let mut completed_bytes: u64 = 0;

        for spec in specs {
            let final_path = dir.join(spec.filename);
            if let Ok(meta) = fs::metadata(&final_path) {
                if meta.len() > 0 {
                    completed_bytes += meta.len();
                    if let Ok(mut p) = progress_bg.lock() {
                        p.bytes_downloaded = completed_bytes;
                    }
                    continue;
                }
            }

            if let Ok(mut p) = progress_bg.lock() {
                p.current_file = spec.filename.to_string();
            }

            let resp = match ureq::get(spec.url).call() {
                Ok(r) => r,
                Err(e) => {
                    if let Ok(mut p) = progress_bg.lock() {
                        p.error = Some(format!("Download failed ({}): {e}", spec.filename));
                        p.done = true;
                    }
                    return;
                }
            };

            let content_len = resp.body().content_length();
            if let Some(exact) = content_len {
                if let Ok(mut p) = progress_bg.lock() {
                    // Refine total estimate using the server's actual Content-Length
                    p.total_bytes = p
                        .total_bytes
                        .saturating_sub(spec.approx_bytes)
                        .saturating_add(exact);
                }
            }

            let part_path = dir.join(format!("{}.part", spec.filename));
            let mut file = match File::create(&part_path) {
                Ok(f) => f,
                Err(e) => {
                    if let Ok(mut p) = progress_bg.lock() {
                        p.error = Some(format!("Cannot write {}: {e}", spec.filename));
                        p.done = true;
                    }
                    return;
                }
            };

            let (_parts, body) = resp.into_parts();
            let mut reader = body.into_reader();
            let mut buf = [0u8; 64 * 1024];
            let mut file_bytes: u64 = 0;

            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Err(e) = file.write_all(&buf[..n]) {
                            let _ = fs::remove_file(&part_path);
                            if let Ok(mut p) = progress_bg.lock() {
                                p.error = Some(format!("Disk write error: {e}"));
                                p.done = true;
                            }
                            return;
                        }
                        file_bytes += n as u64;
                        if let Ok(mut p) = progress_bg.lock() {
                            p.bytes_downloaded = completed_bytes + file_bytes;
                        }
                    }
                    Err(e) => {
                        let _ = fs::remove_file(&part_path);
                        if let Ok(mut p) = progress_bg.lock() {
                            p.error = Some(format!("Network error ({}): {e}", spec.filename));
                            p.done = true;
                        }
                        return;
                    }
                }
            }

            let _ = file.flush();
            drop(file);

            if let Err(e) = fs::rename(&part_path, &final_path) {
                let _ = fs::remove_file(&part_path);
                if let Ok(mut p) = progress_bg.lock() {
                    p.error = Some(format!("Failed to finalize {}: {e}", spec.filename));
                    p.done = true;
                }
                return;
            }
            completed_bytes += file_bytes;
        }

        if let Ok(mut p) = progress_bg.lock() {
            p.bytes_downloaded = p.total_bytes.max(completed_bytes);
            p.done = true;
        }
    });

    progress
}
