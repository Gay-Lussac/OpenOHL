// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl parts`: the bill of parts of a line from a parts library
//! (`.ohlparts`, roadmap O31): per part over the line, a route or chosen
//! structures; every row traceable to its structure, type or insulator
//! assembly and the assemblies it came through. With `--against`, the
//! difference with another line (as built): each structure's status and
//! what is ordered, dismantled, re-used or kept (O31 part 2).

use std::path::{Path, PathBuf};

use ohl_bom::parts::{PARTS_FILE_EXTENSION, PartsBill, PartsLibrary, parts_bill, quantity_text};
use ohl_bom::parts_status::{DifferenceBill, Status, Tolerance, difference};

/// Arguments of `ohl parts`.
#[derive(clap::Args)]
pub struct PartsArgs {
    /// Line file (.ohl.json) or project file (.ohl).
    file: PathBuf,
    /// Parts library: a .ohlparts file or a folder of them (default: the
    /// project's own, else the .ohlparts files next to the line).
    #[arg(long)]
    parts: Option<PathBuf>,
    /// Structure type directory (.ohls) (default: the project's, else the
    /// `Structures` folder next to the line).
    #[arg(long)]
    structures: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli) (default: the
    /// project's, else the shipped libraries/insulators).
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// Only the structures of this route (a structure on several routes is
    /// in each route's bill).
    #[arg(long, conflicts_with = "structure")]
    route: Option<String>,
    /// Only this structure (repeatable).
    #[arg(long)]
    structure: Vec<String>,
    /// Print the parts structure by structure (else the totals per part);
    /// with --against each structure's status and what is done with its
    /// parts.
    #[arg(long)]
    per_structure: bool,
    /// Write every row as CSV: one per part on a structure and its source
    /// (the type, its extension or an insulator assembly, the assemblies it
    /// came through), the parts' keys in `key:<name>` columns; with
    /// --against each row's status and action too.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write the totals per part as CSV, the parts' keys in `key:<name>`
    /// columns; with --against per action (order, dismantle, re-use, keep)
    /// and part.
    #[arg(long)]
    totals_csv: Option<PathBuf>,
    /// Write the exchange file (JSON, format ohl-parts-bill version 2): the
    /// scope, the line and library it is made from, totals, rows and notes;
    /// with --against the comparison beside them (every status of the
    /// scope, whatever --status keeps).
    #[arg(long)]
    json: Option<PathBuf>,
    /// Compare with another line, as built: a project line, tag or
    /// revision of the project, or a line or project file. Each
    /// structure's status (new, existing, moved, type changed, removed) and
    /// what is done with each part (order, dismantle, re-use, keep).
    #[arg(long)]
    against: Option<String>,
    /// With --against: structures this far apart (horizontally, m) or
    /// closer stand at the same place — the same id further apart moved, a
    /// structure whose id the other line lacks matched with the one there.
    #[arg(long, default_value_t = Tolerance::default().place_m, requires = "against")]
    tolerance: f64,
    /// With --against: turned by more than this (degrees): moved.
    #[arg(long, default_value_t = Tolerance::default().angle_deg, requires = "against")]
    angle_tolerance: f64,
    /// With --against: only the structures of this status (repeatable):
    /// new, existing, moved, type-changed, removed.
    #[arg(long, requires = "against")]
    status: Vec<String>,
    /// With --against: write each structure's status as CSV.
    #[arg(long, requires = "against")]
    statuses_csv: Option<PathBuf>,
}

/// The parts library: given, else the project's working copies, else the
/// files next to the line.
pub fn library(
    file: &Path,
    given: Option<&Path>,
    libs: &crate::project::Libraries,
) -> Result<(PartsLibrary, String), String> {
    if let Some(p) = given {
        return Ok((PartsLibrary::load(p)?, format!("{} (--parts)", p.display())));
    }
    if let Some(dir) = libs.kind_folder(ohl_bom::parts::KIND) {
        return Ok((PartsLibrary::load(&dir)?, "the project's".to_owned()));
    }
    let next = file.parent().unwrap_or(Path::new("."));
    let lib = PartsLibrary::load(next)?;
    if lib.files.is_empty() {
        return Err(format!(
            "no parts library: give --parts (a .{PARTS_FILE_EXTENSION} file or a folder), keep \
             one in the project, or put one next to the line"
        ));
    }
    Ok((lib, format!("{} (next to the line)", next.display())))
}

