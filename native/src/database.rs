//! Explicit CLI-only SQLite operations. A normal cleanup never opens these for writing.
use crate::{engine, review};
use rusqlite::{Connection, DatabaseName, OpenFlags, TransactionBehavior};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Debug, Serialize)]
pub struct Report {
    pub database: PathBuf,
    pub backup: Option<PathBuf>,
    pub events: usize,
    pub messages: usize,
    pub copies: usize,
    pub steps: usize,
    pub bytes: u64,
}

fn check(db: &Connection) -> Result<()> {
    let status: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if status != "ok" {
        return Err(status.into());
    }
    Ok(())
}

fn strings(value: &Value, out: &mut HashSet<String>) {
    match value {
        Value::String(s) => {
            out.insert(s.trim().to_string());
        }
        Value::Array(values) => values.iter().for_each(|v| strings(v, out)),
        Value::Object(fields) => fields.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

fn duplicated(db: &Connection, session: &str) -> Result<bool> {
    let mut copy = HashSet::new();
    let mut query = db.prepare(
        "SELECT data FROM session_message WHERE session_id=?1
        AND EXISTS (SELECT 1 FROM session_v2 WHERE id=?1)",
    )?;
    for row in query.query_map([session], |r| r.get::<_, String>(0))? {
        strings(&serde_json::from_str(&row?)?, &mut copy);
    }
    if copy.is_empty() {
        return Ok(false);
    }
    let mut parts = db.prepare(
        "SELECT p.data FROM part p JOIN message m ON m.id=p.message_id
        WHERE m.session_id=?1",
    )?;
    let mut verified = false;
    for row in parts.query_map([session], |r| r.get::<_, String>(0))? {
        let part: Value = serde_json::from_str(&row?)?;
        let text = match part["type"].as_str() {
            Some("text" | "reasoning") => part["text"].as_str(),
            Some("tool") => part["state"]["output"].as_str(),
            Some("step-start" | "step-finish" | "compaction") => continue,
            _ => return Ok(false),
        };
        let Some(text) = text else { return Ok(false) };
        if !text.trim().is_empty() {
            if !copy.contains(text.trim()) {
                return Ok(false);
            }
            verified = true;
        }
    }
    Ok(verified)
}

fn opencode(db: &Connection, report: &mut Report, drop_copy: bool) -> Result<()> {
    let tables = db
        .prepare("SELECT name FROM sqlite_master WHERE type='table'")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    if !["session", "message", "part"]
        .iter()
        .all(|name| tables.contains(*name))
    {
        return Err("Esquema de OpenCode sin tablas de mensajes v1. Se conserva la base.".into());
    }
    let missing: bool = db.query_row(
        "SELECT EXISTS (SELECT session_id FROM message
        EXCEPT SELECT m.session_id FROM part p INNER JOIN message m ON p.message_id=m.id)",
        [],
        |r| r.get(0),
    )?;
    if missing
        || !db.query_row("SELECT EXISTS(SELECT 1 FROM part)", [], |r| {
            r.get::<_, bool>(0)
        })?
    {
        return Err("OpenCode no tiene el contenido materializado para todas las sesiones".into());
    }
    let v2 = tables.contains("session_v2");
    if v2 {
        let imported: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM kv
            WHERE key='migration.v1-v2' AND json_extract(value,'$.phase')='completed')",
            [],
            |r| r.get(0),
        )?;
        if !tables.contains("session_message") || !imported {
            return Err("Migración de OpenCode incompleta".into());
        }
    } else if drop_copy {
        return Err("No hay una migración a OpenCode 2 comprobable".into());
    }

    db.execute("CREATE TEMP TABLE obsolete(id TEXT PRIMARY KEY)", [])?;
    if !v2 {
        db.execute("WITH markers AS (
            SELECT session_id, json_extract(data,'$.tail_start_id') AS tail,
                   row_number() OVER (PARTITION BY session_id ORDER BY time_created DESC,id DESC) AS rank
            FROM part WHERE json_extract(data,'$.type')='compaction'
        ) INSERT INTO obsolete
          SELECT old.id FROM markers c
          JOIN message tail ON tail.id=c.tail AND tail.session_id=c.session_id
          JOIN message old ON old.session_id=c.session_id
          WHERE c.rank=1 AND (old.time_created,old.id)<(tail.time_created,tail.id)", [])?;
    } else if drop_copy {
        let mut sessions = db.prepare("SELECT DISTINCT session_id FROM message")?;
        for session in sessions.query_map([], |r| r.get::<_, String>(0))? {
            let id = session?;
            if duplicated(db, &id)? {
                db.execute(
                    "INSERT INTO obsolete SELECT id FROM message WHERE session_id=?",
                    [id],
                )?;
                report.copies += 1;
            }
        }
    }
    if tables.contains("event") {
        report.events = db.execute(
            "DELETE FROM event WHERE type IN
            ('message.updated.1','message.part.updated.1','session.updated.1')",
            [],
        )?;
        if !v2 {
            report.events += db.execute(
                "DELETE FROM event WHERE json_extract(data,'$.part.id')
                IN (SELECT id FROM part WHERE message_id IN obsolete)",
                [],
            )?;
        }
    }
    db.execute("DELETE FROM part WHERE message_id IN obsolete", [])?;
    report.messages = db.execute("DELETE FROM message WHERE id IN obsolete", [])?;
    Ok(())
}

