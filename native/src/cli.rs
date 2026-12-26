use crate::{
    database, harnesses, human, outputs,
    review::{self, List, Preview},
};
use lexopt::prelude::*;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const HELP: &str = "Conversation Reclaim · Rust
  reclaim scan [--extras | --only codex,claude] [--older-than 14] [--json]
  reclaim apply --only codex [--backup-dir RUTA] [--trash] --yes
  reclaim outputs [--external RUTA] [--no-copies] [--limit 40]
  reclaim generated [--no-copies] [--limit 40]
  reclaim orphans
  reclaim skills
  reclaim restore --backup-dir CARPETA_DEL_RESPALDO
  reclaim apply-db --backup-dir RUTA [--drop-v1-copy] --yes
  reclaim apply-db --only antigravity --backup-dir RUTA --yes

Listas: --open N, --reveal N o --to-trash RUTA [RUTA ...] --yes.
--json muestra resultados para scripts. --lang es|en cambia las etiquetas.
--extras incluye imágenes de chats, borradores de Codex y versiones viejas.
apply requiere una selección explícita con --only.
--trash mueve los archivos descartados a la Papelera. Para reescrituras
añade --backup-dir para guardar los originales. restore muestra sus rutas.
apply-db requiere cerrar la aplicación y su servicio, y verifica el respaldo.";

#[derive(Default)]
struct Options {
    command: String,
    only: HashSet<String>,
    days: u64,
    limit: usize,
    external: Vec<PathBuf>,
    backup: Option<PathBuf>,
    json: bool,
    english: bool,
    yes: bool,
    trash: bool,
    no_copies: bool,
    extras: bool,
    drop_copy: bool,
    open: Option<usize>,
    reveal: Option<usize>,
    discard: Vec<String>,
}

fn parse() -> Result<Options> {
    let mut opts = Options {
        days: 14,
        limit: 40,
        ..Options::default()
    };
    let mut args = lexopt::Parser::from_env();
    while let Some(arg) = args.next()? {
        match arg {
            Short('h') | Long("help") => {
                opts.command = "help".into();
                break;
            }
            Short('V') | Long("version") => {
                opts.command = "version".into();
                break;
            }
            Long("only") => {
                for key in args.value()?.string()?.split(',') {
                    opts.only.insert(
                        match key {
                            "old-versions" => "oldVersions",
                            "codex-work" => "codexWork",
                            name => name,
                        }
                        .to_string(),
                    );
                }
            }
            Long("older-than") => opts.days = args.value()?.parse()?,
            Long("limit") => opts.limit = args.value()?.parse()?,
            Long("json") => opts.json = true,
            Long("extras") => opts.extras = true,
            Long("lang") => {
                opts.english = match args.value()?.string()?.as_str() {
                    "es" => false,
                    "en" => true,
                    _ => return Err("--lang es|en".into()),
                }
            }
            Long("yes") => opts.yes = true,
            Long("backup-dir") => opts.backup = Some(args.value()?.into()),
            Long("trash") => opts.trash = true,
            Long("no-copies") => opts.no_copies = true,
            Long("drop-v1-copy") => opts.drop_copy = true,
            Long("external") => opts.external.push(args.value()?.into()),
            Long("open") => opts.open = Some(args.value()?.parse()?),
            Long("reveal") => opts.reveal = Some(args.value()?.parse()?),
            Long("to-trash") => {
                for path in args.values()? {
                    opts.discard.push(path.string()?);
                }
            }
            Value(s) if opts.command.is_empty() => opts.command = s.string()?,
            _ => return Err(arg.unexpected().into()),
        }
    }
    if !(1..=3650).contains(&opts.days) {
        return Err("--older-than 1..3650".into());
    }
    if opts.backup.as_ref().is_some_and(|root| !root.is_dir()) {
        return Err("Indica una carpeta de respaldo existente".into());
    }
    if opts.drop_copy && opts.command != "apply-db" || opts.trash && opts.command != "apply" {
        return Err("Opción incompatible con el comando".into());
    }
    if !opts.only.is_empty() && !matches!(opts.command.as_str(), "apply" | "scan" | "apply-db") {
        return Err("--only requiere scan, apply o apply-db".into());
    }
    if opts.backup.is_some() && !matches!(opts.command.as_str(), "apply" | "apply-db" | "restore") {
        return Err("--backup-dir requiere apply, apply-db o restore".into());
    }
    if opts.extras && (opts.command != "scan" || !opts.only.is_empty()) {
        return Err("Usa scan --extras o selecciona categorías con --only".into());
    }
    let file_ops =
        opts.open.is_some() as u8 + opts.reveal.is_some() as u8 + !opts.discard.is_empty() as u8;
    if file_ops > 1
        || (file_ops == 1 && !matches!(opts.command.as_str(), "outputs" | "generated" | "orphans"))
    {
        return Err("Elige una sola acción para una lista".into());
    }
    if !opts.external.is_empty() && opts.command != "outputs" {
        return Err("Usa --external con outputs".into());
    }
    if !opts.yes
        && (matches!(opts.command.as_str(), "apply" | "apply-db") || !opts.discard.is_empty())
    {
        return Err("Revisa el análisis y confirma la operación con --yes".into());
    }
    Ok(opts)
}

