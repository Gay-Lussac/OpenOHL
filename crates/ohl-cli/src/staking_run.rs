// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl staking`: the staking table of a line ([`ohl_line::staking`]) —
//! every structure's station, offset, line angle, spans, coordinates,
//! ground and bearing, and the feet of the typed structures; asked by an
//! option, the points set out at each structure (hubs, reference stakes,
//! feet, guy anchors: [`ohl_construction::stakes`]), the legs and guys to
//! the ground with the extension to choose ([`ohl_construction::legs`])
//! and a printable sheet per structure
//! ([`ohl_construction::staking_report::sheets`]).

use std::path::PathBuf;

/// Arguments of `ohl staking`.
#[derive(clap::Args)]
pub struct StakingArgs {
    /// Line file (.ohl.json) or project file (.ohl).
    file: PathBuf,
    /// Structure type directory (.ohls) for the feet (default: a
    /// project's own, else the `Structures` folder next to the line).
    #[arg(long)]
    structures: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli) (default: a
    /// project's own, else the shipped libraries/insulators).
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// Terrain file (survey points CSV / XYZ, LandXML) for the ground
    /// (default: a project's surface of the checks; none: no ground).
    #[arg(long, conflicts_with = "surface")]
    terrain: Option<PathBuf>,
    /// A terrain surface of the project file for the ground.
    #[arg(long)]
    surface: Option<String>,
    /// Write the structures as CSV here.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write the feet as CSV here.
    #[arg(long)]
    feet_csv: Option<PathBuf>,
    /// Write the whole table as JSON here.
    #[arg(long)]
    json: Option<PathBuf>,
    /// Also print the points set out at each structure: hubs, reference
    /// stakes, feet, guy anchors, the alignments' points.
    #[arg(long)]
    stakes: bool,
    /// Write the points set out as CSV here.
    #[arg(long)]
    stakes_csv: Option<PathBuf>,
    /// The left reference stake's distance, m (0: none).
    #[arg(long, default_value_t = 10.0)]
    left: f64,
    /// The right reference stake's distance, m (0: none).
    #[arg(long, default_value_t = 10.0)]
    right: f64,
    /// The ahead reference stake's distance, m (0: none).
    #[arg(long, default_value_t = 0.0)]
    ahead: f64,
    /// The back reference stake's distance, m (0: none).
    #[arg(long, default_value_t = 0.0)]
    back: f64,
    /// Set the reference stakes from the centreline hub (the alignment's
    /// point at the structure's station) instead of the structure hub.
    #[arg(long)]
    from_centreline: bool,
    /// Also print each leg's reveal and length to the ground, the
    /// extension to choose and the guys to the ground.
    #[arg(long)]
    legs: bool,
    /// Write the legs as CSV here.
    #[arg(long)]
    legs_csv: Option<PathBuf>,
    /// Write the extension to choose per structure as CSV here.
    #[arg(long)]
    choices_csv: Option<PathBuf>,
    /// Write the guys as CSV here.
    #[arg(long)]
    guys_csv: Option<PathBuf>,
    /// The least reveal of a foot above the ground, m.
    #[arg(long, default_value_t = 0.0)]
    reveal_min: f64,
    /// The largest reveal of a foot above the ground, m.
    #[arg(long, default_value_t = 1.0)]
    reveal_max: f64,
    /// Write a printable sheet per structure (HTML) here.
    #[arg(long)]
    sheets: Option<PathBuf>,
    /// The sheets from this structure (default: the first).
    #[arg(long, default_value = "")]
    sheet_from: String,
    /// The sheets to this structure (default: the last).
    #[arg(long, default_value = "")]
    sheet_to: String,
    /// Threads for the legs and guys (default: half the computer's).
    #[arg(long)]
    threads: Option<usize>,
}