fn antigravity(db: &Connection, report: &mut Report) -> Result<()> {
    let marker = db.query_row("SELECT max(idx) FROM steps WHERE step_type=98", [], |r| {
        r.get::<_, Option<i64>>(0)
    })?;
    let Some(idx) = marker.filter(|n| *n > 0) else {
        return Ok(());
    };
    for name in [
        "gen_metadata",
        "executor_metadata",
        "parent_references",
        "battle_mode_infos",
    ] {
        let indexed: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?) WHERE name='idx')",
            [name],
            |r| r.get(0),
        )?;
        if indexed {
            db.execute(&format!("DELETE FROM {name} WHERE idx < ?"), [idx])?;
        }
    }
    report.steps = db.execute("DELETE FROM steps WHERE idx < ?", [idx])?;
    Ok(())
}

fn prune(path: &Path, root: &Path, gemini: bool, drop_copy: bool) -> Result<Report> {
    // Windows canonical paths may carry a verbatim prefix absent in the user profile.
    #[cfg(windows)]
    let verified = path.canonicalize()? == path || review::relative_path(path).is_ok();
    #[cfg(not(windows))]
    let verified = path.canonicalize()? == path;
    if !path.is_file() || !verified || engine::file_is_active(path) {
        return Err(format!(
            "Base ausente, abierta o ruta no verificable: {}",
            path.display()
        )
        .into());
    }
    let before = path.metadata()?.len();
    let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::ZERO)?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    check(&tx)?;
    // A second, read-only connection sees the locked, pre-cleanup snapshot, including WAL.
    let tmp = tempfile::Builder::new()
        .prefix("conversation-reclaim-")
        .tempdir_in(root)?;
    let backup = tmp.path().join(path.file_name().ok_or("Falta el nombre")?);
    let original = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    original.backup(DatabaseName::Main, &backup, None)?;
    drop(original);
    check(&Connection::open_with_flags(
        &backup,
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?)?;
    let mut report = Report {
        database: path.into(),
        backup: Some(backup),
        ..Report::default()
    };
    if gemini {
        antigravity(&tx, &mut report)?;
    } else {
        opencode(&tx, &mut report, drop_copy)?;
    }
    if report.events + report.messages + report.steps == 0 {
        report.backup = None;
        return Ok(report);
    }
    check(&tx)?;
    let dest = tmp.keep();
    let mut log = fs::File::create_new(dest.join("manifest.jsonl"))?;
    writeln!(log, "{}", serde_json::to_string(&report)?)?;
    log.sync_all()?;
    tx.commit()?;
    let finish = || -> Result<()> {
        db.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
        check(&db)?;
        Ok(())
    };
    if let Err(e) = finish() {
        return Err(format!(
            "Cambios confirmados. Falló la comprobación final: {e}. Respaldo en {}",
            dest.display()
        )
        .into());
    }
    report.bytes = before.saturating_sub(path.metadata()?.len());
    Ok(report)
}

