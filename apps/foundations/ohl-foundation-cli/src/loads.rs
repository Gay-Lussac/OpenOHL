// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-foundation loads`: what a structure puts on its foundations.

use std::path::PathBuf;

use clap::Args;
use ohl_foundation_link::{Ask, JointOptions, LoadTable, SectionLibrary, support_loads};
use ohl_foundation_model::loads::SupportLoads;

use crate::files;

/// The structure and how it is solved.
#[derive(Args)]
pub struct LoadsArgs {
    #[command(flatten)]
    structure: StructureArgs,
    /// The file written (.json); none: on the output.
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// A structure file and how its load cases are solved.
#[derive(Args)]
pub struct StructureArgs {
    /// Structure file (.ohls).
    file: PathBuf,
    /// Section library files (.ohlsec) or folders; the first one giving an
    /// id wins (default: the `Sections` folder beside the file).
    #[arg(long, num_args = 1..)]
    sections: Vec<PathBuf>,
    /// A load table (CSV, as the structure application writes it) instead
    /// of the file's own load cases evaluated without line values.
    #[arg(long)]
    table: Option<PathBuf>,
    /// The height extension the structure stands on.
    #[arg(long)]
    extension: Option<String>,
    /// This load case only.
    #[arg(long)]
    case: Option<String>,
    /// End releases from the joints' bolts (level 4): each load case
    /// solved with and without, both given.
    #[arg(long)]
    end_releases: bool,
    /// Bolt slip at the joints (level 4): likewise.
    #[arg(long)]
    bolt_slip: bool,
}

impl StructureArgs {
    /// Solves the structure.
    pub fn solve(&self) -> Result<SupportLoads, String> {
        let text = files::text(&self.file)?;
        let dir = self.file.parent().filter(|d| !d.as_os_str().is_empty());
        let dir = dir.unwrap_or(std::path::Path::new("."));
        let paths = if self.sections.is_empty() {
            Some(dir.join("Sections"))
                .filter(|p| p.exists())
                .into_iter()
                .collect()
        } else {
            self.sections.clone()
        };
        let mut sections = SectionLibrary::default();
        for p in &paths {
            for id in sections.merge(SectionLibrary::load(p)?) {
                eprintln!("note: section library: \"{id}\" given twice, the first one kept");
            }
        }
        let table = match &self.table {
            Some(p) => Some(
                LoadTable::from_csv(&files::text(p)?)
                    .map_err(|e| format!("{}: {e}", p.display()))?,
            ),
            None => None,
        };
        support_loads(
            &Ask {
                text: &text,
                dir: Some(dir),
                sections: &sections,
                table: table.as_ref(),
                extension: self.extension.as_deref(),
                case: self.case.as_deref(),
                options: JointOptions {
                    end_releases: self.end_releases,
                    bolt_slip: self.bolt_slip,
                },
                software: &crate::software(),
            },
            &ohl_foundation_link::default_budget(),
        )
        .map_err(|e| format!("{}: {e}", self.file.display()))
    }
}

/// The loads as a table: one line per load case and foot.
fn table(l: &SupportLoads) -> Vec<String> {
    let mut out = vec![format!(
        "{:<40} {:<10} {:>9} {:>9} {:>9} {:>10} {:>10} {:>10}",
        "load case", "foot", "Fx kN", "Fy kN", "Fz kN", "Mx kN m", "My kN m", "Mz kN m"
    )];
    for c in &l.cases {
        for (foot, f) in l.feet.iter().zip(&c.feet) {
            let ([x, y, z], [mx, my, mz]) = (f.force.map(|v| v / 1e3), f.moment.map(|v| v / 1e3));
            out.push(format!(
                "{:<40} {:<10} {x:>9.2} {y:>9.2} {z:>9.2} {mx:>10.2} {my:>10.2} {mz:>10.2}{}",
                c.title(),
                foot.id,
                if c.incomplete.is_empty() {
                    ""
                } else {
                    "  INCOMPLETE"
                }
            ));
        }
    }
    out
}

/// Writes the loads, and with a file says them.
pub fn run(args: &LoadsArgs) -> Result<(), String> {
    let loads = args.structure.solve()?;
    let text = loads.to_json()?;
    let Some(output) = &args.output else {
        println!("{text}");
        return Ok(());
    };
    std::fs::write(output, text + "\n").map_err(|e| format!("{}: {e}", output.display()))?;
    for line in table(&loads) {
        println!("{line}");
    }
    println!("on the foundation; x right of the line, y ahead, z up");
    for f in &loads.failed {
        println!("NOT SOLVED: {}: {}", f.case, f.why);
    }
    for c in &loads.cases {
        for m in &c.incomplete {
            println!("INCOMPLETE: {}: {m}", c.title());
        }
    }
    println!("→ {}", output.display());
    Ok(())
}
