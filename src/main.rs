#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod enhance;
mod filled_icons;
mod icons;
mod models;
mod persist;
mod shell;
mod theme;
mod transcribe;

fn main() {
    app::run();
}