fn json(value: impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&value)?);
    Ok(())
}

fn cleanup(opts: Options) -> Result<()> {
    let valid = harnesses::registered_harnesses()
        .iter()
        .map(|h| h.metadata().key)
        .collect::<Vec<_>>();
    if opts.only.iter().any(|s| !valid.contains(&s.as_str())) {
        return Err(format!("--only {}", valid.join(", ")).into());
    }
    let chosen = (!opts.only.is_empty()).then_some(&opts.only);
    if opts.command == "apply" && chosen.is_none() {
        return Err("Indica --only CATEGORÍA".into());
    }
    let basic = review::quick_categories();
    let preview = Preview::load(
        opts.days,
        chosen.or_else(|| (!opts.extras).then_some(&basic)),
    )?;
    if opts.command == "apply" {
        let action = preview.apply(opts.only.into_iter().collect(), opts.backup, opts.trash)?;
        if opts.json {
            json(&action)?;
        } else {
            let result = &action.result;
            println!(
                "{} · {} · {} {}\n{}",
                human(result.freed_bytes),
                result.applied,
                if opts.english { "skipped" } else { "omitidos" },
                result.skipped + action.omitted,
                result.manifest_path
            );
            if let Some(backup) = action.backup {
                println!("{}", backup.display());
            }
            for warning in &result.warnings {
                eprintln!("{warning}");
            }
        }
        if action.result.skipped + action.omitted > 0 {
            return Err("Limpieza parcial".into());
        }
    } else if opts.json {
        json(preview.scan)?;
    } else {
        for item in preview.scan.categories {
            println!(
                "{:>10} {:>6}  {:<14} {}",
                human(item.bytes),
                item.items,
                item.key,
                if opts.english {
                    item.description_en
                } else {
                    item.description_es
                }
            );
        }
        println!(
            "\n{} {}",
            if opts.english {
                "Estimated"
            } else {
                "Estimación"
            },
            human(preview.scan.total_reclaimable)
        );
        for message in preview.scan.warnings {
            eprintln!("{message}");
        }
    }
    Ok(())
}

fn files(list: List, opts: Options) -> Result<()> {
    let rows = list.load(!opts.no_copies, &opts.external)?;
    if let Some(n) = opts.open.or(opts.reveal) {
        let item = n
            .checked_sub(1)
            .and_then(|i| rows.get(i))
            .ok_or("Índice fuera de rango")?;
        let path = item.path.clone();
        if list == List::Orphans {
            outputs::reveal_orphan_folder(path)?;
        } else if opts.open.is_some() {
            outputs::open_large_file(path)?;
        } else {
            outputs::reveal_large_file(path)?;
        }
    } else if !opts.discard.is_empty() {
        let mut unique = HashSet::new();
        for path in &opts.discard {
            if !rows.iter().any(|row| &row.path == path) || !unique.insert(path) {
                return Err(format!("Usa una ruta exacta de la lista, una vez: {path}").into());
            }
        }
        let result = list.trash(opts.discard)?;
        if opts.json {
            json(&result)?;
        } else {
            println!(
                "{} · {} · {}",
                result.moved,
                human(result.freed_bytes),
                result.manifest_path
            );
        }
        if !result.errors.is_empty() {
            return Err(result.errors.join("\n").into());
        }
    } else if opts.json {
        json(rows)?;
    } else {
        for (i, item) in rows.iter().take(opts.limit).enumerate() {
            println!("{:>4} {:>10}  {}", i + 1, human(item.bytes), item.path);
            if let Some(copy) = &item.copy {
                println!("                 = {copy}");
            }
            if let Some(newer) = &item.newer {
                println!("                 → {newer}");
            }
            if item.git {
                println!("                 Git");
            }
        }
    }
    Ok(())
}

