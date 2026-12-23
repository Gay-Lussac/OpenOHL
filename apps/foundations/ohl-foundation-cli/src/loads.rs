// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-foundation loads`: what a structure puts on its foundations.

use std::path::{Path, PathBuf};

use clap::Args;
use ohl_foundation_link::profiles::profiles;
use ohl_foundation_link::{
    Ask, FootMovements, Giving, JointOptions, LoadTable, Made, MadeCases, OnGiving, PlacedValues,
    SectionLibrary, Stands, Structure, default_budget, loads_and_giving,
};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::SupportLoads;

use crate::files;

/// The structure and how it is solved.
#[derive(Args)]
pub struct LoadsArgs {
    /// Structure file (.ohls).
    structure: PathBuf,
    #[command(flatten)]
    how: SolveArgs,
    /// The foundation (.ohlfo) its feet stand on, giving under the loads:
    /// every load case is solved with it too, until the structure and the
    /// ground agree.
    #[arg(long, requires = "ground")]
    foundation: Option<PathBuf>,
    /// The ground (.ohlgr) that foundation stands in.
    #[arg(long, requires = "foundation")]
    ground: Option<PathBuf>,
    /// The file written (.json); none: on the output.
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// How a structure's load cases are solved.
#[derive(Args)]
pub struct SolveArgs {
    /// Section library files (.ohlsec) or folders; the first one giving an
    /// id wins (default: the `Sections` folder beside the file).
    #[arg(long, requires = "structure", num_args = 1..)]
    sections: Vec<PathBuf>,
    /// A load table (CSV, as the structure application writes it) instead
    /// of the file's own load cases evaluated without line values.
    #[arg(long, requires = "structure")]
    table: Option<PathBuf>,
    /// The load cases a design code's plugin made for the placed structure
    /// (`<structure file>.<placed>.made-cases.toml`), each with its clause
    /// and the code's one factor beside it, not on it; needs
    /// `--line-values`.
    #[arg(long, requires_all = ["structure", "line_values"], conflicts_with = "table")]
    made_cases: Option<PathBuf>,
    /// The line's values at the placed structure (line-values file): the
    /// made load cases were made from them, and they say where it stands,
    /// for a ground whose boreholes have coordinates or whose surface is the
    /// line's terrain.
    #[arg(long)]
    line_values: Option<PathBuf>,
    /// Solve each made load case under so many times its loads too, and
    /// divide what the feet get by it: a structure that bends gives more
    /// than in proportion. One factor or several. A norm plugin's factors
    /// need no such entry (`calculate --structure`).
    #[arg(long, requires = "made_cases", num_args = 1..)]
    loads_at: Vec<f64>,
    /// How far the structure's feet were measured to have moved (.ohlfm), for
    /// a structure in no line: each load case is solved with and without.
    #[arg(long, requires = "structure", conflicts_with = "made_cases")]
    feet: Option<PathBuf>,
    /// The height extension the structure stands on.
    #[arg(long, requires = "structure")]
    extension: Option<String>,
    /// This load case only.
    #[arg(long, requires = "structure")]
    case: Option<String>,
    /// End releases from the joints' bolts (level 4): each load case
    /// solved with and without, both given.
    #[arg(long, requires = "structure")]
    end_releases: bool,
    /// Bolt slip at the joints (level 4): likewise.
    #[arg(long, requires = "structure")]
    bolt_slip: bool,
}

/// A structure and what its load cases need, read.
pub struct Read<'a> {
    how: &'a SolveArgs,
    file: &'a Path,
    text: String,
    sections: SectionLibrary,
    table: Option<LoadTable>,
    made: Option<(MadeCases, PlacedValues)>,
    feet: Option<FootMovements>,
    software: String,
}

impl SolveArgs {
    /// The line's values at the structure, where they are named.
    fn line(&self) -> Result<Option<PlacedValues>, String> {
        (self.line_values.as_ref())
            .map(|p| files::read(p, PlacedValues::parse))
            .transpose()
    }

    /// The ground of `file` where the line says the structure stands.
    pub fn ground(&self, file: &Path) -> Result<GroundProfile, String> {
        let ground = files::read(file, GroundProfile::parse)?;
        let line = self.line()?;
        let placed = line.as_ref().and_then(|l| l.foundation.as_ref());
        Ok(ohl_foundation_link::on_line(&ground, placed).into_owned())
    }

    /// Reads the structure `file` and the files named beside it.
    pub fn read<'a>(&'a self, file: &'a Path) -> Result<Read<'a>, String> {
        let text = files::text(file)?;
        let paths = if self.sections.is_empty() {
            Some(folder(file).join("Sections"))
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
        let made = match (&self.made_cases, self.line()?) {
            (Some(m), Some(line)) => Some((files::read(m, MadeCases::parse)?, line)),
            _ => None,
        };
        Ok(Read {
            how: self,
            file,
            text,
            sections,
            table,
            made,
            feet: (self.feet.as_ref())
                .map(|p| files::read(p, FootMovements::parse))
                .transpose()?,
            software: crate::software(),
        })
    }
}

/// The folder of `file`.
fn folder(file: &Path) -> &Path {
    (file.parent().filter(|d| !d.as_os_str().is_empty())).unwrap_or(Path::new("."))
}

impl Read<'_> {
    /// The structure to be solved, now or again; `giving`: the foundation
    /// under it, where that gives.
    pub fn structure<'a>(&'a self, giving: Option<Giving<'a>>) -> Structure<'a> {
        Structure {
            ask: Ask {
                text: &self.text,
                dir: Some(folder(self.file)),
                sections: &self.sections,
                table: self.table.as_ref(),
                behind: None,
                made: self.made.as_ref().map(|(cases, line)| Made {
                    cases,
                    line,
                    loads_at: &self.how.loads_at,
                }),
                extension: self.how.extension.as_deref(),
                case: self.how.case.as_deref(),
                options: JointOptions {
                    end_releases: self.how.end_releases,
                    bolt_slip: self.how.bolt_slip,
                },
                stands: Stands {
                    moved: self.feet.as_ref(),
                    giving,
                },
                software: &self.software,
            },
            budget: default_budget(),
        }
    }

    /// The profiles of its legs at `feet`, and those of its library.
    pub fn profiles(&self, feet: &[[f64; 3]]) -> Profiles {
        let legs = (self.made.as_ref()).map(|(_, line)| line.legs.clone());
        profiles(
            &self.text,
            &self.sections,
            self.how.extension.as_deref(),
            &legs.unwrap_or_default(),
            feet,
        )
    }

    /// What `structure` puts on its foundations, and what came of it on
    /// giving feet.
    pub fn solve(&self, structure: &Structure) -> Result<(SupportLoads, Option<OnGiving>), String> {
        loads_and_giving(&structure.ask, &structure.budget)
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
    let read = args.how.read(&args.structure)?;
    let stands_on = match (&args.foundation, &args.ground) {
        (Some(f), Some(g)) => Some((files::read(f, FoundationType::parse)?, args.how.ground(g)?)),
        _ => None,
    };
    let giving = stands_on.as_ref().map(|(foundation, ground)| Giving {
        foundation,
        ground,
        progress: None,
    });
    let (loads, giving) = read.solve(&read.structure(giving))?;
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
        println!("{}", f.line());
    }
    for c in &loads.cases {
        for m in &c.incomplete {
            println!("INCOMPLETE: {}: {m}", c.title());
        }
    }
    for line in giving.iter().flat_map(OnGiving::lines) {
        println!("{line}");
    }
    println!("→ {}", output.display());
    Ok(())
}