/// `ohl parts`.
pub fn parts(args: &PartsArgs) -> Result<(), String> {
    let libs = crate::project::Libraries::resolve(
        &args.file,
        crate::project::GivenLibraries {
            cables: None,
            structures: args.structures.as_deref(),
            insulators: args.insulators.as_deref(),
            sections: None,
        },
    )?;
    let mut line = crate::project::load_line(&args.file)?;
    if ohl_session::libraries::needed(&line) {
        libs.print(&["structures", "insulators"]);
        let types = ohl_structures::StructureLibrary::load_dir(&libs.structures)
            .map_err(|e| e.to_string())?;
        let ins = ohl_structures::InsulatorLibrary::load_dir(&libs.insulators)
            .map_err(|e| e.to_string())?;
        line = line.resolve(&types, &ins).map_err(|e| e.to_string())?;
    }
    let (library, from) = library(&args.file, args.parts.as_deref(), &libs)?;
    println!("parts: {from}: {}", library.files.join(", "));
    for m in library.missing_references() {
        println!("parts library: {m}");
    }
    let bill = parts_bill(&line, &library);
    let compared = match &args.against {
        Some(target) => {
            let tol = Tolerance {
                place_m: args.tolerance,
                angle_deg: args.angle_tolerance,
            };
            tol.check()?;
            let started = std::time::Instant::now();
            let other = compared_line(args, target, &libs, &library)?;
            for n in &other.said {
                println!("{}: {n}", other.name);
            }
            let theirs = parts_bill(&other.line, &other.library);
            let d = difference(&line, &bill, &other.line, &theirs, &other.name, tol);
            println!(
                "compared with {} in {:.1?} (read and resolved, no solve)",
                other.name,
                started.elapsed()
            );
            Some(d)
        }
        None => None,
    };
    let (bill, compared) = scoped(args, &line, bill, compared)?;
    match &compared {
        Some(d) => {
            let statuses = args
                .status
                .iter()
                .map(|s| {
                    Status::parse(s).ok_or_else(|| {
                        format!("--status {s}: give new, existing, moved, type-changed or removed")
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let shown = if statuses.is_empty() {
                d.clone()
            } else {
                d.only_statuses(&statuses)
            };
            if args.per_structure {
                print_statuses(&shown);
            } else {
                print!("{}", shown.text());
            }
            write_outputs(args, &bill, Some((d, &shown)))
        }
        None => {
            if args.per_structure {
                print_per_structure(&bill);
            } else {
                print!("{}", bill.text());
            }
            write_outputs(args, &bill, None)
        }
    }
}

/// The bills of the route or the structures given.
fn scoped(
    args: &PartsArgs,
    line: &ohl_line::Line,
    bill: PartsBill,
    compared: Option<DifferenceBill>,
) -> Result<(PartsBill, Option<DifferenceBill>), String> {
    if let Some(route) = &args.route {
        if !line.alignment_views().iter().any(|r| r.id == *route) {
            return Err(format!("--route {route}: no such route"));
        }
        return Ok((
            bill.for_route(line, route),
            compared.map(|d| d.for_route(route)),
        ));
    }
    if !args.structure.is_empty() {
        for s in &args.structure {
            let theirs = compared.as_ref().is_some_and(|d| {
                d.structures
                    .iter()
                    .any(|x| x.structure == *s || x.compared.as_deref() == Some(s))
            });
            if line.structure(s).is_none() && !theirs {
                return Err(format!("--structure {s}: no such structure"));
            }
        }
        return Ok((
            bill.for_structures(&args.structure),
            compared.map(|d| d.for_structures(&args.structure)),
        ));
    }
    Ok((bill, compared))
}

fn print_per_structure(bill: &PartsBill) {
    let mut last = String::new();
    for (s, t) in bill.per_structure() {
        if s != last {
            println!("{s}:");
            last = s;
        }
        println!(
            "  {:<20} {:>12} {:<5} {}",
            t.part,
            quantity_text(t.quantity),
            t.unit,
            t.description
        );
    }
    for n in &bill.notes {
        println!("note: {}", n.text);
    }
}

/// Each structure's status and what is done with its parts.
fn print_statuses(d: &DifferenceBill) {
    println!("{}", d.counts_text());
    for s in &d.structures {
        println!("{}: {}", s.structure, s.words(d.tolerance));
        for r in d.rows.iter().filter(|r| r.structure == s.structure) {
            println!(
                "  {:<9} {:<20} {:>12} {:<5} {}",
                r.action.words(),
                r.part,
                quantity_text(r.quantity),
                r.unit,
                r.source
            );
        }
    }
    for n in &d.notes {
        println!("note: {}", n.text);
    }
}

/// Writes the files asked for: the bill's, or the difference's (`shown`:
/// the statuses kept), the exchange file holding the comparison of every
/// status (`all`).
fn write_outputs(
    args: &PartsArgs,
    bill: &PartsBill,
    compared: Option<(&DifferenceBill, &DifferenceBill)>,
) -> Result<(), String> {
    let write = |path: &Path, text: String| -> Result<(), String> {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
        Ok(())
    };
    if let Some(p) = &args.csv {
        write(
            p,
            compared.map_or_else(|| bill.rows_csv(), |(_, s)| s.rows_csv()),
        )?;
    }
    if let Some(p) = &args.totals_csv {
        write(
            p,
            compared.map_or_else(|| bill.totals_csv(), |(_, s)| s.totals_csv()),
        )?;
    }
    if let (Some(p), Some((_, s))) = (&args.statuses_csv, compared) {
        write(p, s.structures_csv())?;
    }
    if let Some(p) = &args.json {
        let x = bill.exchange_with(compared.map(|(all, _)| all));
        let text = serde_json::to_string_pretty(&x).map_err(|e| e.to_string())?;
        write(p, text)?;
    }
    Ok(())
}

/// The line compared with, resolved; its parts library, its name, and
/// what it took from the planned line's libraries.
struct Compared {
    line: ohl_line::Line,
    library: PartsLibrary,
    name: String,
    said: Vec<String>,
}

/// A project line's or revision's own library files.
struct OwnFiles {
    structures: Vec<(String, String)>,
    insulators: Vec<(String, String)>,
    parts: Vec<(String, String)>,
}

/// The line `target` names: a line or project file (its current line),
/// else a project line, tag or revision of the project `args.file`. Its
/// own structure types, insulators and parts library where it keeps them,
/// else the planned line's (`libs`, `planned`), said.
fn compared_line(
    args: &PartsArgs,
    target: &str,
    libs: &crate::project::Libraries,
    planned: &PartsLibrary,
) -> Result<Compared, String> {
    let as_file = Path::new(target);
    let mut said = Vec::new();
    let (line, files, name) = if as_file.is_file() {
        let line = crate::project::load_line(as_file)?;
        (line, None, as_file.display().to_string())
    } else if crate::project::is_project(&args.file) {
        let s = crate::project::open_read_only(&args.file)?;
        if s.is_line(target) {
            let own = |kind: &str| {
                // (None of its own: the planned line's files.)
                let own = s.line_library_files(target, kind);
                if own.as_ref().is_ok_and(Vec::is_empty) {
                    return Ok(Vec::new());
                }
                (s.line_engine_library_files(target, kind)).map_err(|e| e.to_string())
            };
            let files = OwnFiles {
                structures: own("structures")?,
                insulators: own("insulators")?,
                parts: own(ohl_bom::parts::KIND)?,
            };
            let line = s.line_named(target).map_err(|e| e.to_string())?.clone();
            (line, Some(files), format!("branch {target}"))
        } else {
            let id = s
                .resolve_revision(target)
                .map_err(|e| format!("--against {target}: {e}"))?;
            let state = s.revision_state(&id).map_err(|e| e.to_string())?;
            // Its routes on the library releases they held then (of an older
            // revision, which does not keep them: those held now, said).
            let held = s
                .releases_held(ohl_session::revision_releases::HeldAt::Revision(&id))
                .map_err(|e| e.to_string())?;
            if ohl_session::libraries::releases_said(&held) {
                said.push(ohl_session::libraries::RELEASES_NOW.into());
            }
            let entries = held.entries;
            let own = |kind: &str| -> Result<Vec<(String, String)>, String> {
                let mut own: Vec<(String, String)> = (state.library_files(kind).into_iter())
                    .map(|(n, t)| (n.to_owned(), t.to_owned()))
                    .collect();
                // (None of its own: the planned line's files, which hold them.)
                if !own.is_empty() {
                    for e in entries.iter().filter(|e| e.kind == kind) {
                        own.push(e.engine_file()?);
                    }
                }
                Ok(own)
            };
            let files = OwnFiles {
                structures: own("structures")?,
                insulators: own("insulators")?,
                parts: own(ohl_bom::parts::KIND)?,
            };
            let mut line = state.line().map_err(|e| e.to_string())?;
            if !entries.is_empty() {
                line.route_libraries =
                    std::sync::Arc::new(ohl_session::route_libraries_from(&entries));
            }
            let name = format!("{target} ({})", ohl_session::versions::short(&id));
            (line, Some(files), name)
        }
    } else {
        return Err(format!(
            "--against {target}: no such file (a branch, tag or revision needs a \
             project file)"
        ));
    };
    let line = resolve_compared(line, files.as_ref(), libs, &mut said)?;
    let library = match files.as_ref().map(|f| &f.parts) {
        Some(p) if !p.is_empty() => PartsLibrary::from_texts(p)?,
        _ => {
            said.push("keeps no parts library of its own: the planned line's used".into());
            planned.clone()
        }
    };
    Ok(Compared {
        line,
        library,
        name,
        said,
    })
}

/// `line` resolved with its own structure types and insulators (`files`)
/// where it keeps them, else the planned line's folders (said).
fn resolve_compared(
    line: ohl_line::Line,
    files: Option<&OwnFiles>,
    libs: &crate::project::Libraries,
    said: &mut Vec<String>,
) -> Result<ohl_line::Line, String> {
    if !ohl_session::libraries::needed(&line) {
        return Ok(line);
    }
    let typed = line.structures.iter().any(|s| s.structure_type.is_some());
    if typed && files.is_some_and(|f| f.structures.is_empty()) {
        said.push("keeps no structure types of its own: the planned line's used".into());
    }
    let none = Vec::new();
    let (own_types, own_insulators) =
        files.map_or((&none, &none), |f| (&f.structures, &f.insulators));
    let (structures, insulators) = libraries_of(
        own_types,
        own_insulators,
        &libs.structures,
        &libs.insulators,
    )?;
    line.resolve(&structures, &insulators)
        .map_err(|e| e.to_string())
}

/// The structure types and insulators of the files (name, text) given, a kind
/// without any read from its folder.
pub fn libraries_of(
    structures: &[(String, String)],
    insulators: &[(String, String)],
    structures_dir: &Path,
    insulators_dir: &Path,
) -> Result<
    (
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    ),
    String,
> {
    use ohl_structures::{InsulatorLibrary, LibraryItem, StructureLibrary};
    let mut types = StructureLibrary::default();
    if structures.is_empty() {
        types = StructureLibrary::load_dir(structures_dir).map_err(|e| e.to_string())?;
    }
    for (name, text) in structures {
        let path = Path::new(name);
        let item = ohl_structures::StructureType::parse(path, text).map_err(|e| e.to_string())?;
        types.insert(path, item).map_err(|e| e.to_string())?;
    }
    let mut assemblies = InsulatorLibrary::default();
    if insulators.is_empty() {
        assemblies = InsulatorLibrary::load_dir(insulators_dir).map_err(|e| e.to_string())?;
    }
    for (name, text) in insulators {
        let path = Path::new(name);
        let item =
            ohl_structures::InsulatorAssembly::parse(path, text).map_err(|e| e.to_string())?;
        assemblies.insert(path, item).map_err(|e| e.to_string())?;
    }
    Ok((types, assemblies))
}
