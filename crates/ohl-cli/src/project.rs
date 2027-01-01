// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl project …`: the project file (`.ohl`) through the session.

use std::path::{Path, PathBuf};

use clap::Subcommand;
use ohl_session::{Applied, Command, Kind, Role, Session};

#[derive(Subcommand)]
pub enum ProjectCommand {
    /// Load a line file (.ohl.json) into a project file (created if
    /// missing; the first user becomes its admin).
    Import {
        /// Line file.
        line: PathBuf,
        /// Project file (.ohl).
        #[arg(long)]
        into: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
    },
    /// Create a project from another program's file (a project plugin's
    /// format): the line, its libraries; prints what was read and left
    /// out.
    ImportFrom {
        /// The file.
        file: PathBuf,
        /// New project file (.ohl; must not exist).
        #[arg(long)]
        into: PathBuf,
        /// User (the project's admin).
        #[arg(long)]
        user: String,
        /// Format id (default: from the file extension).
        #[arg(long)]
        format: Option<String>,
        /// Format option KEY=VALUE (repeatable).
        #[arg(long = "option")]
        options: Vec<String>,
        /// Project plugin directory (repeatable).
        #[arg(long)]
        plugin: Vec<PathBuf>,
        /// A library file the export lacks (repeatable): its kind from
        /// the extension (.ohlw wires, .ohlr clearance rules, .ohls
        /// structure types, .ohli insulators, .ohlwc weather…).
        #[arg(long = "library")]
        libraries: Vec<PathBuf>,
        /// Clip the sections in: each span keeps the length of its
        /// stringing condition (as the source program solves it).
        #[arg(long)]
        clip_in: bool,
    },
    /// Bring another program's file (a project plugin's format) into an
    /// existing project: its routes said to be the project's or new, what
    /// appears in both settled (--choose), towers in both kept once and
    /// their sets settled; prints the plan, then writes it as one change
    /// (unless --dry-run).
    ImportInto {
        /// The file.
        file: PathBuf,
        /// The project file (.ohl; must exist).
        #[arg(long)]
        into: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
        /// Format id (default: from the file extension).
        #[arg(long)]
        format: Option<String>,
        /// Format option KEY=VALUE (repeatable).
        #[arg(long = "option")]
        options: Vec<String>,
        /// Project plugin directory (repeatable).
        #[arg(long)]
        plugin: Vec<PathBuf>,
        /// A library file the export lacks (repeatable): its kind from
        /// the extension, merged like the import's own (cables by id into
        /// the project's wire file).
        #[arg(long = "library")]
        libraries: Vec<PathBuf>,
        /// Clip the sections in at their stringing condition.
        #[arg(long)]
        clip_in: bool,
        /// replace: the import is a variant of the stretch it covers —
        /// what is in both taken from it, what the project has there and
        /// it has not removed (listed); add: what is in both kept as the
        /// project's, nothing removed.
        #[arg(long, default_value = "replace")]
        mode: String,
        /// KEY=CHOICE (repeatable), KEY as listed: a duplicate
        /// (`section:S1`, `cable:x`, `library:weather/w.ohlwc`)
        /// keep|imported|both; a tower in both (`tower:T3`) keep|imported;
        /// a set of a tower kept as the project's (`tower:T3:set:2`)
        /// add|leave (only in the import) or keep|imported|new (at another
        /// place); a removal (`remove:structure:T7`, `remove:section:S2`,
        /// `remove:jumper:J1`) remove|keep.
        #[arg(long = "choose")]
        choose: Vec<String>,
        /// ID=existing|new|ROUTE (repeatable): an imported route is the
        /// project's of the same id, a new route, or the project's ROUTE.
        #[arg(long = "route")]
        routes: Vec<String>,
        /// Alignment points and structures nearer than this in plan are
        /// the same place, m.
        #[arg(long, default_value_t = ohl_io::import_into::DEFAULT_TOLERANCE)]
        tolerance: f64,
        /// Only print the plan.
        #[arg(long)]
        dry_run: bool,
    },
    /// Join the routes of another project file (its main project line)
    /// into a project: one model for a line and its branches (roadmap
    /// O17). Ids clashing renamed PREFIX-id, library entries mapped as
    /// the network import maps them (a conflict refuses the join unless
    /// --accept), twin towers listed and merged into one shared tower only
    /// when --merge names them; prints the plan, then (unless --dry-run)
    /// writes it as one change and one revision "joined routes from FILE".
    Join {
        /// The other project file (.ohl; read, never changed).
        from: PathBuf,
        /// The project file joined into (.ohl; must exist).
        #[arg(long)]
        into: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
        /// Prefix of renamed ids (default: from the other file's name).
        #[arg(long)]
        prefix: Option<String>,
        /// Twins: towers of the same type nearer than this in plan, m.
        #[arg(long, default_value_t = ohl_session::join::TWIN_TOLERANCE)]
        tolerance: f64,
        /// OPEN=OTHER (repeatable): make the project's tower OPEN and the
        /// other file's twin OTHER one shared tower (none by default).
        #[arg(long = "merge")]
        merge: Vec<String>,
        /// KIND/FILE/ENTRY (repeatable), as listed: use the project's entry
        /// for the joined routes where the other file's differs.
        #[arg(long = "accept")]
        accept: Vec<String>,
        /// Only print the plan.
        #[arg(long)]
        dry_run: bool,
    },
    /// Read a file of any line format (see ohl formats: structure points
    /// from CSV, GeoJSON or shapefiles, LandXML, OHL XML…) into a project
    /// file: a new project gets the line, one holding a line gets it
    /// updated (structures moved or added, the route) — one logged command.
    ImportFile {
        /// The file.
        file: PathBuf,
        /// Project file (.ohl; created if missing).
        #[arg(long)]
        into: PathBuf,
        /// User (the admin of a new project).
        #[arg(long)]
        user: String,
        /// Format id (default: from the file extension).
        #[arg(long)]
        format: Option<String>,
        /// Format option KEY=VALUE (repeatable), e.g. type=tangent,
        /// crs=EPSG:2056.
        #[arg(long = "option")]
        options: Vec<String>,
        /// File-format plugin directory (repeatable).
        #[arg(long)]
        plugin: Vec<PathBuf>,
    },
    /// Write the project's line as a line file (.ohl.json).
    Export {
        /// Project file.
        project: PathBuf,
        /// Output line file.
        #[arg(long)]
        out: PathBuf,
    },
    /// Apply a command (JSON, or @FILE with a JSON command).
    Apply {
        /// Project file.
        project: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
        /// Command, e.g. '{"op": "move_structure", "id": "T4", "position": [x, y, z]}'.
        command: String,
        /// Solve the line before, then re-solve only what the command
        /// touched, and report both (what the application does live).
        #[arg(long)]
        solve: bool,
        /// Wire library for --solve (default: the project's own, else the
        /// shipped libraries/cables).
        #[arg(long)]
        library: Option<PathBuf>,
        /// Wire temperature for --solve, °C.
        #[arg(long, default_value_t = 15.0)]
        temperature: f64,
    },
    /// Delete an object (structure, section, jumper, route). When it takes
    /// others with it, lists them and changes nothing unless --confirm.
    Delete {
        /// Project file.
        project: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
        /// Kind: structure, section, jumper or route.
        kind: String,
        /// Id.
        id: String,
        /// Delete it with everything listed.
        #[arg(long)]
        confirm: bool,
    },
    /// Undo the user's last command.
    Undo {
        /// Project file.
        project: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
    },
    /// Redo the user's last undo.
    Redo {
        /// Project file.
        project: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
    },
    /// Admin: reverse log entry SEQ, or with --after everything after it.
    Rollback {
        /// Project file.
        project: PathBuf,
        /// Admin user.
        #[arg(long)]
        user: String,
        /// Log entry.
        seq: i64,
        /// Bring the model back to its state just after SEQ.
        #[arg(long)]
        after: bool,
    },
    /// The project's notes, printed on the first page of its reports:
    /// shows them, or with --set keeps the text of a file as them.
    Notes {
        /// Project file.
        project: PathBuf,
        /// A plain text file: its text becomes the notes (empty: removes
        /// them); one change of the project, undone as one.
        #[arg(long, requires = "user")]
        set: Option<PathBuf>,
        /// User name (with --set).
        #[arg(long)]
        user: Option<String>,
    },
    /// The operation log.
    Log {
        /// Project file.
        project: PathBuf,
    },
    /// Tiles of the project's chunk grid: objects touching each tile and
    /// stored points per tile.
    Tiles {
        /// Project file.
        project: PathBuf,
        /// Grid level (0 = base tiles, 256 m; 1 = 512 m; -1 = 128 m …).
        #[arg(long, default_value_t = 0, allow_hyphen_values = true)]
        level: i8,
    },
    /// Objects in an area, from the project's spatial index.
    Query {
        /// Project file.
        project: PathBuf,
        /// Area XMIN,YMIN,XMAX,YMAX (m, project coordinates).
        #[arg(long, allow_hyphen_values = true, conflicts_with = "tile")]
        area: Option<String>,
        /// Or a tile LEVEL/X/Y (as listed by `ohl project tiles`).
        #[arg(long, allow_hyphen_values = true)]
        tile: Option<String>,
    },
    /// Admin: add a user or change a role (viewer, designer, admin).
    User {
        /// Project file.
        project: PathBuf,
        /// Admin doing it.
        #[arg(long)]
        by: String,
        /// User to add or change.
        name: String,
        /// Role.
        role: String,
    },
    /// A user's working set: the routes they work on, kept in the project
    /// (without --route and --every: shown). The other routes' objects are
    /// then protected from that user's edits, and OHL-Design first opens a
    /// large project with these routes calculated.
    WorkingSet {
        /// Project file.
        project: PathBuf,
        /// The user whose working set it is (with a role in the project).
        #[arg(long)]
        user: String,
        /// A route of it (its id; repeatable): these routes and no other.
        #[arg(long = "route")]
        routes: Vec<String>,
        /// Every route again: no working set.
        #[arg(long, conflicts_with = "routes")]
        every: bool,
    },
    /// Import a height model (national or regional height tiles) into the
    /// project as its terrain background: File › Import › Height model… of
    /// OHL-Design without the window. Replaces the project's height model;
    /// never the ground of the checks.
    ImportHeightModel(crate::height_run::HeightArgs),
    /// Version control and collaboration.
    #[command(flatten)]
    Versions(crate::versions::VersionCommand),
}

