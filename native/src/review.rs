use crate::{engine, harnesses, outputs};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn home() -> Result<PathBuf, String> {
    dirs::home_dir().ok_or_else(|| "No se encontró la carpeta de usuario".into())
}

pub fn write_lock() -> Result<File, String> {
    let dir = home()?.join(".conversation-reclaim");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = File::options()
        .create(true)
        .append(true)
        .open(dir.join("native.lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock()
        .map_err(|_| "Hay otra limpieza en curso".to_string())?;
    Ok(file)
}

#[derive(Debug, PartialEq)]
struct Stamp {
    size: u64,
    modified: SystemTime,
    #[cfg(unix)]
    inode: u64,
}

fn stamp(path: &Path) -> io::Result<Stamp> {
    let metadata = path.symlink_metadata()?;
    if metadata.is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
        return Err(io::Error::other("Tipo de archivo no admitido"));
    }
    Ok(Stamp {
        size: metadata.len(),
        modified: metadata.modified()?,
        #[cfg(unix)]
        inode: std::os::unix::fs::MetadataExt::ino(&metadata),
    })
}

// Reject symlinked ancestors below the home or system temp directory.
pub(crate) fn relative_path(path: &Path) -> io::Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("HOME"))?;
    for (base, label) in [(home, "home"), (std::env::temp_dir(), "temp")] {
        if let Ok(relative) = path.strip_prefix(&base) {
            if path.canonicalize()? == base.canonicalize()?.join(relative)
                && relative.components().count() > 0
            {
                return Ok(Path::new(label).join(relative));
            }
        }
    }
    Err(io::Error::other(format!(
        "Ruta inesperada o enlace: {}",
        path.display()
    )))
}

#[derive(Debug)]
pub struct Preview {
    pub scan: engine::ScanResult,
    days: u64,
    stamps: HashMap<(String, PathBuf), Stamp>,
}

pub fn quick_categories() -> HashSet<String> {
    harnesses::registered_harnesses()
        .into_iter()
        .map(|h| h.metadata().key)
        .filter(|key| !matches!(*key, "images" | "codexWork" | "oldVersions"))
        .map(str::to_owned)
        .collect()
}

impl Preview {
    pub fn load(days: u64, only: Option<&HashSet<String>>) -> Result<Self, String> {
        let (scan, actions) = engine::scan_filtered(Some(days), only)?;
        let stamps = actions
            .into_iter()
            .filter_map(|a| {
                let state = stamp(&a.path).ok()?;
                Some(((a.category, a.path), state))
            })
            .collect();
        Ok(Self { scan, days, stamps })
    }

    pub fn apply(
        &self,
        categories: Vec<String>,
        backup: Option<PathBuf>,
        trash: bool,
    ) -> Result<Outcome, String> {
        let _lock = write_lock()?;
        let request = engine::ApplyRequest {
            categories,
            older_than_days: Some(self.days),
        };
        let mut saved = None;
        let mut omitted = 0;
        let unchanged = |action: &engine::Action| {
            let key = (action.category.clone(), action.path.clone());
            self.stamps
                .get(&key)
                .is_some_and(|state| stamp(&action.path).as_ref().ok() == Some(state))
                && relative_path(&action.path).is_ok()
        };
        let result = engine::apply_checked(request, trash, unchanged, |actions| {
            let mut seen = HashSet::new();
            let before = actions.len();
            actions.retain(|action| unchanged(action) && seen.insert(action.path.clone()));
            omitted = before - actions.len();
            if actions.is_empty() {
                return Err("No quedan archivos de la selección. Vuelve a analizar.".into());
            }
            let rewrites = actions
                .iter()
                .any(|a| matches!(a.action.as_str(), "truncate" | "strip_images"));
            if rewrites && trash && backup.is_none() {
                return Err(
                    "Para reescribir conversaciones con --trash indica --backup-dir".into(),
                );
            }
            if let Some(root) = backup {
                saved = Some(save_originals(&root, actions).map_err(|e| format!("Respaldo: {e}"))?);
            }
            Ok(())
        })?;
        Ok(Outcome {
            result,
            backup: saved,
            omitted,
        })
    }
}

#[derive(Serialize, Debug)]
pub struct Outcome {
    #[serde(flatten)]
    pub result: engine::ApplyResult,
    pub backup: Option<PathBuf>,
    pub omitted: usize,
}

