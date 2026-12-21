//! Standalone isolated LLM worker (`komma-llm`) backed by `llama-cpp-2` (Vulkan / Metal).
//! Runs in its own short-lived process so its `ggml` symbols never collide with `transcribe-cpp`
//! and 100% of GPU VRAM + CPU RAM is reclaimed by the OS the instant generation finishes.
//!
//! Protocol:
//! - Arg 1: path to GGUF model file
//! - Stdin: `prefix\0transcript_body\0suffix` (UTF-8)
//! - Stdout: raw streamed UTF-8 generated text (flushed per token)
//! - Stderr: `@@STATUS:<msg>` and `@@ERROR:<msg>` control lines

use std::io::{self, Read, Write};
use std::num::NonZeroU32;
use std::path::PathBuf;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;

fn emit_status(msg: &str) {
    let _ = writeln!(io::stderr(), "@@STATUS:{msg}");
    let _ = io::stderr().flush();
}

fn emit_error(msg: &str) {
    let _ = writeln!(io::stderr(), "@@ERROR:{msg}");
    let _ = io::stderr().flush();
}

fn main() {
    let Some(model_arg) = std::env::args_os().nth(1) else {
        emit_error("Missing model path argument");
        std::process::exit(1);
    };
    let model_path = PathBuf::from(model_arg);

    let mut stdin_buf = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut stdin_buf) {
        emit_error(&format!("Failed to read prompt from stdin: {e}"));
        std::process::exit(1);
    }
    let mut parts = stdin_buf.splitn(3, '\0');
    let prefix = parts.next().unwrap_or("");
    let body = parts.next().unwrap_or("");
    let suffix = parts.next().unwrap_or("");

    let backend = match LlamaBackend::init() {
        Ok(b) => b,
        Err(e) => {
            emit_error(&format!("llama backend init failed: {e}"));
            std::process::exit(1);
        }
    };

    emit_status("Loading local model…");

    // Offload all layers to Vulkan GPU on Windows (or Metal on macOS), falling back to CPU.
    let gpu_params = LlamaModelParams::default().with_n_gpu_layers(99);
    let model = match LlamaModel::load_from_file(&backend, &model_path, &gpu_params) {
        Ok(m) => m,
        Err(gpu_err) => {
            eprintln!("[komma-llm] GPU load failed ({gpu_err}), falling back to CPU");
            emit_status("Loading model on CPU…");
            let cpu_params = LlamaModelParams::default().with_n_gpu_layers(0);
            match LlamaModel::load_from_file(&backend, &model_path, &cpu_params) {
                Ok(m) => m,
                Err(e) => {
                    emit_error(&format!("Failed to load LLM: {e}"));
                    std::process::exit(1);
                }
            }
        }
    };

    emit_status("Preparing notes & transcript…");

    let vocab = model.vocab();
    let max_ctx: u32 = 8192;
    let max_prompt_tokens = (max_ctx as usize).saturating_sub(1400).max(1024);

    let mut prefix_toks = vocab.tokenize(prefix.as_bytes(), false, true);
    let suffix_toks = vocab.tokenize(suffix.as_bytes(), false, true);
    let mut body_toks = vocab.tokenize(body.as_bytes(), false, true);
    let budget_for_body = max_prompt_tokens.saturating_sub(prefix_toks.len() + suffix_toks.len());
    if body_toks.len() > budget_for_body {
        body_toks.truncate(budget_for_body);
    }
    prefix_toks.extend(body_toks);
    prefix_toks.extend(suffix_toks);
    let tokens = prefix_toks;

    // Size KV cache dynamically to the actual prompt length so short notes stay ~150-200 MB RAM
    let needed_ctx = ((tokens.len() + 1400) as u32).clamp(2048, max_ctx);
    let n_ctx = needed_ctx.div_ceil(256) * 256;
    let n_batch: u32 = 256;
    let ctx_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(n_ctx))
        .with_n_batch(n_batch);
    let mut ctx = match model.new_context(&backend, ctx_params) {
        Ok(c) => c,
        Err(e) => {
            emit_error(&format!("Failed to create LLM context: {e}"));
            std::process::exit(1);
        }
    };
    // Shed temporary Vulkan shader-compile & GGUF mmap staging pages right after GPU upload
    trim_working_set();

    emit_status("Reading transcript · 0%");

    let mut batch = LlamaBatch::new(n_batch as usize, 1);
    let total_prompt = tokens.len();
    let mut offset = 0usize;
    let mut last_pct = 0usize;
    while offset < total_prompt {
        let end = (offset + n_batch as usize).min(total_prompt);
        batch.clear();
        for (i, &tok) in tokens[offset..end].iter().enumerate() {
            let pos = (offset + i) as i32;
            let is_last = (offset + i + 1) == total_prompt;
            if let Err(e) = batch.add(tok, pos, &[0], is_last) {
                emit_error(&format!("Batch add failed: {e}"));
                std::process::exit(1);
            }
        }
        if let Err(e) = ctx.decode(&mut batch) {
            emit_error(&format!("Prompt decode failed: {e}"));
            std::process::exit(1);
        }
        offset = end;
        let pct = ((offset * 100) / total_prompt.max(1)).min(100);
        if pct >= last_pct + 4 || offset == total_prompt {
            last_pct = pct;
            emit_status(&format!("Reading transcript · {pct}%"));
        }
    }
    // Shed prompt-prefill scratch buffers from Windows Working Set before token streaming
    trim_working_set();

    emit_status("Drafting enhanced notes…");

    let mut sampler = LlamaSampler::chain_simple([
        LlamaSampler::penalties(vocab.n_tokens(), 256, 1.15, 0.1, 0.1),
        LlamaSampler::temp(0.3),
        LlamaSampler::top_p(0.9, 1),
        LlamaSampler::dist(42),
    ]);

    let mut stdout = io::stdout();

    let mut n_cur = total_prompt as i32;
    let max_gen = 2048i32;
    let mut generated = 0i32;
    let mut utf8_carry: Vec<u8> = Vec::new();
    let mut first_token = true;

    while generated < max_gen && (n_cur as u32) < n_ctx {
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
                        emit_status("Writing enhanced notes…");
                    }
                    if stdout.write_all(s.as_bytes()).is_err() || stdout.flush().is_err() {
                        break;
                    }
                    utf8_carry.clear();
                }
            } else if utf8_carry.len() > 8 {
                let lossy = String::from_utf8_lossy(&utf8_carry);
                if stdout.write_all(lossy.as_bytes()).is_err() || stdout.flush().is_err() {
                    break;
                }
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
        let tail = String::from_utf8_lossy(&utf8_carry);
        let _ = stdout.write_all(tail.as_bytes());
        let _ = stdout.flush();
    }
}

#[cfg(target_os = "windows")]
fn trim_working_set() {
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
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(not(target_os = "windows"))]
fn trim_working_set() {}