/// `ohl staking`.
pub fn run(a: &StakingArgs) -> Result<(), String> {
    let libs = crate::project::Libraries::resolve(
        &a.file,
        crate::project::GivenLibraries {
            structures: a.structures.as_deref(),
            insulators: a.insulators.as_deref(),
            ..Default::default()
        },
    )?;
    libs.print_project(&a.file, &["structures", "insulators"]);
    let (line, types) = crate::project::load_resolved(&a.file, &libs.structures, &libs.insulators)?;
    let project = a.file.extension().is_some_and(|e| e == "ohl");
    let terrain = match (&a.terrain, &a.surface) {
        (Some(path), _) => Some(ohl_terrain::Terrain::load(path).map_err(|e| e.to_string())?),
        (None, Some(name)) => {
            let session = crate::project::open_read_only(&a.file)?;
            let (points, triangles) = session.surface(name).map_err(|e| e.to_string())?;
            Some(ohl_terrain::Terrain::from_mesh(points, triangles).map_err(|e| e.to_string())?)
        }
        (None, None) if project => {
            let session = crate::project::open_read_only(&a.file)?;
            match session.setting("app.check_surface").ok().flatten() {
                Some(name) => {
                    let (points, triangles) = session.surface(&name).map_err(|e| e.to_string())?;
                    println!("ground: the project's surface of the checks {name}");
                    Some(
                        ohl_terrain::Terrain::from_mesh(points, triangles)
                            .map_err(|e| e.to_string())?,
                    )
                }
                None => {
                    if let Some(n) = crate::zones_run::no_ground_chosen(&session, false) {
                        println!("WARNING {n}");
                    }
                    None
                }
            }
        }
        (None, None) => None,
    };
    if terrain.is_none() {
        println!(
            "ground: none given — the ground columns are left empty (give --terrain or --surface)"
        );
    }
    let ground = |x: f64, y: f64| terrain.as_ref().and_then(|t| t.height(x, y));
    let typed = line.structures.iter().any(|s| s.structure_type.is_some());
    // (Each structure's feet its route's version of the type.)
    let line = ohl_loads::route_types::reading_types(&line);
    let table = ohl_line::staking::staking(&line, typed.then_some(&types), &ground);
    print!("{}", table.text());
    for (path, text) in [(&a.csv, table.csv()), (&a.feet_csv, table.feet_csv())] {
        if let Some(path) = path {
            std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("wrote {}", path.display());
        }
    }
    if let Some(path) = &a.json {
        let text = serde_json::to_string_pretty(&table).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    further(a, &line, typed.then_some(&types), &table, &ground)
}

/// The stakes, legs and sheets, when asked.
fn further(
    a: &StakingArgs,
    line: &ohl_line::Line,
    types: Option<&ohl_structures::StructureLibrary>,
    table: &ohl_line::staking::Staking,
    ground: &(dyn Fn(f64, f64) -> Option<f64> + Sync),
) -> Result<(), String> {
    use ohl_construction::{legs, stakes, staking_report as report};
    let want_legs = a.legs
        || a.legs_csv.is_some()
        || a.choices_csv.is_some()
        || a.guys_csv.is_some()
        || a.sheets.is_some();
    let want_stakes = a.stakes || a.stakes_csv.is_some() || a.sheets.is_some();
    if !want_legs && !want_stakes {
        return Ok(());
    }
    let leg_options = legs::LegOptions {
        reveal_min: a.reveal_min,
        reveal_max: a.reveal_max,
    };
    leg_options.check()?;
    let stake_options = stakes::StakeOptions {
        left: a.left,
        right: a.right,
        ahead: a.ahead,
        back: a.back,
        reference: if a.from_centreline {
            stakes::Reference::CentrelineHub
        } else {
            stakes::Reference::StructureHub
        },
        ..stakes::StakeOptions::default()
    };
    stake_options.check()?;
    let threads = a
        .threads
        .unwrap_or_else(ohl_construction::default_threads)
        .max(1);
    // The legs and guys (also the stakes' guy anchors), with a library.
    let legs = types.map(|t| legs::legs(line, t, ground, leg_options, threads, &|_| {}));
    if want_legs && legs.is_none() {
        println!("legs and guys: none — no typed structure (or no structure library)");
    }
    let stakes = stakes::stakes(line, table, legs.as_ref(), stake_options, ground);
    if a.stakes {
        println!();
        print!("{}", report::stakes_text(&stakes));
    }
    if a.legs
        && let Some(l) = &legs
    {
        println!();
        print!("{}", report::legs_text(l));
    }
    let mut files: Vec<(&PathBuf, String)> = Vec::new();
    if let Some(p) = &a.stakes_csv {
        files.push((p, report::stakes_csv(&stakes)));
    }
    if let Some(l) = &legs {
        for (path, text) in [
            (&a.legs_csv, report::legs_csv(l)),
            (&a.choices_csv, report::choices_csv(l)),
            (&a.guys_csv, report::guys_csv(l)),
        ] {
            if let Some(p) = path {
                files.push((p, text));
            }
        }
    }
    if let Some(p) = &a.sheets {
        let ids = report::sheet_range(table, &a.sheet_from, &a.sheet_to)?;
        let d = report::sheets(
            &report::alignment_paths(line),
            table,
            &stakes,
            legs.as_ref(),
            &ids,
            &line.name,
            &ohl_drawing::today(),
        );
        files.push((p, d.html()));
    }
    for (path, text) in files {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}