fn save_originals(root: &Path, actions: &[engine::Action]) -> io::Result<PathBuf> {
    let root = root.canonicalize()?;
    for action in actions {
        if root.starts_with(action.path.canonicalize()?) {
            return Err(io::Error::other("El destino forma parte de la limpieza"));
        }
    }
    let pending = tempfile::Builder::new()
        .prefix(".reclaim-")
        .tempdir_in(&root)?;
    let mut index = File::create_new(pending.path().join("restore.jsonl"))?;
    for action in actions {
        let target = relative_path(&action.path)?;
        writeln!(
            index,
            "{}",
            serde_json::json!({"original":action.path, "saved":target})
        )?;
        for entry in walkdir::WalkDir::new(&action.path).follow_links(false) {
            let entry = entry?;
            let source = entry.path();
            let dest = pending.path().join(relative_path(source)?);
            if entry.file_type().is_dir() {
                fs::create_dir_all(dest)?;
            } else {
                let initial = stamp(source)?;
                fs::create_dir_all(dest.parent().unwrap())?;
                let mut copy = File::create_new(&dest)?;
                let mut original = File::open(source)?;
                let len = io::copy(&mut original, &mut copy)?;
                copy.set_permissions(original.metadata()?.permissions())?;
                copy.sync_all()?;
                if initial != stamp(source)? || initial.size != len {
                    return Err(io::Error::other(format!("Cambió {}", source.display())));
                }
            }
        }
    }
    // Image removal also shifts the reader cursor stored by Codex.
    if let Some(row) = actions.iter().find(|a| {
        a.action == "strip_images" && a.path.components().any(|part| part.as_os_str() == ".codex")
    }) {
        for db in harnesses::images::codex_history_dbs(&row.path) {
            let target = relative_path(&db)?;
            let copy = pending.path().join(&target);
            let source = rusqlite::Connection::open_with_flags(
                &db,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .map_err(io::Error::other)?;
            source
                .backup(rusqlite::DatabaseName::Main, &copy, None)
                .map_err(io::Error::other)?;
            let checked = rusqlite::Connection::open_with_flags(
                &copy,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .and_then(|con| con.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)))
            .map_err(io::Error::other)?;
            if checked != "ok" {
                return Err(io::Error::other(checked));
            }
            writeln!(
                index,
                "{}",
                serde_json::json!({"original":db, "saved":target})
            )?;
        }
    }
    index.sync_all()?;
    let dest = root.join(format!(
        "conversation-reclaim-{}",
        chrono::Local::now().format("%Y%m%d-%H%M%S-%6f")
    ));
    fs::rename(pending.path(), &dest)?;
    Ok(dest)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum List {
    Outputs,
    Generated,
    Orphans,
}

#[derive(Debug, Serialize)]
pub struct Item {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub info: String,
    pub copy: Option<String>,
    pub newer: Option<String>,
    pub orphan: bool,
    pub git: bool,
}

impl List {
    pub fn load(self, copies: bool, external: &[PathBuf]) -> Result<Vec<Item>, String> {
        let home = home()?;
        Ok(match self {
            List::Outputs => {
                let rows = if copies && external.is_empty() {
                    outputs::list_large_outputs()?
                } else {
                    outputs::list_with_roots(&home, outputs::MIN_BYTES, copies, external)
                };
                rows.into_iter()
                    .map(|row| Item {
                        name: row.name,
                        path: row.path,
                        bytes: row.bytes,
                        info: row.task,
                        copy: row.copy_path,
                        newer: row.newer_version,
                        orphan: row.orphan,
                        git: false,
                    })
                    .collect()
            }
            List::Generated => {
                let rows = if copies {
                    outputs::list_generated_images()?
                } else {
                    outputs::generated_for(&home, false)
                };
                rows.into_iter()
                    .map(|row| Item {
                        name: row.name,
                        path: row.path,
                        bytes: row.bytes,
                        info: format!("{} · {}", row.modified, row.chat),
                        copy: row.copy_path,
                        newer: None,
                        orphan: false,
                        git: false,
                    })
                    .collect()
            }
            List::Orphans => outputs::list_orphan_folders()?
                .into_iter()
                .map(|row| Item {
                    name: row.name,
                    path: row.path,
                    bytes: row.bytes,
                    info: format!("{} · {} files", row.modified, row.files),
                    copy: None,
                    newer: None,
                    orphan: true,
                    git: row.has_git,
                })
                .collect(),
        })
    }

    pub fn trash(self, paths: Vec<String>) -> Result<outputs::TrashResult, String> {
        let _lock = write_lock()?;
        for path in &paths {
            relative_path(Path::new(path)).map_err(|e| e.to_string())?;
        }
        match self {
            List::Outputs => outputs::trash_outputs(paths),
            List::Generated => outputs::trash_generated_images(paths),
            List::Orphans => outputs::trash_orphan_folders(paths),
        }
    }
}
