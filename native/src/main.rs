#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

// The AppKit window and CLI compile the same engine as the existing desktop client.
#[allow(dead_code)] // Includes the entry points used only by Tauri.
#[path = "../../src-tauri/src/engine.rs"]
mod engine;
#[path = "../../src-tauri/src/harnesses/mod.rs"]
mod harnesses;
#[path = "../../src-tauri/src/outputs.rs"]
mod outputs;

mod cli;
mod database;
#[cfg(all(any(target_os = "macos", windows), not(test)))]
mod desktop;
#[cfg(all(target_os = "macos", not(test)))]
mod mac;
mod review;
#[cfg(all(windows, not(test)))]
mod win;

fn human(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if value < 1000.0 || unit == "TB" {
            return if unit == "B" || value >= 100.0 {
                format!("{value:.0} {unit}")
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1000.0;
    }
    unreachable!()
}

fn main() -> std::process::ExitCode {
    #[cfg(all(target_os = "macos", not(test)))]
    if std::env::args_os()
        .nth(1)
        .is_none_or(|arg| arg.to_string_lossy().starts_with("-psn_"))
    {
        mac::run();
        return std::process::ExitCode::SUCCESS;
    }
    #[cfg(all(windows, not(test)))]
    {
        if std::env::args_os().len() == 1 {
            return win::run();
        }
        // Command-line use shares the calling terminal. Explorer starts only the GUI.
        unsafe {
            use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    match cli::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("reclaim: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