fn skills(machine: bool) -> Result<()> {
    #[derive(Serialize)]
    struct Skill {
        name: String,
        path: PathBuf,
        bytes: u64,
        link: bool,
        duplicate: bool,
    }
    let home = review::home()?;
    let mut rows = vec![];
    let mut counts = HashMap::new();
    for root in [
        ".claude",
        ".config/opencode",
        ".agents",
        ".gemini",
        ".antigravity",
        ".codex",
    ] {
        let dir = home.join(root).join("skills");
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if !path.join("SKILL.md").is_file() {
                continue;
            }
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let link = path.is_symlink();
            let bytes = if link {
                0
            } else {
                crate::engine::collect_files(&path)
                    .iter()
                    .map(|f| crate::engine::file_size(f))
                    .sum()
            };
            *counts.entry(name.clone()).or_insert(0) += 1;
            rows.push(Skill {
                name,
                path,
                bytes,
                link,
                duplicate: false,
            });
        }
    }
    rows.sort_by_key(|item| std::cmp::Reverse(item.bytes));
    for item in &mut rows {
        item.duplicate = counts[&item.name] > 1;
        if !machine {
            println!(
                "{:>10}  {} {}{}",
                human(item.bytes),
                item.path.display(),
                if item.duplicate { "×2+" } else { "" },
                if item.link { " →" } else { "" }
            );
        }
    }
    if machine {
        json(rows)?;
    }
    Ok(())
}

pub fn run() -> Result<()> {
    let opts = parse()?;
    match opts.command.as_str() {
        "version" => println!("reclaim {}", env!("CARGO_PKG_VERSION")),
        "help" | "" => println!("{HELP}"),
        "scan" | "apply" => cleanup(opts)?,
        "outputs" => files(List::Outputs, opts)?,
        "generated" => files(List::Generated, opts)?,
        "orphans" => files(List::Orphans, opts)?,
        "skills" => skills(opts.json)?,
        "apply-db" => {
            let gemini = opts.only.contains("antigravity");
            if opts.only.len() > 1
                || (!opts.only.is_empty() && !gemini && !opts.only.contains("opencode"))
                || (gemini && opts.drop_copy)
            {
                return Err("apply-db --only opencode|antigravity".into());
            }
            let root = opts.backup.ok_or("apply-db requiere --backup-dir")?;
            let reports = database::run(&root, gemini, opts.drop_copy)?;
            if opts.json {
                json(reports)?;
            } else {
                for report in reports {
                    println!(
                        "{}  {}  ({} events, {} messages, {} steps)",
                        report.database.display(),
                        human(report.bytes),
                        report.events,
                        report.messages,
                        report.steps
                    );
                    if let Some(backup) = report.backup {
                        println!("{}", backup.display());
                    }
                }
            }
        }
        "restore" => {
            let root = opts.backup.ok_or("restore --backup-dir CARPETA")?;
            let mut paths = vec![];
            if root.join("restore.jsonl").is_file() {
                for line in fs::read_to_string(root.join("restore.jsonl"))?.lines() {
                    let entry: serde_json::Value = serde_json::from_str(line)?;
                    paths.push((
                        root.join(entry["saved"].as_str().ok_or("saved")?),
                        entry["original"].as_str().ok_or("original")?.to_owned(),
                    ));
                }
            } else {
                let entry: serde_json::Value =
                    serde_json::from_str(&fs::read_to_string(root.join("manifest.jsonl"))?)?;
                paths.push((
                    PathBuf::from(entry["backup"].as_str().ok_or("backup")?),
                    entry["database"].as_str().ok_or("database")?.to_owned(),
                ));
            }
            if opts.json {
                json(paths)?;
            } else {
                for (saved, original) in paths {
                    println!("{} → {}", saved.display(), original);
                }
            }
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}
