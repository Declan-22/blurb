#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod icons;
mod persist;
mod shell;
mod theme;

fn main() {
    app::run();
}
