//! Local model storage & background Hugging Face downloader.
//! Models live under `dirs::data_dir()/komma/models/<model_id>/` and are never
//! loaded into RAM until recording or enhancement starts.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

#[cfg(test)]
pub(crate) static TEST_ENV_LOCK: Mutex<()> = Mutex::new(());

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
    pub exact_bytes: Option<u64>,
    pub sha256: &'static str,
}

const PARAKEET_V3_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "parakeet-tdt-0.6b-v3-Q8_0.gguf",
    url: "https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/d8d8c32cb2017c57e5307767343e97870f8a7f53/parakeet-tdt-0.6b-v3-Q8_0.gguf",
    approx_bytes: 739_508_576,
    exact_bytes: Some(739_508_576),
    sha256: "5859f77944efcd8eafa23a6350731960b2b55b2203df51f319665c807d802cc7",
}];

const COHERE_NANO_Q8_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "cohere-transcribe-2.0-nano-Q8_0.gguf",
    url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/cohere-transcribe-2.0-nano-Q8_0.gguf",
    approx_bytes: 527_797_280,
    exact_bytes: Some(527_797_280),
    sha256: "2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89",
}];

const COHERE_NANO_Q4_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "cohere-transcribe-2.0-nano-OutlierSafe-Q4_K_M.gguf",
    url: "https://huggingface.co/Abdelkareem/cohere-transcribe-2.0-nano-gguf/resolve/3c3b327db29516ed46d7bf36366725b0c0ef8b98/cohere-transcribe-2.0-nano-OutlierSafe-Q4_K_M.gguf",
    approx_bytes: 367_242_272,
    exact_bytes: Some(367_242_272),
    sha256: "dd877114ab0f82269803ed934f97280a58b31fe7c45314d6e6c11413e3cf2d44",
}];

const WESPEAKER_RESNET34_FILES: &[ModelFileSpec] = &[
    ModelFileSpec {
        filename: "voxceleb_resnet34_LM.onnx",
        url: "https://huggingface.co/Wespeaker/wespeaker-voxceleb-resnet34-LM/resolve/f0c48c298fd835726c27956a5d617bad7115627e/voxceleb_resnet34_LM.onnx",
        approx_bytes: 26_530_309,
        exact_bytes: Some(26_530_309),
        sha256: "7bb2f06e9df17cdf1ef14ee8a15ab08ed28e8d0ef5054ee135741560df2ec068",
    },
    ModelFileSpec {
        filename: "pyannote_segmentation_3_0.onnx",
        url: "https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/9403a6902bb58e3d5ae8c7e77c3422de279db2e0/model.onnx",
        approx_bytes: 5_992_913,
        exact_bytes: Some(5_992_913),
        sha256: "220ad67ca923bef2fa91f2390c786097bf305bceb5e261d4af67b38e938e1079",
    },
];

const QWEN3_0_6B_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "Qwen3-0.6B-Q4_K_M.gguf",
    url: "https://huggingface.co/unsloth/Qwen3-0.6B-GGUF/resolve/50968a4468ef4233ed78cd7c3de230dd1d61a56b/Qwen3-0.6B-Q4_K_M.gguf",
    approx_bytes: 396_705_472,
    exact_bytes: Some(396_705_472),
    sha256: "ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a",
}];

const QWEN3_1_7B_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "Qwen3-1.7B-Q4_K_M.gguf",
    url: "https://huggingface.co/unsloth/Qwen3-1.7B-GGUF/resolve/d7f544eead698dbd1f15126ef60b45a1e1933222/Qwen3-1.7B-Q4_K_M.gguf",
    approx_bytes: 1_107_409_472,
    exact_bytes: Some(1_107_409_472),
    sha256: "b139949c5bd74937ad8ed8c8cf3d9ffb1e99c866c823204dc42c0d91fa181897",
}];

const QWEN3_4B_FILES: &[ModelFileSpec] = &[ModelFileSpec {
    filename: "Qwen3-4B-Q4_K_M.gguf",
    url: "https://huggingface.co/unsloth/Qwen3-4B-GGUF/resolve/22c9fc8a8c7700b76a1789366280a6a5a1ad1120/Qwen3-4B-Q4_K_M.gguf",
    approx_bytes: 2_497_281_312,
    exact_bytes: Some(2_497_281_312),
    sha256: "f6f851777709861056efcdad3af01da38b31223a3ba26e61a4f8bf3a2195813a",
}];

#[derive(Clone, Debug, PartialEq, Eq)]
struct VerifiedFileStamp {
    len: u64,
    modified: SystemTime,
    sha256: String,
}