fn report(a: &Applied) {
    println!(
        "entry {}: {} object(s) changed; sections to recalculate: {}",
        a.seq,
        a.objects.len(),
        match a.sections.len() {
            0 => "none".to_owned(),
            n if n <= 12 => a.sections.join(", "),
            n => format!("{} … ({n} sections)", a.sections[..10].join(", ")),
        }
    );
}

/// The import's options from the command line: the mode
/// (`replace|add`), the choices (`KEY=keep|imported|both`, a tower's set
/// `KEY=add|leave|keep|imported|new`, a removal `KEY=remove|keep`), the
/// routes (`ID=existing|new|ROUTE`), the tolerance.
pub fn import_options(
    mode: &str,
    choose: &[String],
    routes: &[String],
    tolerance: f64,
) -> Result<ohl_io::import_into::ImportOptions, String> {
    use ohl_io::import_into::{ImportMode, Resolution, SetChoice};
    let mode = ImportMode::ALL
        .into_iter()
        .find(|m| m.word() == mode.trim())
        .ok_or_else(|| format!("--mode \"{mode}\": replace or add"))?;
    let mut how = ohl_io::import_into::ImportOptions {
        mode,
        tolerance,
        ..Default::default()
    };
    for c in choose {
        let (k, v) = c
            .rsplit_once('=')
            .ok_or_else(|| format!("--choose \"{c}\": KEY=CHOICE"))?;
        let (k, v) = (k.trim().to_owned(), v.trim());
        if k.starts_with("remove:") {
            match v {
                "keep" => {
                    how.kept.insert(k);
                }
                "remove" => {
                    how.kept.remove(&k);
                }
                _ => return Err(format!("--choose \"{c}\": a removal is remove or keep")),
            }
        } else if k.starts_with("tower:") && k.contains(":set:") {
            let set = match v {
                "add" => SetChoice::Add,
                "leave" => SetChoice::LeaveOut,
                "keep" => SetChoice::KeepExisting,
                "imported" => SetChoice::TakeImported,
                "new" => SetChoice::NewNumber,
                _ => {
                    return Err(format!(
                        "--choose \"{c}\": a set is add, leave, keep, imported or new"
                    ));
                }
            };
            how.sets.insert(k, set);
        } else {
            let r = match v {
                "keep" => Resolution::KeepExisting,
                "imported" => Resolution::TakeImported,
                "both" | "new" => Resolution::KeepBoth,
                _ => return Err(format!("--choose \"{c}\": keep, imported or both")),
            };
            how.choices.insert(k, r);
        }
    }
    for r in routes {
        let (id, v) = r
            .split_once('=')
            .ok_or_else(|| format!("--route \"{r}\": ID=existing, ID=new or ID=ROUTE"))?;
        let to = match v.trim() {
            "new" => None,
            "existing" => Some(id.trim().to_owned()),
            other => Some(other.to_owned()),
        };
        how.routes.insert(id.trim().to_owned(), to);
    }
    Ok(how)
}

