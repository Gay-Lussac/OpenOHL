// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Reading the application's files, and `ohl-foundation check`.

use std::path::{Path, PathBuf};

use clap::Args;
use ohl_foundation_link::library;
use ohl_foundation_model::foundation::{FOUNDATION_FILE_EXTENSION, FoundationType};
use ohl_foundation_model::ground::{GROUND_FILE_EXTENSION, GroundProfile};
use ohl_foundation_model::loads::{FailedCase, SupportLoads};
use ohl_foundation_model::parts::{PARTS_FILE_EXTENSION, Taken, read_file};

/// The text of `path`.
pub fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// `path` read by `parse`, the file named in the error.
pub fn read<T>(path: &Path, parse: fn(&str) -> Result<T, String>) -> Result<T, String> {
    parse(&text(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// Where the entries a foundation names are.
#[derive(Args, Clone, Default)]
pub struct PartsArgs {
    /// The libraries the foundation names entries of: files, or folders of
    /// them (.ohlfparts; .ohlb for bolts, .ohlsec for the steel of plates).
    /// None: those in FoundationParts, Bolts and Sections beside the
    /// foundation's file and one folder above.
    #[arg(long, num_args = 1..)]
    parts: Vec<PathBuf>,
}

impl PartsArgs {
    /// The foundation in `path`, with the entries it names.
    pub fn foundation(&self, path: &Path) -> Result<FoundationType, String> {
        let text = text(path)?;
        let all = if self.parts.is_empty() {
            library::files(&library::folders_of(path), &text)
        } else {
            library::files_named(&self.parts)
        };
        FoundationType::parse_with(&text, &library::read_files(&all))
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// What a foundation took from its libraries, a line each.
pub fn taken(all: &[Taken]) -> Vec<String> {
    let mut out = Vec::new();
    for t in all {
        out.push(format!("{}: {t}", t.place()));
        out.extend(t.otherwise().iter().map(|o| format!("  {o}")));
    }
    out
}

/// `ohl-foundation parts`.
#[derive(Args)]
pub struct ListArgs {
    /// Library files, or folders of them.
    #[arg(required = true)]
    files: Vec<PathBuf>,
}

/// The entries of libraries, a line each, and what does not read.
pub fn list(args: &ListArgs) -> Result<(), String> {
    let files = library::files_named(&args.files);
    let all = library::read_files(&files);
    let mut wrong = all.unread().len();
    for (file, why) in all.unread() {
        eprintln!("error: {file}: {why}");
    }
    for (file, e) in all.all() {
        let origin = e.origin.map_or("", |o| o.words());
        println!(
            "{:<18} {:<28} {} ({file})\n{:<18} {:<28} {origin}{}{}",
            e.list.words(),
            e.id,
            [e.name.clone(), e.in_short()]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(": "),
            "",
            "",
            if e.source.is_empty() { "" } else { ": " },
            e.source,
        );
        // (Two files with an id: none of them is taken.)
        if let Err(why) = all.one(e.list, &e.id) {
            eprintln!("error: {why}");
            wrong += 1;
        }
    }
    println!("{} entries in {} file(s)", all.all().count(), files.len());
    match wrong {
        0 => Ok(()),
        n => Err(format!("{n} thing(s) wrong")),
    }
}

/// `ohl-foundation check`.
#[derive(Args)]
pub struct CheckArgs {
    /// The files.
    #[arg(required = true)]
    files: Vec<PathBuf>,
    #[command(flatten)]
    parts: PartsArgs,
}

/// Reads one file; what to say of it.
fn check(path: &Path, parts: &PartsArgs) -> Result<Vec<String>, String> {
    match path.extension().and_then(|e| e.to_str()) {
        Some(GROUND_FILE_EXTENSION) => {
            let g = read(path, GroundProfile::parse)?;
            let mut out = vec![format!("ground {}, {} layer(s)", g.id, g.layers.len())];
            out.extend(g.to_confirm().iter().map(|c| format!("to confirm: {c}")));
            Ok(out)
        }
        Some(FOUNDATION_FILE_EXTENSION) => {
            let f = parts.foundation(path)?;
            let mut out = vec![format!("foundation {}, {:.2} m deep", f.id, f.depth())];
            out.extend(taken(&f.taken));
            Ok(out)
        }
        Some(PARTS_FILE_EXTENSION) => {
            let all = read(path, read_file)?;
            let mut out = vec![format!(
                "library of foundation parts, {} entries",
                all.len()
            )];
            out.extend((all.iter()).map(|e| format!("{} {}", e.list.words(), e.id)));
            Ok(out)
        }
        Some("json") => {
            let l = read(path, SupportLoads::parse)?;
            let mut out = vec![format!(
                "loads of {}: {} foot/feet, {} load case(s)",
                l.structure,
                l.feet.len(),
                l.cases.len()
            )];
            out.extend(l.failed.iter().map(FailedCase::line));
            out.extend(
                l.cases
                    .iter()
                    .filter(|c| !c.incomplete.is_empty())
                    .map(|c| format!("INCOMPLETE: {}: {}", c.title(), c.incomplete.join("; "))),
            );
            Ok(out)
        }
        _ => Err(format!(
            "{}: not a ground (.{GROUND_FILE_EXTENSION}), foundation \
             (.{FOUNDATION_FILE_EXTENSION}), library (.{PARTS_FILE_EXTENSION}) or loads (.json) file",
            path.display()
        )),
    }
}

/// Every file read, each error said; Err: how many did not read.
pub fn run(args: &CheckArgs) -> Result<(), String> {
    let mut wrong = 0;
    for f in &args.files {
        match check(f, &args.parts) {
            Ok(lines) => {
                println!("{}: {}", f.display(), lines[0]);
                for l in &lines[1..] {
                    println!("  {l}");
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                wrong += 1;
            }
        }
    }
    if wrong == 0 {
        Ok(())
    } else {
        Err(format!("{wrong} of {} file(s) not read", args.files.len()))
    }
}