fn verified_cache() -> &'static Mutex<HashMap<PathBuf, VerifiedFileStamp>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, VerifiedFileStamp>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Stream a file from disk and verify its SHA-256 digest matches `expected_hex`.
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> bool {
    if expected_hex.len() != 64 || !expected_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    let actual_hex = encode_hex_lower(&hasher.finalize());
    actual_hex.eq_ignore_ascii_case(expected_hex)
}

fn cache_verified_file(path: &Path, len: u64, modified: SystemTime, sha256: &str) {
    if let Ok(mut cache) = verified_cache().lock() {
        cache.insert(
            path.to_path_buf(),
            VerifiedFileStamp {
                len,
                modified,
                sha256: sha256.to_ascii_lowercase(),
            },
        );
    }
}

fn evict_verified_cache_entry(path: &Path) {
    if let Ok(mut cache) = verified_cache().lock() {
        cache.remove(path);
    }
}

fn evict_verified_cache_dir(dir: &Path) {
    if let Ok(mut cache) = verified_cache().lock() {
        cache.retain(|k, _| !k.starts_with(dir));
    }
}

/// Verify a file against its manifest `ModelFileSpec` using an in-memory
/// `(len, modified, sha256)` cache to avoid re-hashing multi-gigabyte models on
/// repeated readiness checks, while always rejecting missing, wrong-sized, or
/// modified/tampered files.
fn is_spec_verified(path: &Path, spec: &ModelFileSpec) -> bool {
    let meta = match fs::metadata(path) {
        Ok(m) if m.is_file() && m.len() > 0 => m,
        _ => {
            evict_verified_cache_entry(path);
            return false;
        }
    };
    let len = meta.len();
    if let Some(expected_len) = spec.exact_bytes {
        if len != expected_len {
            evict_verified_cache_entry(path);
            return false;
        }
    }
    let modified = match meta.modified() {
        Ok(t) => t,
        Err(_) => {
            evict_verified_cache_entry(path);
            return verify_file_sha256(path, spec.sha256);
        }
    };

    if let Ok(cache) = verified_cache().lock() {
        if let Some(stamp) = cache.get(path) {
            if stamp.len == len
                && stamp.modified == modified
                && stamp.sha256.eq_ignore_ascii_case(spec.sha256)
            {
                return true;
            }
        }
    }

    if verify_file_sha256(path, spec.sha256) {
        cache_verified_file(path, len, modified, spec.sha256);
        true
    } else {
        evict_verified_cache_entry(path);
        false
    }
}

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
    let path = model_dir(model_id).join(spec.filename);
    if is_spec_verified(&path, spec) {
        Some(path)
    } else {
        None
    }
}

pub fn diarize_onnx_path(model_id: &str) -> Option<PathBuf> {
    let spec = files_for_model(model_id).first()?;
    let path = model_dir(model_id).join(spec.filename);
    if is_spec_verified(&path, spec) {
        Some(path)
    } else {
        None
    }
}