/// The import of `read` into the project `into` as `how` says: the plan
/// printed, then (unless `dry_run`) its library files and its line
/// written (the line one logged command), and whether the wire library
/// and the structure types load and the line resolves after it.
pub fn import_into(
    read: &ohl_io::projects::ImportedProject,
    into: &Path,
    user: &str,
    how: &ohl_io::import_into::ImportOptions,
    dry_run: bool,
) -> Result<(), String> {
    let mut s = open_existing(into)?;
    let existing = s.export();
    let mut libs = Vec::new();
    let mut kinds: Vec<&str> = PROJECT_LIBRARY_KINDS.iter().map(|(k, _)| *k).collect();
    kinds.extend(read.libraries.iter().map(|(k, ..)| k.as_str()));
    kinds.sort_unstable();
    kinds.dedup();
    for kind in kinds {
        for (n, t) in s.library_files(kind).map_err(|e| e.to_string())? {
            libs.push((kind.to_owned(), n, t));
        }
    }
    let plan = ohl_io::import_into::plan(&existing, &libs, read, how)?;
    print_import_plan(&plan);
    if dry_run {
        println!("dry run: nothing written");
        return Ok(());
    }
    for (kind, name, text) in &plan.libraries {
        s.put_library_file(user, kind, name, text)
            .map_err(|e| format!("library {kind}/{name}: {e}"))?;
    }
    if plan.line == existing {
        println!("the line is unchanged");
    } else {
        let a = s
            .apply(
                user,
                Command::ReplaceLine {
                    line: Box::new(plan.line.clone()),
                },
            )
            .map_err(|e| e.to_string())?;
        report(&a);
    }
    s.checkpoint().map_err(|e| e.to_string())?;
    // What the project reads after it.
    let after = ohl_io::import_into::libraries_after(&libs, &plan);
    let mut wires = ohl_cables::Library::default();
    let mut loads = Ok(());
    for (_, n, t) in after.iter().filter(|(k, ..)| k == "cables") {
        if let Err(e) = wires.add_toml(Path::new(n), t) {
            loads = Err(e.to_string());
            break;
        }
    }
    match loads {
        Ok(()) => {
            println!("the wire library loads: {} cables", wires.len());
            crate::wires::say_left_out(&wires);
        }
        Err(e) => println!("the wire library does not load: {e}"),
    }
    Ok(())
}

/// `ohl project join`: the routes of project file `from` joined into
/// `into` (see [`ohl_session::join`]): the plan printed, then (unless
/// `dry_run`) one change and the revision "joined routes from FILE".
#[allow(clippy::too_many_arguments)]
fn join(
    from: &Path,
    into: &Path,
    user: &str,
    prefix: Option<String>,
    tolerance: f64,
    merge: &[String],
    accept: &[String],
    dry_run: bool,
) -> Result<(), String> {
    if std::fs::canonicalize(from).ok() == std::fs::canonicalize(into).ok() {
        return Err("the two project files are the same".into());
    }
    let mut s = open_existing(into)?;
    let prefix = prefix.unwrap_or_else(|| {
        let stem = from
            .file_stem()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_default();
        let p: String = stem
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
            .skip_while(|c| !c.is_ascii_alphanumeric())
            .take(32)
            .collect();
        if p.is_empty() { "J".into() } else { p }
    });
    let mut options = ohl_session::join::JoinOptions::new(&prefix);
    options.tolerance = tolerance;
    for m in merge {
        let (a, b) = m
            .split_once('=')
            .ok_or_else(|| format!("--merge {m}: OPEN=OTHER"))?;
        options
            .merge
            .insert((a.trim().to_owned(), b.trim().to_owned()));
    }
    options.accept = accept.iter().map(|a| a.trim().to_owned()).collect();
    let libs = s
        .line_library_all(s.current_line())
        .map_err(|e| e.to_string())?;
    let plan =
        ohl_session::join::plan(&s.export(), &libs, from, &options).map_err(|e| e.to_string())?;
    print!("{}", plan.text());
    for t in &plan.twins {
        let key = t.key();
        if !options.merge.contains(&key) {
            println!(
                "  (to make {} one shared tower: --merge {}={})",
                t.open, key.0, key.1
            );
        }
    }
    for m in &plan.libraries {
        if let ohl_session::join::Outcome::Conflict {
            accepted: false, ..
        } = m.outcome
        {
            println!("  (to accept the project's entry: --accept {})", m.key());
        }
    }
    if dry_run {
        println!("dry run: nothing written");
        return Ok(());
    }
    let (a, rev) = ohl_session::join::join(&mut s, user, &plan).map_err(|e| e.to_string())?;
    report(&a);
    s.checkpoint().map_err(|e| e.to_string())?;
    println!("revision {} \"{}\"", rev.short(), rev.message);
    Ok(())
}

/// Ids joined by commas, or "none".
fn list(ids: &[&str]) -> String {
    if ids.is_empty() {
        "none".into()
    } else {
        ids.join(", ")
    }
}