pub fn run(root: &Path, gemini: bool, drop_copy: bool) -> Result<Vec<Report>> {
    let root = &root.canonicalize()?;
    let _lock = review::write_lock()?;
    let home = review::home()?;
    if !gemini {
        let db = crate::harnesses::opencode::root_candidates(&home)
            .into_iter()
            .map(|dir| dir.join("opencode.db"))
            .find(|path| path.is_file())
            .ok_or("No se encontró opencode.db")?;
        return Ok(vec![prune(&db, root, false, drop_copy)?]);
    }
    let mut reports = vec![];
    let mut failures = Vec::new();
    for dir in ["antigravity", "antigravity-ide", "antigravity-cli"] {
        let folder = home.join(".gemini").join(dir).join("conversations");
        if !folder.exists() {
            continue;
        }
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "db") {
                match prune(&path, root, true, false) {
                    Ok(report) => reports.push(report),
                    Err(e) => failures.push(format!("{} · {e}", path.display())),
                }
            }
        }
    }
    if !failures.is_empty() {
        for report in &reports {
            if let Some(backup) = &report.backup {
                eprintln!("{} → {}", report.database.display(), backup.display());
            }
        }
        return Err(failures.join("\n").into());
    }
    Ok(reports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_marker_keeps_tail_and_original_database() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let path = root.join("opencode.db");
        Connection::open(&path).unwrap().execute_batch(r#"
            CREATE TABLE session(id TEXT);
            CREATE TABLE message(id TEXT, session_id TEXT, time_created INTEGER);
            CREATE TABLE part(id TEXT,message_id TEXT,session_id TEXT,time_created INTEGER,data TEXT);
            CREATE TABLE event(type TEXT,data TEXT);
            INSERT INTO message VALUES ('a','s',1), ('b','s',2), ('c','s',3);
            INSERT INTO part VALUES ('p','a','s',1,'{}'),
              ('q','b','s',2,'{"type":"compaction","tail_start_id":"b"}'),
              ('r','c','s',3,'{"type":"compaction","tail_start_id":"c"}');
            INSERT INTO event VALUES ('message.updated.1','{}'),('keep','{}');"#).unwrap();
        let result = prune(&path, &root, false, false).unwrap();
        assert_eq!((result.messages, result.events), (2, 1));
        let count = |file| {
            Connection::open(file)
                .unwrap()
                .query_row("SELECT count(*) FROM message", [], |r| r.get::<_, i64>(0))
                .unwrap()
        };
        assert_eq!(count(path), 1);
        assert_eq!(count(result.backup.unwrap()), 3);
    }

    #[test]
    fn keep_unverified_migrations_and_unique_text() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            r#"
          CREATE TABLE session(id TEXT);
          CREATE TABLE session_v2(id TEXT);
          CREATE TABLE session_message(session_id TEXT, data TEXT);
          CREATE TABLE message(session_id TEXT, id TEXT);
          CREATE TABLE part(message_id TEXT, data TEXT);
          CREATE TABLE kv(key TEXT, value TEXT);
          INSERT INTO session_v2 VALUES ('a'), ('b');
          INSERT INTO message VALUES ('a','m1'),('b','m2');
          INSERT INTO part VALUES ('m1','{"type":"text","text":"exact"}'),
                                  ('m2','{"type":"text","text":"unique"}');
          INSERT INTO session_message VALUES ('a','{"text":"exact"}'),('b','{"text":"other"}');
        "#,
        )
        .unwrap();
        let mut report = Report::default();
        assert!(opencode(&db, &mut report, true).is_err());
        db.execute(
            r#"INSERT INTO kv VALUES ('migration.v1-v2','{"phase":"completed"}')"#,
            [],
        )
        .unwrap();
        opencode(&db, &mut report, true).unwrap();
        assert_eq!(report.copies, 1);
        assert_eq!(
            db.query_row("SELECT id FROM message", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "m2"
        );
    }

    #[test]
    fn antigravity_keeps_latest_summary_and_tail() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE steps(idx INTEGER, step_type INTEGER);
            CREATE TABLE gen_metadata(idx INTEGER);
            INSERT INTO steps VALUES (0,1),(1,98),(2,1),(3,98),(4,2);
            INSERT INTO gen_metadata VALUES (0),(3),(4);",
        )
        .unwrap();
        let mut report = Report::default();
        antigravity(&db, &mut report).unwrap();
        assert_eq!(report.steps, 3);
        for table in ["steps", "gen_metadata"] {
            let sql = format!("SELECT group_concat(idx) FROM {table}");
            assert_eq!(
                db.query_row(&sql, [], |r| r.get::<_, String>(0)).unwrap(),
                "3,4"
            );
        }
    }
}
