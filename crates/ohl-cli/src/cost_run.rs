// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl bom` (bill of materials and cost estimate) and `ohl spot`
//! (optimum structure spotting along a route).

use std::path::{Path, PathBuf};
use std::time::Duration;

use ohl_core::files::shipped_library;

/// Arguments of `ohl bom`.
#[derive(clap::Args)]
pub struct BomArgs {
    /// Line file (.ohl.json) or project file (.ohl).
    file: PathBuf,
    /// Wire library: .ohlw file or directory (default: the shipped
    /// libraries/cables).
    #[arg(long)]
    library: Option<PathBuf>,
    /// Structure type directory (.ohls) (default: the `Structures` folder
    /// next to the line).
    #[arg(long)]
    structures: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli) (default: the shipped
    /// libraries/insulators).
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// Unit costs (.ohlcost): price the bill of materials.
    #[arg(long)]
    cost: Option<PathBuf>,
    /// Write the bill (and prices) as CSV.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write the wire lengths per section (and jumper), then the totals
    /// per wire type and role, as CSV: for grouping them into drums.
    #[arg(long)]
    wires_csv: Option<PathBuf>,
    /// Write the drum proposal as CSV, one row per piece of wire on a
    /// drum (needs a maximum length per wire type: the wire library's
    /// `max_length` or the cost file's `[[order.cable]]`).
    #[arg(long)]
    drums_csv: Option<PathBuf>,
    /// Write the bill (and prices) as JSON.
    #[arg(long)]
    json: Option<PathBuf>,
}

/// Arguments of `ohl spot`.
#[derive(clap::Args)]
pub struct SpotArgs {
    /// Line file (.ohl.json) or project file (.ohl) with the route.
    file: PathBuf,
    /// Route id (see ohl line --stations); default: the first route.
    #[arg(long)]
    route: Option<String>,
    /// Survey points (CSV / XYZ) for the terrain surface.
    #[arg(long)]
    terrain: PathBuf,
    /// Structure type directory (.ohls): the candidates are the types (and
    /// extensions) the cost file prices.
    #[arg(long)]
    types: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli).
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// Wire library: .ohlw file or directory.
    #[arg(long)]
    library: Option<PathBuf>,
    /// Unit costs (.ohlcost).
    #[arg(long)]
    cost: PathBuf,
    /// Wire type id of the wire whose clearance is kept (`--cable` is still read).
    #[arg(long = "wire-type", alias = "cable")]
    cable: String,
    /// Horizontal tension of the wire in the design (maximum sag)
    /// condition, kN.
    #[arg(long)]
    tension: f64,
    /// Temperature of that condition, °C, -50 to 250 (the spotted
    /// sections are strung to the tension at it, in still air); not read
    /// with --case (the case's temperature is).
    #[arg(long, default_value_t = 80.0, allow_hyphen_values = true)]
    temperature: f64,
    /// Weather case file (.ohlwc) holding the design condition (--case)
    /// and the cases checked besides it (--check-case).
    #[arg(long)]
    weather: Option<PathBuf>,
    /// The design condition as a weather case of --weather: its
    /// temperature, ice and wind (default: still air at --temperature).
    #[arg(long, requires = "weather")]
    case: Option<String>,
    /// A weather case of --weather whose ground clearance is kept too, at
    /// the tension the spotted spans give it (repeatable; `*` `?` match
    /// several).
    #[arg(long = "check-case", requires = "weather")]
    check_case: Vec<String>,
    /// Do not check uplift (a structure with a suspension string pulled up
    /// in the design condition or a case checked).
    #[arg(long)]
    no_uplift: bool,
    /// Smallest vertical ground clearance, m.
    #[arg(long)]
    clearance: f64,
    /// Distance between candidate stations, m.
    #[arg(long, default_value_t = 10.0)]
    step: f64,
    /// Longest span, m (default: twice the largest allowable wind span).
    #[arg(long)]
    max_span: Option<f64>,
    /// Shortest span, m.
    #[arg(long, default_value_t = 0.0)]
    min_span: f64,
    /// No structure between these stations, FROM:TO in m, as shown along
    /// the route (its start station and station equations; repeatable).
    #[arg(long)]
    forbid: Vec<String>,
    /// Wires per span priced per metre (default: the fewest attachments
    /// of a candidate type).
    #[arg(long)]
    conductors: Option<u32>,
    /// Stop after this many seconds.
    #[arg(long, default_value_t = 300)]
    seconds: u64,
    /// Write the spotted line (.ohl.json).
    #[arg(long)]
    out: Option<PathBuf>,
}

fn structure_dir(file: &Path, given: Option<&PathBuf>) -> PathBuf {
    given
        .cloned()
        .unwrap_or_else(|| file.parent().unwrap_or(Path::new(".")).join("Structures"))
}

fn libraries(
    file: &Path,
    structures: Option<&PathBuf>,
    insulators: Option<&PathBuf>,
) -> Result<
    (
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    ),
    String,
> {
    let types = ohl_structures::StructureLibrary::load_dir(&structure_dir(file, structures))
        .map_err(|e| e.to_string())?;
    let ins = insulators
        .cloned()
        .unwrap_or_else(|| shipped_library("insulators"));
    let ins = ohl_structures::InsulatorLibrary::load_dir(&ins).map_err(|e| e.to_string())?;
    Ok((types, ins))
}

fn cables(library: Option<&PathBuf>) -> Result<ohl_cables::Library, String> {
    let path = library
        .cloned()
        .unwrap_or_else(|| shipped_library("cables"));
    ohl_cables::Library::load(&path).map_err(|e| e.to_string())
}

