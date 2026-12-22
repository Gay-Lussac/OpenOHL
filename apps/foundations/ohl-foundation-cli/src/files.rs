// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Reading the application's files, and `ohl-foundation check`.

use std::path::{Path, PathBuf};

use clap::Args;
use ohl_foundation_model::foundation::{FOUNDATION_FILE_EXTENSION, FoundationType};
use ohl_foundation_model::ground::{GROUND_FILE_EXTENSION, GroundProfile};
use ohl_foundation_model::loads::SupportLoads;

/// The text of `path`.
pub fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// `path` read by `parse`, the file named in the error.
pub fn read<T>(path: &Path, parse: fn(&str) -> Result<T, String>) -> Result<T, String> {
    parse(&text(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// `ohl-foundation check`.
#[derive(Args)]
pub struct CheckArgs {
    /// The files.
    #[arg(required = true)]
    files: Vec<PathBuf>,
}

/// Reads one file; what to say of it.
fn check(path: &Path) -> Result<Vec<String>, String> {
    match path.extension().and_then(|e| e.to_str()) {
        Some(GROUND_FILE_EXTENSION) => {
            let g = read(path, GroundProfile::parse)?;
            let mut out = vec![format!("ground {}, {} layer(s)", g.id, g.layers.len())];
            out.extend(g.to_confirm().iter().map(|c| format!("to confirm: {c}")));
            Ok(out)
        }
        Some(FOUNDATION_FILE_EXTENSION) => {
            let f = read(path, FoundationType::parse)?;
            Ok(vec![format!(
                "foundation {}, {:.2} m deep",
                f.id,
                f.depth()
            )])
        }
        Some("json") => {
            let l = read(path, SupportLoads::parse)?;
            let mut out = vec![format!(
                "loads of {}: {} foot/feet, {} load case(s)",
                l.structure,
                l.feet.len(),
                l.cases.len()
            )];
            out.extend(
                l.failed
                    .iter()
                    .map(|f| format!("NOT SOLVED: {}: {}", f.case, f.why)),
            );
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
             (.{FOUNDATION_FILE_EXTENSION}) or loads (.json) file",
            path.display()
        )),
    }
}

/// Every file read, each error said; Err: how many did not read.
pub fn run(args: &CheckArgs) -> Result<(), String> {
    let mut wrong = 0;
    for f in &args.files {
        match check(f) {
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
