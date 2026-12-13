// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl parts`: the bill of parts of a line from a parts library
//! (`.ohlparts`, roadmap O31): per part over the line, a route or chosen
//! structures; every row traceable to its structure, type or insulator
//! assembly and the assemblies it came through.

use std::path::{Path, PathBuf};

use ohl_bom::parts::{PARTS_FILE_EXTENSION, PartsLibrary, parts_bill, quantity_text};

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
    /// Print the parts structure by structure (else the totals per part).
    #[arg(long)]
    per_structure: bool,
    /// Write every row as CSV: one per part on a structure and its source
    /// (the type, its extension or an insulator assembly, the assemblies it
    /// came through), the parts' keys in `key:<name>` columns.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write the totals per part as CSV, the parts' keys in `key:<name>`
    /// columns.
    #[arg(long)]
    totals_csv: Option<PathBuf>,
    /// Write the exchange file (JSON, format ohl-parts-bill version 1): the
    /// scope, the line and library it is made from, totals, rows and notes.
    #[arg(long)]
    json: Option<PathBuf>,
}

/// The parts library: given, else the project's working copies, else the
/// files next to the line.
fn library(
    args: &PartsArgs,
    libs: &crate::project::Libraries,
) -> Result<(PartsLibrary, String), String> {
    if let Some(p) = &args.parts {
        return Ok((PartsLibrary::load(p)?, format!("{} (--parts)", p.display())));
    }
    if let Some(dir) = libs.kind_folder(ohl_bom::parts::KIND) {
        return Ok((PartsLibrary::load(&dir)?, "the project's".to_owned()));
    }
    let next = args.file.parent().unwrap_or(Path::new("."));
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
    if line.structures.iter().any(|s| s.structure_type.is_some()) {
        libs.print(&["structures", "insulators"]);
        let types = ohl_structures::StructureLibrary::load_dir(&libs.structures)
            .map_err(|e| e.to_string())?;
        let ins = ohl_structures::InsulatorLibrary::load_dir(&libs.insulators)
            .map_err(|e| e.to_string())?;
        line = line.resolve(&types, &ins).map_err(|e| e.to_string())?;
    }
    let (library, from) = library(args, &libs)?;
    println!("parts: {from}: {}", library.files.join(", "));
    for m in library.missing_references() {
        println!("parts library: {m}");
    }
    let mut bill = parts_bill(&line, &library);
    if let Some(route) = &args.route {
        if !line.alignment_views().iter().any(|r| r.id == *route) {
            return Err(format!("--route {route}: no such route"));
        }
        bill = bill.for_route(&line, route);
    } else if !args.structure.is_empty() {
        for s in &args.structure {
            if line.structure(s).is_none() {
                return Err(format!("--structure {s}: no such structure"));
            }
        }
        bill = bill.for_structures(&args.structure);
    }
    if args.per_structure {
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
    } else {
        print!("{}", bill.text());
    }
    let write = |path: &Path, text: String| -> Result<(), String> {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
        Ok(())
    };
    if let Some(p) = &args.csv {
        write(p, bill.rows_csv())?;
    }
    if let Some(p) = &args.totals_csv {
        write(p, bill.totals_csv())?;
    }
    if let Some(p) = &args.json {
        let text = serde_json::to_string_pretty(&bill.exchange()).map_err(|e| e.to_string())?;
        write(p, text)?;
    }
    Ok(())
}