/// `ohl bom`.
pub fn bom(args: &BomArgs) -> Result<(), String> {
    let mut line = crate::project::load_line(&args.file)?;
    if line.structures.iter().any(|s| s.structure_type.is_some()) {
        let (types, ins) = libraries(
            &args.file,
            args.structures.as_ref(),
            args.insulators.as_ref(),
        )?;
        line = line.resolve(&types, &ins).map_err(|e| e.to_string())?;
    }
    let library = cables(args.library.as_ref())?;
    let cost = args
        .cost
        .as_deref()
        .map(ohl_bom::CostData::load)
        .transpose()?;
    let hardware = cost
        .as_ref()
        .map(|c| c.hardware.clone())
        .unwrap_or_default();
    let order = cost.as_ref().map(|c| c.order.clone()).unwrap_or_default();
    let bom = ohl_bom::bill_of_materials_ordered(&line, &library, &hardware, &order);
    let estimate = ohl_bom::CostEstimate::new(bom, cost.as_ref());
    print!("{}", estimate.text());
    if let Some(path) = &args.csv {
        std::fs::write(path, estimate.csv()).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    if let Some(path) = &args.wires_csv {
        std::fs::write(path, estimate.bom.wires_csv())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    if let Some(path) = &args.drums_csv {
        let drums = estimate.bom.drums.as_ref().ok_or(
            "--drums-csv: no wire type has a maximum length (max_length in the wire library, \
             or [[order.cable]] max_length in the cost file)",
        )?;
        std::fs::write(path, drums.csv()).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    if let Some(path) = &args.json {
        let text = serde_json::to_string_pretty(&estimate).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn range(text: &str) -> Result<[f64; 2], String> {
    let bad = || format!("--forbid {text}: give FROM:TO in metres");
    let (a, b) = text.split_once(':').ok_or_else(bad)?;
    let a: f64 = a.trim().parse().map_err(|_| bad())?;
    let b: f64 = b.trim().parse().map_err(|_| bad())?;
    if b > a { Ok([a, b]) } else { Err(bad()) }
}

/// `ohl spot`.
pub fn spot(args: &SpotArgs) -> Result<(), String> {
    let line = crate::project::load_line(&args.file)?;
    let route = match &args.route {
        Some(r) => r.clone(),
        None => line
            .alignment_views()
            .first()
            .map(|r| r.id.clone())
            .ok_or("the line has no route")?,
    };
    let (types, ins) = libraries(&args.file, args.types.as_ref(), args.insulators.as_ref())?;
    let library = cables(args.library.as_ref())?;
    let cost = ohl_bom::CostData::load(&args.cost)?;
    let terrain = ohl_terrain::Terrain::load(&args.terrain).map_err(|e| e.to_string())?;
    // Stations as shown along the route (its start station and
    // equations): the distances taken; one in a gap of the equations is
    // refused.
    let st = line.stationing_of(&route);
    let forbidden = args
        .forbid
        .iter()
        .map(|f| {
            let [a, b] = range(f)?;
            let at = |x: f64| st.typed(x).map_err(|e| format!("--forbid {f}: {e}"));
            Ok([at(a)?, at(b)?])
        })
        .collect::<Result<Vec<_>, String>>()?;
    let file = args
        .weather
        .as_deref()
        .map(ohl_weather::WeatherCases::load)
        .transpose()?;
    if file.is_some() && args.case.is_none() && args.check_case.is_empty() {
        return Err("--weather: give --case, --check-case or both".into());
    }
    let weather = match (&file, &args.case) {
        (Some(cases), Some(name)) => Some(
            cases
                .select(std::slice::from_ref(name), &[])?
                .into_iter()
                .next()
                .ok_or_else(|| format!("--case {name}: no such weather case"))?,
        ),
        _ => None,
    };
    let cases = match &file {
        // Every name must match a case (`select` refuses one that none
        // matches).
        Some(file) if !args.check_case.is_empty() => file
            .select(&args.check_case, &[])
            .map_err(|e| format!("--check-case: {e}"))?,
        _ => Vec::new(),
    };
    let options = ohl_spotting::route::RouteOptions {
        route,
        cable: args.cable.clone(),
        horizontal_tension: args.tension * 1000.0,
        temperature: args.temperature,
        weather,
        cases,
        uplift: !args.no_uplift,
        clearance: args.clearance,
        step: args.step,
        max_span: args.max_span,
        min_span: args.min_span,
        forbidden,
        conductors: args.conductors,
    };
    let mut rp = ohl_spotting::route::route_problem(
        &line, &terrain, &types, &ins, &library, &cost, &options,
    )?;
    println!(
        "route {}: {:.1} m, {} candidates, {} alignment point(s)",
        rp.route.id,
        rp.problem.ground.last().map_or(0.0, |g| g[0]),
        rp.problem.candidates.len(),
        rp.problem.required.len()
    );
    let run = ohl_spotting::route::spot_route(
        &mut rp,
        &library,
        &options,
        Duration::from_secs(args.seconds),
        None,
    )?;
    let result = run.result;
    // The stringing (and its note, with ice or wind in the design
    // condition) before the report.
    let spotted =
        ohl_spotting::route::spotted_line(&line, &mut rp, &result, &types, &library, &options)?;
    print!(
        "{}",
        ohl_spotting::route::report(&rp, &result, &cost.currency)
    );
    if let Some(path) = &args.out {
        spotted
            .resolve(&types, &ins)
            .map_err(|e| format!("the spotted line: {e}"))?;
        std::fs::write(path, spotted.to_json()).map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "wrote {} ({} structures, {} sections)",
            path.display(),
            spotted.structures.len(),
            spotted.sections.len()
        );
    }
    Ok(())
}