/// The plan of an import, in words.
fn print_import_plan(p: &ohl_io::import_into::ImportPlan) {
    use ohl_io::import_into::SetState;
    let words = |m: &std::collections::BTreeMap<&'static str, usize>| -> String {
        if m.is_empty() {
            return "nothing".into();
        }
        m.iter()
            .map(|(k, n)| format!("{n} {k}{}", if *n == 1 { "" } else { "s" }))
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!("mode: {}", p.mode.words());
    for (r, to) in &p.routes {
        match to {
            Some(e) => println!("route {r}: the project's route {e}"),
            None => println!("route {r}: a new route"),
        }
    }
    println!("added: {}", words(&p.added));
    println!("the same in both: {}", words(&p.identical));
    if !p.removed.is_empty() {
        let gone = |kind: &str| -> Vec<&str> {
            p.removed
                .iter()
                .filter(|r| r.kind == kind && !r.keep)
                .map(|r| r.id.as_str())
                .collect()
        };
        println!(
            "removed: structures {}; sections {}; jumpers {}",
            list(&gone("structure")),
            list(&gone("section")),
            list(&gone("jumper"))
        );
        for r in &p.removed {
            println!(
                "  {} {}: {}: {}   [{}]{}",
                r.kind,
                r.id,
                r.why,
                if r.keep { "kept" } else { "removed" },
                r.key,
                if r.fixed {
                    " (goes with its structure)"
                } else {
                    ""
                }
            );
        }
    }
    for (s, t) in &p.missing_types {
        println!(
            "structure {s}: its type {t} is in no structure type file of the project after the import"
        );
    }
    if !p.shared.is_empty() {
        println!("structures in both (kept once):");
    }
    for t in &p.shared {
        println!("  {}   [{}]: {}", t.summary(), t.key, t.resolution.words());
        let at = |x: Option<[f64; 3]>| {
            x.map_or("—".to_owned(), |p| {
                format!("({:.2}, {:.2}, {:.2})", p[0], p[1], p[2])
            })
        };
        for s in &t.sets {
            let taken = t.resolution == ohl_io::import_into::Resolution::TakeImported;
            let what = match (s.state, s.choice) {
                (SetState::OnlyExisting, _) if taken && s.kept_for.is_empty() => {
                    "the project's only: gone".to_owned()
                }
                (SetState::OnlyExisting, _) if taken => {
                    format!("the project's only: kept for {}", s.kept_for.join(", "))
                }
                (SetState::OnlyExisting, _) => "the project's only".to_owned(),
                (_, None) if taken && s.imported.is_some() => "the imported one".to_owned(),
                (SetState::Same, _) => "the same".to_owned(),
                (_, Some(c)) => match s.new_set {
                    Some(n) => format!("{} ({n})", c.words()),
                    None => c.words().to_owned(),
                },
                (_, None) => String::new(),
            };
            let apart = s
                .distance()
                .map_or(String::new(), |d| format!(", {d:.2} m apart"));
            println!(
                "    set {:>3}: project's {} imported {}{apart}: {what}   [{}]",
                s.set,
                at(s.existing),
                at(s.imported),
                s.key
            );
        }
    }
    if !p.duplicates.is_empty() {
        println!("in both with other values:");
    }
    for d in &p.duplicates {
        println!(
            "  {} {} / {} ({}): {}   [{}]",
            d.kind,
            d.existing,
            d.imported,
            d.differences.join(", "),
            d.resolution.words(),
            d.key
        );
    }
    for (k, from, to) in &p.renamed {
        println!("  {k} {from} is now {to}");
    }
    for (k, n, _) in &p.libraries {
        println!("  library file written: {k}/{n}");
    }
    for n in &p.notes {
        println!("  - {n}");
    }
    println!(
        "the merged line: {} structures, {} sections, {} jumpers, {} routes",
        p.line.structures.len(),
        p.line.sections.len(),
        p.line.jumpers.len(),
        p.line.routes.len()
    );
}

fn open(path: &Path) -> Result<Session, String> {
    Session::open(path).map_err(|e| e.to_string())
}

