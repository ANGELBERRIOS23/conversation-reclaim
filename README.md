# Conversation Reclaim

[Español](LEEME.md) · [Release notes](https://github.com/ANGELBERRIOS23/conversation-reclaim/releases/tag/v3.11.0-native.3)

Find out how much disk space your AI tools use. Review caches, compacted history and generated files before deciding what to remove. Scans run locally.

## Download the Rust edition

| Platform | Installer | Installation |
| --- | --- | --- |
| macOS 13+ on Apple Silicon | [Download DMG · 911 KB](https://github.com/ANGELBERRIOS23/conversation-reclaim/releases/download/v3.11.0-native.3/Conversation-Reclaim-Rust-3.11.0-native.2-Apple-Silicon.dmg) | Drag **Conversation Reclaim Rust** to Applications. |
| Windows x64 | [Download Setup · 1.19 MB](https://github.com/ANGELBERRIOS23/conversation-reclaim/releases/download/v3.11.0-native.3/Conversation-Reclaim-Rust-3.11.0-native.3-Windows-x64-Setup.exe) | Run Setup and open the app from Start. |

**Manual installation.** The Mac app (3.11.0-native.2) is signed ad hoc. On Windows, close the app before running the unsigned installer (3.11.0-native.3).

## Rust edition screenshots

These screenshots use sample data. Click an image to enlarge it.

| macOS · Light mode | macOS · Dark mode |
| --- | --- |
| ![Cleanup categories and storage estimates on macOS](docs/screenshots/macos-rust-light-en.png) | ![Cleanup on macOS in dark mode](docs/screenshots/macos-rust-dark-en.png) |

| Windows · Light mode | Windows · Dark mode |
| --- | --- |
| ![Cleanup categories in Windows](docs/screenshots/windows-rust-light.png) | ![Reclaimable space in Windows in dark mode](docs/screenshots/windows-rust-dark.png) |

| macOS gallery | Windows gallery |
| --- | --- |
| ![Generated images on macOS](docs/screenshots/macos-rust-gallery-en.png) | ![Generated images on Windows](docs/screenshots/windows-rust-gallery.png) |

## Why we moved to Rust

We moved the desktop interface and command-line tool to Rust to improve performance, reduce package size and keep cleanup rules in one place. Both use the existing Rust engine. The desktop app uses AppKit on macOS and Win32 on Windows. The installers include everything needed to run the app and CLI.

The Apple Silicon DMG shrank from **6.25 MB to 911 KB**, an **85.4% reduction** compared with our local 3.10.0 build. The image scanner reads conversations one record at a time. Deep scans run on demand, and the gallery loads thumbnails for the current page.

> **Deprecated** — The React/Tauri app and the Python CLI (`reclaim.py`) are retained for existing installations and scripts. New development targets [the Rust edition](native/). Its engine, integrations and file handling still live in `src-tauri/src/`. [Legacy documentation](docs/legacy/README.md)

## First scan

1. Open **Cleanup** to see estimates by tool, including Claude Code, Codex, OpenCode and Antigravity. Enable **Deep scan** to include embedded images, Codex drafts and old versions.
2. Open **Images** or **Large files** and click a thumbnail to inspect it. Check only the files you want to send to the Recycle Bin or Trash.
3. For category cleanup, choose a backup folder if you want to keep the originals. Review your selection before confirming. Category cleanup can permanently delete files and trim history.

## Terminal

The app and CLI use the same executable. To migrate a script, check the new flags with `--help`. Start with a read-only scan.

**macOS**

```sh
reclaim="/Applications/Conversation Reclaim Rust.app/Contents/MacOS/reclaim"
"$reclaim" scan --json
"$reclaim" scan --extras --older-than 30
```

**Windows PowerShell**

```powershell
$reclaim = "$env:LOCALAPPDATA\Programs\Conversation Reclaim Rust\reclaim.exe"
& $reclaim scan --json | Out-Host
```

`apply` requires explicit categories via `--only` and confirmation via `--yes`. Database pruning with `apply-db` also requires a backup folder. Use exact paths from the file listings with `--to-trash`. The standalone Codex header repair script still uses Python.

## Development

```sh
cargo test --locked --manifest-path native/Cargo.toml
cargo build --release --locked --manifest-path native/Cargo.toml
```

[Packaging for macOS and Windows](native/README.md) · [Add a tool](docs/ADDING_A_HARNESS.md) · [Agent skill](skills/conversation-reclaim/SKILL.md) · [MIT license](LICENSE)
