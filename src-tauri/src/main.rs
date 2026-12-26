// Deprecated React/Tauri entry point. The native Rust app starts in native/src/main.rs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    conversation_reclaim_lib::run();
}
