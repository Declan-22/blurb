#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod diarize;
mod dictionary;
mod enhance;
mod events;
mod filled_icons;
mod icons;
mod models;
mod persist;
mod reduced_motion;
mod shell;
mod theme;
mod transcribe;
mod tray;

fn main() {
    // Windows Vulkan stability env vars (matching Handy):
    // - Disable implicit overlay layers (OBS/Discord/RTSS) that crash ggml-vulkan
    // - Disable host-visible VRAM scratchpad heaps that cause 0xc0000005 / BAR1 stalls
    #[cfg(target_os = "windows")]
    unsafe {
        if std::env::var_os("VK_LOADER_LAYERS_DISABLE").is_none() {
            std::env::set_var("VK_LOADER_LAYERS_DISABLE", "~implicit~");
        }
        if std::env::var_os("GGML_VK_DISABLE_HOST_VISIBLE_VIDMEM").is_none() {
            std::env::set_var("GGML_VK_DISABLE_HOST_VISIBLE_VIDMEM", "1");
        }
    }
    app::run();
}