pub fn run(command: ProjectCommand) -> Result<(), String> {
    match command {
        ProjectCommand::Import { line, into, user } => {
            let line = ohl_line::Line::load(&line).map_err(|e| e.to_string())?;
            let mut s = open(&into)?;
            let a = s.import(&line, &user).map_err(|e| e.to_string())?;
            println!(
                "imported \"{}\": {} structures, {} sections, {} jumpers into {}",
                line.name,
                line.structures.len(),
                line.sections.len(),
                line.jumpers.len(),
                into.display()
            );
            report(&a);
        }
        ProjectCommand::ImportFrom {
            file,
            into,
            user,
            format,
            options,
            plugin,
            libraries,
            clip_in,
        } => {
            let started = std::time::Instant::now();
            let mut r = crate::io_run::registry(&plugin)?;
            let made = ohl_io::projects::create_project(
                &mut r,
                &file,
                format.as_deref(),
                &crate::io_run::options(&options)?,
                &libraries,
                &into,
                &user,
                clip_in,
            )?;
            let p = &made.project;
            for n in &p.notes {
                println!("  - {n}");
            }
            for w in p.line.system_warnings() {
                println!("  - warning: {w}");
            }
            println!(
                "created {}: {} structures, {} sections, {} jumpers, {} library files, in {:.1?}",
                made.path.display(),
                p.line.structures.len(),
                p.line.sections.len(),
                p.line.jumpers.len(),
                p.libraries.len(),
                started.elapsed()
            );
            report(&made.applied);
        }
        ProjectCommand::ImportInto {
            file,
            into,
            user,
            format,
            options,
            plugin,
            libraries,
            clip_in,
            mode,
            choose,
            routes,
            tolerance,
            dry_run,
        } => {
            let mut r = crate::io_run::registry(&plugin)?;
            let read = ohl_io::projects::read_project(
                &mut r,
                &file,
                format.as_deref(),
                &crate::io_run::options(&options)?,
                &libraries,
                clip_in,
            )?;
            let how = import_options(&mode, &choose, &routes, tolerance)?;
            import_into(&read, &into, &user, &how, dry_run)?;
        }
        ProjectCommand::Join {
            from,
            into,
            user,
            prefix,
            tolerance,
            merge,
            accept,
            dry_run,
        } => join(
            &from, &into, &user, prefix, tolerance, &merge, &accept, dry_run,
        )?,
        ProjectCommand::ImportFile {
            file,
            into,
            user,
            format,
            options,
            plugin,
        } => {
            let mut r = crate::io_run::registry(&plugin)?;
            let (a, line) = ohl_io::neutral::import_into_project(
                &mut r,
                &file,
                format.as_deref(),
                &crate::io_run::options(&options)?,
                &into,
                &user,
            )?;
            println!(
                "read {}: {} structures, {} sections, {} routes into {}",
                file.display(),
                line.structures.len(),
                line.sections.len(),
                line.alignment_views().len(),
                into.display()
            );
            report(&a);
        }
        ProjectCommand::Export { project, out } => {
            let s = open_read_only(&project)?;
            if !s.has_line() {
                return Err("the project holds no line".into());
            }
            ohl_files::write_whole(&out, s.export().to_json().as_bytes())
                .map_err(|e| format!("{}: {e}", out.display()))?;
            println!("wrote {}", out.display());
        }
        ProjectCommand::Apply {
            project,
            user,
            command,
            solve,
            library,
            temperature,
        } => {
            let text = match command.strip_prefix('@') {
                Some(file) => std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?,
                None => command,
            };
            let command: Command =
                serde_json::from_str(&text).map_err(|e| format!("command: {e}"))?;
            let s = open(&project)?;
            if !solve {
                let mut s = s;
                report(&s.apply(&user, command).map_err(|e| e.to_string())?);
                return Ok(());
            }
            let given = GivenLibraries {
                cables: library.as_deref(),
                ..Default::default()
            };
            let read = |line: &ohl_line::Line| -> Result<_, String> {
                // (Their folder is there until they are read.)
                let libs = Libraries::resolve(&project, given)?;
                let library = crate::wires::load(&libs.cables)?;
                let mut types =
                    ohl_session::libraries::read(line, &libs.structures, &libs.insulators)?;
                // (The first structure on a type may be the command's.)
                if types.0.is_empty() && text.contains("\"type\"") {
                    types.0 = ohl_structures::StructureLibrary::load_dir(&libs.structures)
                        .map_err(|e| e.to_string())?;
                }
                Ok((library, types))
            };
            let (library, types) = read(s.line())?;
            let case = ohl_weather::WeatherCase::still(
                "state",
                ohl_core::units::Temperature::from_celsius(temperature),
            );
            let started = std::time::Instant::now();
            let mut live = ohl_session::Live::with_types(s, library, types, &case);
            let full = started.elapsed();
            let started = std::time::Instant::now();
            let (applied, update) = live.apply(&user, command).map_err(|e| e.to_string())?;
            let incremental = started.elapsed();
            report(&applied);
            // A library file changed: every section may hang on it.
            if (applied.objects.iter()).any(|(k, _)| *k == ohl_session::Kind::Library) {
                let (library, types) = read(live.session().line())
                    .map_err(|e| format!("the command is applied; its libraries: {e}"))?;
                live = live.on_libraries(library, types);
                println!("  a library changed: every section solved again on it");
            }
            if let Some(why) = live.unread() {
                println!("  solved without the structure types and insulator assemblies: {why}");
            }
            let not_solved = live.not_solved();
            let failed = not_solved.len();
            println!(
                "full solve of {} sections: {full:.1?}; after the command: {} re-solved, {} kept, {} dropped, {} jumpers in {incremental:.1?} (command, log and solve){}",
                update.solved + update.kept,
                update.solved,
                update.kept,
                update.dropped,
                update.jumpers,
                if failed > 0 {
                    format!("; {failed} sections fail to solve")
                } else {
                    String::new()
                }
            );
            for (section, why) in not_solved {
                println!("  section {section} not solved: {why}");
            }
        }
        ProjectCommand::Delete {
            project,
            user,
            kind,
            id,
            confirm,
        } => {
            let kind: ohl_session::Kind =
                serde_json::from_value(serde_json::Value::String(kind.clone())).map_err(|_| {
                    format!("unknown kind \"{kind}\" (structure, section, jumper, route)")
                })?;
            let mut s = open(&project)?;
            match s.apply(&user, Command::Delete { kind, id, confirm }) {
                Ok(a) => report(&a),
                Err(ohl_session::SessionError::NeedsConfirmation(i)) => {
                    println!("Deleting {} {} would also affect:", i.kind.as_str(), i.id);
                    for (title, items) in i.groups() {
                        if !items.is_empty() {
                            println!("  {title}:");
                            for x in items {
                                println!("    - {x}");
                            }
                        }
                    }
                    println!(
                        "Nothing was changed. Repeat with --confirm to apply all of this (it is logged and can be undone)."
                    );
                    return Err("confirmation needed".into());
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        ProjectCommand::Undo { project, user } => {
            report(&open(&project)?.undo(&user).map_err(|e| e.to_string())?);
        }
        ProjectCommand::Redo { project, user } => {
            report(&open(&project)?.redo(&user).map_err(|e| e.to_string())?);
        }
        ProjectCommand::Rollback {
            project,
            user,
            seq,
            after,
        } => {
            let mut s = open(&project)?;
            if after {
                match s.rollback_after(&user, seq).map_err(|e| e.to_string())? {
                    Some(a) => report(&a),
                    None => println!("nothing to roll back"),
                }
            } else {
                report(&s.rollback(&user, seq).map_err(|e| e.to_string())?);
            }
        }
        ProjectCommand::Tiles { project, level } => tiles(&project, level)?,
        ProjectCommand::Query {
            project,
            area,
            tile,
        } => query(&project, area.as_deref(), tile.as_deref())?,
        ProjectCommand::Notes { project, set, user } => {
            use ohl_reports::project_notes::{FILE, KIND, of_files, write};
            let (Some(file), Some(user)) = (set, user) else {
                let s = open_read_only(&project)?;
                let kept = s.library_files(KIND).map_err(|e| e.to_string())?;
                match of_files(&kept)? {
                    t if t.is_empty() => println!("no notes"),
                    t => println!("{t}"),
                }
                return Ok(());
            };
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let mut s = open_existing(&project)?;
            if text.trim().is_empty() {
                s.delete_library_file(&user, KIND, FILE)
                    .map_err(|e| e.to_string())?;
                println!("notes removed");
            } else {
                s.put_library_file(&user, KIND, FILE, &write(&text))
                    .map_err(|e| e.to_string())?;
                println!("notes kept in the project");
            }
        }
        ProjectCommand::Log { project } => {
            let s = open_read_only(&project)?;
            println!(
                "{:>5}  {:<24} {:<10} {:<9} {:<22} objects",
                "seq", "time (UTC)", "user", "entry", "state"
            );
            for e in s.log().map_err(|e| e.to_string())? {
                let state = match (e.undoes, e.undone_by) {
                    (_, Some(by)) => format!("reversed by {by}"),
                    (Some(u), None) => format!("reverses {u}"),
                    (None, None) => String::new(),
                };
                let objects: Vec<String> = e
                    .objects
                    .iter()
                    .take(6)
                    .map(|(k, id)| {
                        format!(
                            "{}:{id}",
                            serde_json::to_value(k).unwrap().as_str().unwrap_or("")
                        )
                    })
                    .collect();
                println!(
                    "{:>5}  {:<24} {:<10} {:<9} {:<22} {}{}",
                    e.seq,
                    e.time,
                    e.user,
                    e.kind,
                    state,
                    objects.join(" "),
                    if e.objects.len() > 6 {
                        format!(" … ({} objects)", e.objects.len())
                    } else {
                        String::new()
                    }
                );
                if let Some(note) = &e.note {
                    println!("{:>7}{note}", "");
                }
            }
        }
        ProjectCommand::WorkingSet {
            project,
            user,
            routes,
            every,
        } => working_set(&project, &user, &routes, every)?,
        ProjectCommand::ImportHeightModel(a) => crate::height_run::run(&a)?,
        ProjectCommand::Versions(c) => crate::versions::run(c)?,
        ProjectCommand::User {
            project,
            by,
            name,
            role,
        } => {
            let s = open(&project)?;
            s.set_user(&by, &name, Role::parse(&role).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            for (n, r) in s.users().map_err(|e| e.to_string())? {
                println!("{n}: {r:?}");
            }
        }
    }
    Ok(())
}

/// `ohl project working-set`: `user`'s working set made `routes`, taken
/// away (`every`), or left as it is (neither: the file is only read);
/// then shown.
fn working_set(path: &Path, user: &str, routes: &[String], every: bool) -> Result<(), String> {
    let session = if routes.is_empty() && !every {
        open_read_only(path)?
    } else {
        let mut s = open_existing(path)?;
        let set = (!every).then(|| routes.iter().cloned().collect());
        s.set_working_set(user, set).map_err(|e| e.to_string())?;
        s.checkpoint().map_err(|e| e.to_string())?;
        s
    };
    if session.role(user).map_err(|e| e.to_string())?.is_none() {
        return Err(format!("{user} has no role in this project"));
    }
    let all = session.line().routes.len();
    match session.working_set(user) {
        None => println!("{user}: every route ({all}), no working set"),
        Some(set) => {
            println!("{user}: working set of {} of {all} route(s)", set.len());
            for id in set {
                let name = session
                    .line()
                    .routes
                    .iter()
                    .find(|r| r.id == *id)
                    .map_or("", |r| r.name.as_str());
                if name.is_empty() || name == id {
                    println!("  {id}");
                } else {
                    println!("  {id} ({name})");
                }
            }
        }
    }
    Ok(())
}

/// Whether `path` names a project file (`.ohl`).
pub fn is_project(path: &Path) -> bool {
    ohl_core::files::is_project_file(path)
}

/// Opens an existing project file to read it (one that is missing is not
/// created). Opening upgrades a project file of an older build, as the
/// desktop application does.
pub fn open_existing(path: &Path) -> Result<Session, String> {
    if !path.is_file() {
        return Err(format!("{}: no such project file", path.display()));
    }
    Session::open(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Opens an existing project file to read it only (decided 2026-11-15:
/// every command that only reads or computes): read-only, nothing written
/// — its bytes and modification time unchanged, no `-wal` or `-shm` made
/// beside it; an older build's file is upgraded in memory only
/// ([`Session::open_read_only`]).
pub fn open_read_only(path: &Path) -> Result<Session, String> {
    if !path.is_file() {
        return Err(format!("{}: no such project file", path.display()));
    }
    Session::open_read_only(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The library kinds a project keeps with its line (as the desktop
/// application's `PROJECT_LIBRARIES`), each written to its folder of the
/// working copies: poles, structure models and load tables go with the
/// structure types, bolt libraries into `Bolts/`, the plugins' parameter
/// files into `Plugins/`, the foundations into `Foundations/`, the grounds
/// into `Grounds/` and the foundation parts into `FoundationParts/` beside
/// them.
const PROJECT_LIBRARY_KINDS: [(&str, &str); 21] = [
    ("cables", "cables"),
    ("structures", "structures"),
    ("insulators", "insulators"),
    ("weather", "weather"),
    ("loadcases", "loadcases"),
    ("rules", "rules"),
    ("galloping", "galloping"),
    ("ambient", "ambient"),
    ("costs", "costs"),
    ("poles", "structures"),
    ("femodels", "structures"),
    ("sections", "sections"),
    ("bolts", "structures/Bolts"),
    ("field-plans", "field-plans"),
    ("parts", "parts"),
    ("loads", "structures"),
    ("plugin-parameters", "structures/Plugins"),
    ("foundations", "structures/Foundations"),
    ("grounds", "structures/Grounds"),
    ("foundation-parts", "structures/FoundationParts"),
    (ohl_reports::project_notes::KIND, "project-notes"),
];

/// The libraries given on the command line (`None`: not given).
#[derive(Default, Clone, Copy)]
pub struct GivenLibraries<'a> {
    /// `--library`: the wire library.
    pub cables: Option<&'a Path>,
    /// `--structures`.
    pub structures: Option<&'a Path>,
    /// `--insulators`.
    pub insulators: Option<&'a Path>,
    /// `--sections`.
    pub sections: Option<&'a Path>,
}

/// The libraries a command reads for a line: for a project file, those
/// it keeps with its current line (as the desktop application reads
/// them), written to a working folder that is removed when this is
/// dropped; a library given on the command line wins, and a kind the
/// project does not hold is looked up as for a line file (the shipped
/// wire and insulator libraries, the `Structures` and `Sections` folders
/// next to the file). Nothing is written to the project file.
pub struct Libraries {
    /// The working folder of the project's files (removed on drop).
    work: Option<PathBuf>,
    /// Wire library (file or folder).
    pub cables: PathBuf,
    /// Structure type folder.
    pub structures: PathBuf,
    /// Insulator assembly folder.
    pub insulators: PathBuf,
    /// Cross-section library, if any.
    pub sections: Option<PathBuf>,
    /// Where each came from, one line per kind: "cables: the project's
    /// (2 files)".
    pub sources: Vec<String>,
}

impl Drop for Libraries {
    fn drop(&mut self) {
        if let Some(w) = &self.work {
            let _ = std::fs::remove_dir_all(w);
        }
    }
}

/// "1 file", "2 files".
fn files(n: usize) -> String {
    format!("{n} file{}", if n == 1 { "" } else { "s" })
}

/// Says that library `kind` is the one given, `path`, and not the `n` files
/// the project holds: on the standard error, once in a run (as
/// [`crate::wires::say_left_out`]).
fn say_not_the_projects(kind: &str, path: &Path, n: usize) {
    use std::collections::BTreeSet;
    static SAID: std::sync::Mutex<BTreeSet<String>> = std::sync::Mutex::new(BTreeSet::new());
    let said = format!(
        "note: {kind}: {} taken, not the project's own ({})",
        path.display(),
        files(n)
    );
    let mut before = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if before.insert(said.clone()) {
        eprintln!("{said}");
    }
}

impl Libraries {
    /// The libraries of `file` (a line or project file) with those given.
    pub fn resolve(file: &Path, given: GivenLibraries) -> Result<Self, String> {
        use ohl_core::files::shipped_library;
        let mut stored: Vec<(&str, usize)> = Vec::new();
        let mut work = None;
        if is_project(file) {
            let session = open_read_only(file)?;
            let mut held = Vec::new();
            for (kind, folder) in PROJECT_LIBRARY_KINDS {
                // C3's question 16: the routes' own entries beside the
                // model's files (read under their qualified ids).
                let f = session
                    .engine_library_files(kind)
                    .map_err(|e| e.to_string())?;
                if !f.is_empty() {
                    stored.push((kind, f.len()));
                    held.push((folder, f));
                }
            }
            if !held.is_empty() {
                let dir = working_folder(file)?;
                // Removed on drop from here on, also when writing fails.
                work = Some(dir.clone());
                let write = || -> Result<(), String> {
                    for (folder, f) in &held {
                        let d = dir.join(folder);
                        std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
                        for (name, text) in f {
                            if !ohl_session::safe_file_name(name) {
                                return Err(format!(
                                    "library file \"{name}\": not a plain file name"
                                ));
                            }
                            std::fs::write(d.join(name), text)
                                .map_err(|e| format!("{}: {e}", d.join(name).display()))?;
                        }
                    }
                    Ok(())
                };
                if let Err(e) = write() {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(e);
                }
            }
        }
        let held = |kind: &str| stored.iter().find(|(k, _)| *k == kind).map(|(_, n)| *n);
        let mut sources = Vec::new();
        let project = |kind: &str| -> Option<(PathBuf, String)> {
            let n = held(kind)?;
            let dir = work.as_ref()?.join(kind);
            Some((dir, format!("{kind}: the project's ({})", files(n))))
        };
        let given_text =
            |kind: &str, p: &Path, flag: &str| format!("{kind}: {} ({flag})", p.display());
        let (cables, line) = match (given.cables, project("cables")) {
            (Some(p), _) => (p.to_path_buf(), given_text("cables", p, "--library")),
            (None, Some(x)) => x,
            (None, None) => {
                let p = shipped_library("cables");
                let t = format!("cables: {} (shipped)", p.display());
                (p, t)
            }
        };
        sources.push(line);
        let (structures, line) = match (given.structures, project("structures")) {
            (Some(p), _) => (p.to_path_buf(), given_text("structures", p, "--structures")),
            (None, Some((dir, mut t))) => {
                // Poles, structure models, load tables, bolts, the plugins'
                // parameter files, foundations, their parts and grounds
                // beside them.
                for kind in [
                    "poles",
                    "femodels",
                    "loads",
                    "bolts",
                    "plugin-parameters",
                    "foundations",
                    "grounds",
                    "foundation-parts",
                ] {
                    if let Some(n) = held(kind) {
                        t.push_str(&format!(", {kind} {}", files(n)));
                    }
                }
                (dir, t)
            }
            (None, None) => {
                let p = structures_dir(file, None);
                let t = format!("structures: {} (next to the file)", p.display());
                (p, t)
            }
        };
        sources.push(line);
        let (insulators, line) = match (given.insulators, project("insulators")) {
            (Some(p), _) => (p.to_path_buf(), given_text("insulators", p, "--insulators")),
            (None, Some(x)) => x,
            (None, None) => {
                let p = shipped_library("insulators");
                let t = format!("insulators: {} (shipped)", p.display());
                (p, t)
            }
        };
        sources.push(line);
        let (sections, line) = match (given.sections, project("sections")) {
            (Some(p), _) => (
                Some(p.to_path_buf()),
                given_text("sections", p, "--sections"),
            ),
            (None, Some((dir, t))) => (Some(dir), t),
            (None, None) => match file.parent().map(|d| d.join("Sections")) {
                Some(d) if d.is_dir() => {
                    let t = format!("sections: {} (next to the file)", d.display());
                    (Some(d), t)
                }
                _ => (None, "sections: none".to_owned()),
            },
        };
        sources.push(line);
        for (kind, option) in [
            ("cables", given.cables),
            ("structures", given.structures),
            ("insulators", given.insulators),
            ("sections", given.sections),
        ] {
            if let (Some(p), Some(n)) = (option, held(kind)) {
                say_not_the_projects(kind, p, n);
            }
        }
        Ok(Libraries {
            work,
            cables,
            structures,
            insulators,
            sections,
            sources,
        })
    }

    /// The folder of the project's own files of library `kind` (its
    /// working copies), when the project holds any.
    pub fn kind_folder(&self, kind: &str) -> Option<PathBuf> {
        let folder = PROJECT_LIBRARY_KINDS
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, f)| *f)?;
        let dir = self.work.as_ref()?.join(folder);
        dir.is_dir().then_some(dir)
    }

    /// A file named on the command line: the path when it exists, else
    /// the project's own file of `kind` of that name (its working copy);
    /// with "(the project's)" when it is one.
    pub fn named(&self, kind: &str, given: &Path) -> (PathBuf, bool) {
        if !given.exists()
            && let (Some(work), Some(name)) = (&self.work, given.file_name())
        {
            let own = work.join(kind).join(name);
            if own.is_file() {
                return (own, true);
            }
        }
        (given.to_path_buf(), false)
    }

    /// Whether `p` is a working copy of one of the project's files.
    pub fn is_working_copy(&self, p: &Path) -> bool {
        self.work.as_ref().is_some_and(|w| p.starts_with(w))
    }

    /// A file for the summary: "NAME (the project's)" for a working copy
    /// of one of the project's files, else its path.
    pub fn describe(&self, p: &Path) -> String {
        match (&self.work, p.file_name()) {
            (Some(w), Some(name)) if p.starts_with(w) => {
                format!("{} (the project's)", name.to_string_lossy())
            }
            _ => p.display().to_string(),
        }
    }

    /// The project's first file of `kind` (its working copy), if it holds
    /// one.
    pub fn first(&self, kind: &str) -> Option<PathBuf> {
        let dir = self.work.as_ref()?.join(kind);
        let mut f: Vec<PathBuf> = std::fs::read_dir(dir)
            .ok()?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.is_file())
            .collect();
        f.sort();
        f.into_iter().next()
    }

    /// [`Libraries::print`] for a project file, whose own libraries are read;
    /// for a line file nothing.
    pub fn print_project(&self, file: &Path, kinds: &[&str]) {
        if is_project(file) {
            self.print(kinds);
        }
    }

    /// Prints where each library came from.
    pub fn print(&self, kinds: &[&str]) {
        println!("libraries:");
        for s in &self.sources {
            if kinds.iter().any(|k| s.starts_with(&format!("{k}:"))) {
                println!("  {s}");
            }
        }
    }
}

/// A new working folder for the libraries of project `file`, which nobody
/// else may enter.
fn working_folder(file: &Path) -> Result<PathBuf, String> {
    let stem = file
        .file_stem()
        .map_or("project".into(), |s| s.to_string_lossy().into_owned());
    ohl_io::own_folder(&format!("ohl-cli-libraries-{stem}-")).map(tempfile::TempDir::keep)
}

/// Loads a line from a line file or a project file (`.ohl`).
pub fn load_line(path: &Path) -> Result<ohl_line::Line, String> {
    if is_project(path) {
        let s = open_read_only(path)?;
        if !s.has_line() {
            return Err(format!("{}: the project holds no line", path.display()));
        }
        Ok(s.export())
    } else {
        ohl_line::Line::load(path).map_err(|e| e.to_string())
    }
}

/// The structure type folder of `ohl line` and `ohl zones`: given, else
/// the `Structures` folder next to the line or project file.
pub fn structures_dir(file: &Path, given: Option<&Path>) -> PathBuf {
    match given {
        Some(d) => d.to_path_buf(),
        None => file.parent().unwrap_or(Path::new(".")).join("Structures"),
    }
}

/// Loads a line from a line or project file ([`load_line`]) with its typed
/// structures resolved from the structure types of `structures` and the
/// insulator assemblies of `insulators` (the structure types read only when
/// a structure has a type; the insulators always: they give the strings
/// without their own their weight, stiffness and wind area, as in the app);
/// the structure types read.
pub fn load_resolved(
    file: &Path,
    structures: &Path,
    insulators: &Path,
) -> Result<(ohl_line::Line, ohl_structures::StructureLibrary), String> {
    let line = load_line(file)?;
    // Resolved also without typed structures, as the app does: the strings'
    // weights, stiffnesses and wind areas come from their insulators.
    let (types, assemblies) = ohl_session::libraries::read(&line, structures, insulators)?;
    let line = line
        .resolve(&types, &assemblies)
        .map_err(|e| e.to_string())?;
    Ok((line, types))
}

/// `bodies` with those of the structures of `line` that choose their legs
/// one by one (decided 2026-12-13, O30.4: the type's model read with the
/// legs, `drawn::Bodies::with_legs`), as OHL-Design keeps them; the
/// members' profiles from `sections`. A line without legs chosen: `bodies`
/// as they are (nothing read; one look at each structure).
pub fn bodies_with_legs(
    bodies: ohl_structures_fe::drawn::Bodies,
    line: &ohl_line::Line,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
) -> ohl_structures_fe::drawn::Bodies {
    let versions = ohl_loads::route_types::TypeVersions::of(line);
    let wanted: std::collections::BTreeSet<ohl_structures_fe::drawn::LegKey> = line
        .structures
        .iter()
        .filter(|s| !s.legs.is_empty())
        .filter_map(|s| {
            Some((
                versions.type_of(s)?.to_owned(),
                s.extension.clone(),
                s.legs.clone(),
            ))
        })
        .collect();
    if wanted.is_empty() {
        return bodies;
    }
    bodies.with_legs(types, sections, &wanted)
}

fn kind_name(k: Kind) -> &'static str {
    k.as_str()
}

/// `ohl project tiles`.
fn tiles(path: &Path, level: i8) -> Result<(), String> {
    use ohl_core::grid::{Bounds, Grid, Tile};
    use std::collections::BTreeMap;
    if !(Grid::MIN_LEVEL..=Grid::MAX_LEVEL).contains(&level) {
        return Err(format!(
            "level {level}: from {} to {}",
            Grid::MIN_LEVEL,
            Grid::MAX_LEVEL
        ));
    }
    let started = std::time::Instant::now();
    let s = open_read_only(path)?;
    let grid = *s.grid();
    let homes = s.home_tiles();
    let mut by_level: BTreeMap<i8, usize> = BTreeMap::new();
    for (t, kinds) in &homes {
        *by_level.entry(t.level).or_default() += kinds.values().sum::<usize>();
    }
    println!(
        "grid: {} m tiles at level 0; level {level}: {} m",
        grid.size,
        grid.tile_size(level)
    );
    println!(
        "objects by home level: {}",
        by_level
            .iter()
            .map(|(l, n)| format!("{l}: {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    // Objects touching each tile of the level.
    let all = ohl_session::spatial::object_bounds(s.line());
    // Per tile: objects by kind, points by cloud.
    type Row = (BTreeMap<Kind, usize>, Vec<(String, u64)>);
    let mut rows: BTreeMap<Tile, Row> = BTreeMap::new();
    if let Some(extent) = all.values().copied().reduce(|a, b| a.union(&b)) {
        let range = grid.covering(&extent, level);
        if range.len() > 100_000 {
            return Err(format!(
                "{} tiles at level {level}: choose a coarser level",
                range.len()
            ));
        }
        // Tiles touched by an object (the line's own alignment, `meta`,
        // spans the whole line and is not listed).
        for (_, b) in all.iter().filter(|((k, _), _)| *k != Kind::Meta) {
            for t in grid.covering(b, level).tiles() {
                rows.entry(t).or_default();
            }
        }
        for (t, row) in rows.iter_mut() {
            for (k, _, _) in s.objects_in(&grid.bounds(t)).map_err(|e| e.to_string())? {
                *row.0.entry(k).or_default() += 1;
            }
        }
    }
    // Stored point clouds in the same file.
    let store = ohl_pointcloud::Store::open_read_only(path).map_err(|e| e.to_string())?;
    let clouds = store.clouds().map_err(|e| e.to_string())?;
    for c in &clouds {
        let counts = store.tiles(c, &grid, level).map_err(|e| e.to_string())?;
        if !counts.exact {
            println!(
                "point cloud {}: {} m chunks do not nest in {} m tiles (counted by chunk centre)",
                c.name,
                c.chunk_size,
                grid.tile_size(level)
            );
        }
        for (t, n) in counts.tiles {
            rows.entry(t).or_default().1.push((c.name.clone(), n));
        }
    }
    store.unchanged().map_err(|e| e.to_string())?;
    let kinds = [Kind::Structure, Kind::Section, Kind::Jumper, Kind::Route];
    print!("  {:<20} {:>16} {:>16}", "tile", "x min", "y min");
    for k in kinds {
        print!(" {:>10}", format!("{}s", kind_name(k)));
    }
    if !clouds.is_empty() {
        print!("  points");
    }
    println!();
    for (t, (objects, points)) in &rows {
        let b: Bounds = grid.bounds(t);
        print!(
            "  {:<20} {:>16.1} {:>16.1}",
            t.to_string(),
            b.min[0],
            b.min[1]
        );
        for k in kinds {
            print!(" {:>10}", objects.get(&k).copied().unwrap_or(0));
        }
        for (name, n) in points {
            print!("  {name}: {n}");
        }
        println!();
    }
    println!("{} tiles in {:.1?}", rows.len(), started.elapsed());
    Ok(())
}

/// `ohl project query`.
fn query(path: &Path, area: Option<&str>, tile: Option<&str>) -> Result<(), String> {
    use ohl_core::grid::{Bounds, Tile};
    let s = open_read_only(path)?;
    let area = match (area, tile) {
        (Some(text), _) => {
            let v: Vec<f64> = text
                .split(',')
                .map(|x| x.trim().parse::<f64>())
                .collect::<Result<_, _>>()
                .map_err(|_| format!("--area \"{text}\": use XMIN,YMIN,XMAX,YMAX"))?;
            let [x0, y0, x1, y1] = v[..] else {
                return Err(format!("--area \"{text}\": use XMIN,YMIN,XMAX,YMAX"));
            };
            Bounds::new([x0, y0], [x1, y1])
        }
        (None, Some(key)) => s.grid().bounds(&Tile::parse(key)?),
        (None, None) => return Err("give --area or --tile".into()),
    };
    let started = std::time::Instant::now();
    let found = s.objects_in(&area).map_err(|e| e.to_string())?;
    let elapsed = started.elapsed();
    println!(
        "area {:.1},{:.1} – {:.1},{:.1}: {} objects ({elapsed:.1?})",
        area.min[0],
        area.min[1],
        area.max[0],
        area.max[1],
        found.len()
    );
    println!(
        "  {:<10} {:<20} {:<16} plan bounds",
        "kind", "id", "home tile"
    );
    for (k, id, e) in found {
        let b = e.bounds;
        println!(
            "  {:<10} {:<20} {:<16} {:.1},{:.1} – {:.1},{:.1}",
            kind_name(k),
            id,
            e.tile.to_string(),
            b.min[0],
            b.min[1],
            b.max[0],
            b.max[1]
        );
    }
    Ok(())
}