pub fn diarize_segmentation_onnx_path(model_id: &str) -> Option<PathBuf> {
    let spec = files_for_model(model_id).get(1)?;
    let path = model_dir(model_id).join(spec.filename);
    if is_spec_verified(&path, spec) {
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
        return if is_spec_verified(&exact, spec) {
            Some(exact)
        } else {
            None
        };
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
    evict_verified_cache_dir(&dir);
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
    specs
        .iter()
        .all(|f| is_spec_verified(&dir.join(f.filename), f))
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

fn download_specs_into_dir(
    id_owned: &str,
    specs: &[ModelFileSpec],
    dir: &Path,
    progress_bg: &Arc<Mutex<DownloadProgress>>,
) {
    if let Err(e) = fs::create_dir_all(dir) {
        if let Ok(mut p) = progress_bg.lock() {
            p.error = Some(format!("Failed to create model folder: {e}"));
            p.done = true;
        }
        return;
    }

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
            let size_ok = meta.is_file()
                && meta.len() > 0
                && spec.exact_bytes.map_or(true, |expected| meta.len() == expected);
            if size_ok && verify_file_sha256(&final_path, spec.sha256) {
                if let Ok(modified) = meta.modified() {
                    cache_verified_file(&final_path, meta.len(), modified, spec.sha256);
                }
                completed_bytes += meta.len();
                if let Ok(mut p) = progress_bg.lock() {
                    p.bytes_downloaded = completed_bytes;
                }
                continue;
            }
            // Existing file is corrupted or tampered; remove it and re-download.
            evict_verified_cache_entry(&final_path);
            let _ = fs::remove_file(&final_path);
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
        let mut hasher = Sha256::new();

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
                    hasher.update(&buf[..n]);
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

        if let Err(e) = file.flush() {
            let _ = fs::remove_file(&part_path);
            if let Ok(mut p) = progress_bg.lock() {
                p.error = Some(format!("Disk flush error ({}): {e}", spec.filename));
                p.done = true;
            }
            return;
        }
        drop(file);

        if let Some(expected_cl) = content_len {
            if file_bytes != expected_cl {
                let _ = fs::remove_file(&part_path);
                if let Ok(mut p) = progress_bg.lock() {
                    p.error = Some(format!(
                        "Integrity check failed for {}: downloaded {} bytes, expected Content-Length {}",
                        spec.filename, file_bytes, expected_cl
                    ));
                    p.done = true;
                }
                return;
            }
        }

        if let Some(expected_bytes) = spec.exact_bytes {
            if file_bytes != expected_bytes {
                let _ = fs::remove_file(&part_path);
                if let Ok(mut p) = progress_bg.lock() {
                    p.error = Some(format!(
                        "Integrity check failed for {}: downloaded {} bytes, expected {} bytes",
                        spec.filename, file_bytes, expected_bytes
                    ));
                    p.done = true;
                }
                return;
            }
        }

        let actual_hex = encode_hex_lower(&hasher.finalize());
        if !actual_hex.eq_ignore_ascii_case(spec.sha256) {
            let _ = fs::remove_file(&part_path);
            if let Ok(mut p) = progress_bg.lock() {
                p.error = Some(format!(
                    "Integrity check failed for {}: SHA-256 mismatch (expected {}, got {})",
                    spec.filename, spec.sha256, actual_hex
                ));
                p.done = true;
            }
            return;
        }

        if let Err(e) = fs::rename(&part_path, &final_path) {
            let _ = fs::remove_file(&part_path);
            if let Ok(mut p) = progress_bg.lock() {
                p.error = Some(format!("Failed to finalize {}: {e}", spec.filename));
                p.done = true;
            }
            return;
        }
        if let Ok(meta) = fs::metadata(&final_path) {
            if let Ok(modified) = meta.modified() {
                cache_verified_file(&final_path, meta.len(), modified, spec.sha256);
            }
        }
        completed_bytes += file_bytes;
    }

    if let Ok(mut p) = progress_bg.lock() {
        p.bytes_downloaded = p.total_bytes.max(completed_bytes);
        p.done = true;
    }
}

/// Spawns a background thread to download all missing files for `model_id` into
/// `model_dir(model_id)`. Writes each file to `<name>.part` first, verifies its
/// byte length and SHA-256 digest, and renames atomically on completion so
/// partial or tampered downloads are never treated as valid.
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
        let specs = files_for_model(&id_owned);
        download_specs_into_dir(&id_owned, specs, &dir, &progress_bg);
    });

    progress
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    const MANIFEST_MODEL_IDS: &[&str] = &[
        PARAKEET_V3_ID,
        COHERE_NANO_Q8_ID,
        COHERE_NANO_Q4_ID,
        WESPEAKER_RESNET34_ID,
        QWEN3_0_6B_ID,
        QWEN3_1_7B_ID,
        QWEN3_4B_ID,
    ];

    fn with_temp_data_home<F: FnOnce(&Path)>(f: F) {
        let _guard = TEST_ENV_LOCK.lock().unwrap();
        let prev_xdg = std::env::var_os("XDG_DATA_HOME");
        let tmp_root = std::env::temp_dir().join(format!(
            "komma_models_test_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp_root).unwrap();
        // SAFETY: serialized by TEST_ENV_LOCK across all tests modifying XDG_DATA_HOME.
        unsafe {
            std::env::set_var("XDG_DATA_HOME", &tmp_root);
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&tmp_root)));
        unsafe {
            match prev_xdg {
                Some(v) => std::env::set_var("XDG_DATA_HOME", v),
                None => std::env::remove_var("XDG_DATA_HOME"),
            }
        }
        let _ = fs::remove_dir_all(&tmp_root);
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
    }

    fn spawn_single_response_server(
        body: Vec<u8>,
        advertised_content_length: Option<usize>,
    ) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    if line == "\r\n" || line == "\n" {
                        break;
                    }
                    line.clear();
                }
                let cl = advertised_content_length.unwrap_or(body.len());
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {cl}\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });
        (format!("http://{addr}/model.bin"), handle)
    }

    #[test]
    fn manifest_urls_are_pinned_and_digests_are_valid_hex() {
        let mut artifact_count = 0usize;
        for &id in MANIFEST_MODEL_IDS {
            let specs = files_for_model(id);
            assert!(!specs.is_empty(), "expected manifest specs for {id}");
            for spec in specs {
                artifact_count += 1;
                assert!(
                    !spec.url.contains("/resolve/main/"),
                    "mutable branch URL found for {}: {}",
                    spec.filename,
                    spec.url
                );
                let after_resolve = spec
                    .url
                    .split("/resolve/")
                    .nth(1)
                    .expect("expected /resolve/<sha>/ segment");
                let commit_sha = after_resolve.split('/').next().unwrap();
                assert_eq!(
                    commit_sha.len(),
                    40,
                    "expected 40-char commit SHA in {}",
                    spec.url
                );
                assert!(
                    commit_sha
                        .bytes()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                    "expected lowercase hex commit SHA in {}",
                    spec.url
                );
                assert_eq!(
                    spec.sha256.len(),
                    64,
                    "expected 64-char sha256 for {}",
                    spec.filename
                );
                assert!(
                    spec.sha256
                        .bytes()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                    "expected lowercase hex sha256 for {}",
                    spec.filename
                );
                assert!(
                    spec.exact_bytes.is_some_and(|n| n > 0),
                    "expected positive exact_bytes for {}",
                    spec.filename
                );
            }
        }
        assert_eq!(artifact_count, 8);
    }

    #[test]
    fn verify_file_sha256_accepts_valid_and_rejects_tampered() {
        with_temp_data_home(|root| {
            let valid_path = root.join("valid.bin");
            let payload = b"verified-model-payload";
            fs::write(&valid_path, payload).unwrap();
            let expected = encode_hex_lower(&Sha256::digest(payload));
            assert!(verify_file_sha256(&valid_path, &expected));

            let tampered_path = root.join("tampered.bin");
            fs::write(&tampered_path, b"INERT_TAMPERED_MODEL").unwrap();
            assert!(!verify_file_sha256(&tampered_path, &expected));
            assert!(!verify_file_sha256(&root.join("missing.bin"), &expected));
        });
    }

    #[test]
    fn tampered_manifest_models_are_rejected_while_local_gguf_preserved() {
        with_temp_data_home(|_| {
            // Tampered 20-byte Qwen3 GGUF must be rejected by both readiness and path resolution.
            let qwen_dir = model_dir(QWEN3_0_6B_ID);
            fs::create_dir_all(&qwen_dir).unwrap();
            fs::write(qwen_dir.join("Qwen3-0.6B-Q4_K_M.gguf"), b"INERT_TAMPERED_MODEL").unwrap();
            assert!(!is_model_downloaded(QWEN3_0_6B_ID));
            assert!(llm_gguf_path(QWEN3_0_6B_ID).is_none());

            // Tampered ASR and diarization artifacts must also be rejected.
            let parakeet_dir = model_dir(PARAKEET_V3_ID);
            fs::create_dir_all(&parakeet_dir).unwrap();
            fs::write(
                parakeet_dir.join(files_for_model(PARAKEET_V3_ID)[0].filename),
                b"INERT_TAMPERED_MODEL",
            )
            .unwrap();
            assert!(!is_model_downloaded(PARAKEET_V3_ID));
            assert!(asr_gguf_path(PARAKEET_V3_ID).is_none());

            let diarize_dir = model_dir(WESPEAKER_RESNET34_ID);
            fs::create_dir_all(&diarize_dir).unwrap();
            for spec in files_for_model(WESPEAKER_RESNET34_ID) {
                fs::write(diarize_dir.join(spec.filename), b"INERT_TAMPERED_MODEL").unwrap();
            }
            assert!(!is_model_downloaded(WESPEAKER_RESNET34_ID));
            assert!(diarize_onnx_path(WESPEAKER_RESNET34_ID).is_none());
            assert!(diarize_segmentation_onnx_path(WESPEAKER_RESNET34_ID).is_none());

            // Local user-supplied GGUF support for KOMMA_JOT_0_6B_ID and KOMMA_BRIEF_1_7B_ID remains intact.
            for local_id in [KOMMA_JOT_0_6B_ID, KOMMA_BRIEF_1_7B_ID] {
                let dir = model_dir(local_id);
                fs::create_dir_all(&dir).unwrap();
                let local_gguf = dir.join("user-custom.gguf");
                fs::write(&local_gguf, b"local-user-gguf").unwrap();
                assert!(is_model_downloaded(local_id));
                assert_eq!(llm_gguf_path(local_id), Some(local_gguf));
            }
        });
    }

    #[test]
    fn download_verifies_sha256_and_replaces_tampered_existing_files() {
        with_temp_data_home(|root| {
            let valid_body = b"authentic-model-weights-0123456789".to_vec();
            let valid_sha = encode_hex_lower(&Sha256::digest(&valid_body));
            let valid_sha_static: &'static str = Box::leak(valid_sha.into_boxed_str());

            // 1. Tampered payload from server is rejected, .part deleted, final_path absent.
            let (bad_url, bad_srv) =
                spawn_single_response_server(b"INERT_TAMPERED_MODEL".to_vec(), None);
            let bad_url_static: &'static str = Box::leak(bad_url.into_boxed_str());
            let dir_bad = root.join("dl_bad");
            let spec_bad = [ModelFileSpec {
                filename: "test.gguf",
                url: bad_url_static,
                approx_bytes: valid_body.len() as u64,
                exact_bytes: Some(valid_body.len() as u64),
                sha256: valid_sha_static,
            }];
            let progress_bad = Arc::new(Mutex::new(DownloadProgress {
                model_id: "test".into(),
                current_file: String::new(),
                bytes_downloaded: 0,
                total_bytes: valid_body.len() as u64,
                done: false,
                error: None,
            }));
            download_specs_into_dir("test", &spec_bad, &dir_bad, &progress_bad);
            bad_srv.join().unwrap();
            let p_bad = progress_bad.lock().unwrap();
            assert!(p_bad.done);
            assert!(p_bad.error.is_some(), "expected integrity error on bad download");
            assert!(!dir_bad.join("test.gguf").exists());
            assert!(!dir_bad.join("test.gguf.part").exists());

            // 2. Same-length wrong-digest payload from server is rejected by SHA-256 check.
            let mut flipped = valid_body.clone();
            flipped[0] ^= 0xff;
            let (flip_url, flip_srv) = spawn_single_response_server(flipped, None);
            let flip_url_static: &'static str = Box::leak(flip_url.into_boxed_str());
            let dir_flip = root.join("dl_flip");
            let spec_flip = [ModelFileSpec {
                filename: "test.gguf",
                url: flip_url_static,
                approx_bytes: valid_body.len() as u64,
                exact_bytes: Some(valid_body.len() as u64),
                sha256: valid_sha_static,
            }];
            let progress_flip = Arc::new(Mutex::new(DownloadProgress {
                model_id: "test".into(),
                current_file: String::new(),
                bytes_downloaded: 0,
                total_bytes: valid_body.len() as u64,
                done: false,
                error: None,
            }));
            download_specs_into_dir("test", &spec_flip, &dir_flip, &progress_flip);
            flip_srv.join().unwrap();
            let p_flip = progress_flip.lock().unwrap();
            assert!(p_flip.done);
            assert!(
                p_flip
                    .error
                    .as_deref()
                    .is_some_and(|e| e.contains("SHA-256 mismatch")),
                "expected SHA-256 mismatch error, got {:?}",
                p_flip.error
            );
            assert!(!dir_flip.join("test.gguf").exists());
            assert!(!dir_flip.join("test.gguf.part").exists());

            // 3. Pre-existing 20-byte tampered file is NOT skipped; it is deleted and replaced with valid download.
            let (ok_url, ok_srv) = spawn_single_response_server(valid_body.clone(), None);
            let ok_url_static: &'static str = Box::leak(ok_url.into_boxed_str());
            let dir_ok = root.join("dl_ok");
            fs::create_dir_all(&dir_ok).unwrap();
            let final_path = dir_ok.join("test.gguf");
            fs::write(&final_path, b"INERT_TAMPERED_MODEL").unwrap();
            let spec_ok = [ModelFileSpec {
                filename: "test.gguf",
                url: ok_url_static,
                approx_bytes: valid_body.len() as u64,
                exact_bytes: Some(valid_body.len() as u64),
                sha256: valid_sha_static,
            }];
            let progress_ok = Arc::new(Mutex::new(DownloadProgress {
                model_id: "test".into(),
                current_file: String::new(),
                bytes_downloaded: 0,
                total_bytes: valid_body.len() as u64,
                done: false,
                error: None,
            }));
            download_specs_into_dir("test", &spec_ok, &dir_ok, &progress_ok);
            ok_srv.join().unwrap();
            let p_ok = progress_ok.lock().unwrap();
            assert!(p_ok.done);
            assert!(p_ok.error.is_none(), "unexpected error: {:?}", p_ok.error);
            assert_eq!(fs::read(&final_path).unwrap(), valid_body);
            assert!(is_spec_verified(&final_path, &spec_ok[0]));
        });
    }
}
