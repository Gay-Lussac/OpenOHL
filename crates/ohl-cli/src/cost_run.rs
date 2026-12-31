// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl bom` (bill of materials and cost estimate) and `ohl spot`
//! (optimum structure spotting along a route).

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::project::{GivenLibraries, Libraries};

/// Arguments of `ohl bom`.
#[derive(clap::Args)]
pub struct BomArgs {
    /// Line file (.ohl.json) or project file (.ohl).
    file: PathBuf,
    /// Wire library: .ohlw file or directory (default: a project's own,
    /// else the shipped libraries/cables).
    #[arg(long)]
    library: Option<PathBuf>,
    /// Structure type directory (.ohls) (default: a project's own, else
    /// the `Structures` folder next to the line).
    #[arg(long)]
    structures: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli) (default: a
    /// project's own, else the shipped libraries/insulators).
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
    /// Survey points (CSV / XYZ) for the terrain surface; with
    /// --lidar-classes, those whose survey code has a class without the
    /// ground role leave it and are targets of --rules (coded objects).
    #[arg(long)]
    terrain: PathBuf,
    /// Clearance rules (.ohlr): the targets of their point rules — coded
    /// survey objects and LiDAR points of their classes — kept by every
    /// span within the line's width (obstacles in plan).
    #[arg(long)]
    rules: Option<PathBuf>,
    /// Class scheme (.ohlc) of the survey codes and LiDAR points; default:
    /// the point cloud's, else ASPRS LAS 1.4.
    #[arg(long)]
    lidar_classes: Option<PathBuf>,
    /// Point cloud stored in a project file (`FILE.ohl`, or `FILE.ohl#name`)
    /// or a COPC file: the LiDAR points of the rules' classes along the
    /// route.
    #[arg(long, requires = "rules")]
    pointcloud: Option<String>,
    /// LiDAR tiles (LAS/LAZ file or directory): the points of the rules'
    /// classes along the route.
    #[arg(long, requires = "rules", conflicts_with = "pointcloud")]
    lidar: Option<PathBuf>,
    /// The line's nominal voltage for rules by voltage, kV (default: the
    /// largest of the line's systems; none: a table's largest distance).
    #[arg(long)]
    voltage: Option<f64>,
    /// Structure type directory (.ohls): the candidates are the types (and
    /// extensions) the cost file prices (default: a project's own, else the
    /// `Structures` folder next to the line).
    #[arg(long)]
    types: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli) (default: a project's
    /// own, else the shipped libraries/insulators).
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// Wire library: .ohlw file or directory (default: a project's own,
    /// else the shipped libraries/cables).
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
    /// A structure kept at this station, as shown along the route, of this
    /// type when given: STATION or STATION:TYPE (repeatable; the rest are
    /// placed between).
    #[arg(long)]
    pin: Vec<String>,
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
    /// Write the report of what governed (CSV): every structure and span,
    /// each limit with its value, its condition and the share used, the
    /// one used most; then what governed the run and every note.
    #[arg(long)]
    report: Option<PathBuf>,
}

/// The libraries of `file` with those given ([`Libraries::resolve`]), where
/// they come from said for a project.
fn libraries(
    file: &Path,
    cables: Option<&PathBuf>,
    structures: Option<&PathBuf>,
    insulators: Option<&PathBuf>,
) -> Result<Libraries, String> {
    let given = GivenLibraries {
        cables: cables.map(PathBuf::as_path),
        structures: structures.map(PathBuf::as_path),
        insulators: insulators.map(PathBuf::as_path),
        sections: None,
    };
    let libs = Libraries::resolve(file, given)?;
    libs.print_project(file, &["cables", "structures", "insulators"]);
    Ok(libs)
}

/// The structure types and insulator assemblies of `libs`.
fn types_of(
    libs: &Libraries,
) -> Result<
    (
        ohl_structures::StructureLibrary,
        ohl_structures::InsulatorLibrary,
    ),
    String,
> {
    let types = ohl_structures::StructureLibrary::load_dir(&libs.structures);
    let ins = ohl_structures::InsulatorLibrary::load_dir(&libs.insulators);
    Ok((
        types.map_err(|e| e.to_string())?,
        ins.map_err(|e| e.to_string())?,
    ))
}

/// `ohl bom`.
pub fn bom(args: &BomArgs) -> Result<(), String> {
    let mut line = crate::project::load_line(&args.file)?;
    let libs = libraries(
        &args.file,
        args.library.as_ref(),
        args.structures.as_ref(),
        args.insulators.as_ref(),
    )?;
    let mut equipment = ohl_bom::equipment::OfLine::default();
    if ohl_session::libraries::needed(&line) {
        let (types, ins) = types_of(&libs)?;
        line = line.resolve(&types, &ins).map_err(|e| e.to_string())?;
        let versions = ohl_loads::route_types::TypeVersions::of(&line);
        equipment = ohl_bom::equipment::OfLine::read(&line, &types, |s| versions.type_of(s));
    }
    let library = crate::wires::load(&libs.cables)?;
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
    let bom = ohl_bom::bill_of_materials_ordered(&line, &library, &hardware, &order)
        .with_equipment(&line, &equipment);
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

/// The library set of alignment `route`'s route.
fn route_set(line: &ohl_line::Line, route: &str) -> usize {
    let of = line.alignments.iter().find(|a| a.id == route);
    line.route_libraries
        .of_route(of.map_or(route, |a| a.route.as_str()))
}

/// The wire `id` as library set `set` of the project `file` holds it, alone
/// in a library; none where the set has no version of its own of it, or a
/// wire library was `given`.
fn own_wire(
    file: &Path,
    line: &ohl_line::Line,
    set: usize,
    id: &str,
    given: bool,
) -> Result<Option<ohl_cables::Library>, String> {
    if given || line.route_libraries.qualified(set, "cables", id).is_none() {
        return Ok(None);
    }
    let Some(of) = line.route_libraries.set(set) else {
        return Ok(None);
    };
    let session = crate::project::open_read_only(file)?;
    let entries = session.route_library_entries();
    let own = (entries.iter())
        .find(|e| {
            e.kind == "cables" && e.entry == id && e.routes.iter().any(|r| of.routes.contains(r))
        })
        .ok_or_else(|| format!("wire type {id}: the route's own version is not in the project"))?;
    let mut library = ohl_cables::Library::default();
    library
        .add_toml(Path::new(&own.file), &own.text)
        .map_err(|e| e.to_string())?;
    crate::wires::say_left_out(&library);
    Ok(Some(library))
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
    let libs = libraries(
        &args.file,
        args.library.as_ref(),
        args.types.as_ref(),
        args.insulators.as_ref(),
    )?;
    let (every_type, every_ins) = types_of(&libs)?;
    let mut library = crate::wires::load(&libs.cables)?;
    // The route's own versions, under the ids they have in its library set.
    let set = route_set(&line, &route);
    // (Not where an option gives the library.)
    let (mut types, mut ins) =
        (line.route_libraries).structure_libraries(set, &every_type, &every_ins);
    if args.types.is_some() {
        types = std::borrow::Cow::Borrowed(&every_type);
    }
    if args.insulators.is_some() {
        ins = std::borrow::Cow::Borrowed(&every_ins);
    }
    if let Some(wire) = own_wire(&args.file, &line, set, &args.cable, args.library.is_some())? {
        library = wire;
    }
    if set > 0 {
        let given = args.types.is_some() || args.insulators.is_some() || args.library.is_some();
        println!(
            "note: spotted with {}{}",
            line.route_libraries.words(set),
            if given {
                ", but for the libraries given"
            } else {
                ""
            }
        );
    }
    let cost = ohl_bom::CostData::load(&args.cost)?;
    // Points: a project's point cloud or LAS/LAZ tiles.
    let source: Option<Box<dyn ohl_pointcloud::PointSource>> = match (&args.pointcloud, &args.lidar)
    {
        (Some(spec), _) => Some(ohl_pointcloud::of_spec::open_whole_read_only(spec)?
            as Box<dyn ohl_pointcloud::PointSource>),
        (None, Some(dir)) => Some(Box::new(ohl_pointcloud::TileSource {
            tiles: ohl_lidar::tiles_in(dir).map_err(|e| e.to_string())?,
            scheme: None,
        })),
        (None, None) => None,
    };
    // Class scheme: given, else the one stored with the points, else ASPRS.
    let scheme = match (
        &args.lidar_classes,
        source.as_ref().and_then(|s| s.class_scheme()),
    ) {
        (Some(p), _) => ohl_lidar::ClassScheme::load(p)?,
        (None, Some(text)) => ohl_lidar::ClassScheme::parse(&text)?,
        (None, None) => ohl_lidar::ClassScheme::asprs(),
    };
    // The survey sorted by the scheme's survey codes (O28): the coded
    // points of a class without the ground role leave the terrain.
    let text = std::fs::read_to_string(&args.terrain)
        .map_err(|e| format!("{}: {e}", args.terrain.display()))?;
    let survey = ohl_lidar::survey::split_owned(
        ohl_terrain::read_points(&text).map_err(|e| e.to_string())?,
        &scheme,
        "ground",
    );
    drop(text);
    let terrain =
        ohl_terrain::Terrain::from_points(&survey.ground, None).map_err(|e| e.to_string())?;
    let rules = args
        .rules
        .as_deref()
        .map(ohl_clearance::RuleSet::load)
        .transpose()?;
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
    let pinned = args
        .pin
        .iter()
        .map(|p| {
            let (at, kind) = match p.split_once(':') {
                Some((a, t)) => (a, Some(t.trim().to_owned())),
                None => (p.as_str(), None),
            };
            let shown: f64 = at
                .trim()
                .parse()
                .map_err(|_| format!("--pin {p}: give STATION or STATION:TYPE"))?;
            Ok(ohl_spotting::route::Pin {
                station: st.typed(shown).map_err(|e| format!("--pin {p}: {e}"))?,
                structure_type: kind.filter(|t| !t.is_empty()),
            })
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
        pinned,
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
    for n in survey.notes() {
        rp.notes.push(n);
    }
    if let Some(rules) = &rules {
        // (Its wire is strung as the options say, by no section's method.)
        if let Some(c) = &rules.check {
            use ohl_clearance::check_scope::Key;
            rp.notes.extend(c.not_taken(None, &[Key::Method]));
        }
        let kv = args
            .voltage
            .or_else(|| line.systems.iter().map(|s| s.voltage_kv).reduce(f64::max));
        let wanted = ohl_spotting::targets::obstacle_classes(&rules.rules, &scheme, kv);
        let width = ohl_spotting::targets::read_width(&rp, &rules.rules, kv);
        let coded = || (survey.targets.iter()).filter(|t| wanted.contains(&t.class));
        let centre: Vec<[f64; 2]> = rp.centreline.iter().map(|p| [p[0], p[1]]).collect();
        let kept = ohl_spotting::targets::ObstacleSource {
            rules: &rules.rules,
            scheme: &scheme,
            voltage_kv: kv,
            read_width: width,
        };
        ohl_spotting::targets::add_obstacles(&mut rp, &kept, |take| {
            let mut notes: Vec<String> = Vec::new();
            notes.extend(ohl_lidar::survey::unchecked_note(&survey.targets, &wanted));
            coded().for_each(|t| take(t.xyz, t.class));
            let mut points = 0u64;
            if let Some(source) = source.as_ref().filter(|_| !wanted.is_empty()) {
                let corridor = ohl_lidar::Corridor::new(&[centre], width);
                // Exit clause: ~1 min per 10⁸ points from LAZ; 30 min is far beyond.
                let budget = ohl_core::budget::Budget::new().time_limit(Duration::from_secs(1800));
                source.visit(
                    Some(&corridor),
                    Some(&wanted),
                    &budget,
                    &mut |x, y, z, c| {
                        take([x, y, z], c);
                        points += 1;
                    },
                )?;
                notes.extend(source.missing());
                // Withheld points (O41): said, never gone silently.
                if let Some(spec) = &args.pointcloud {
                    notes.extend(ohl_pointcloud::of_spec::withheld_note(
                        &ohl_pointcloud::of_spec::withheld_of(spec)?,
                        |c| wanted.contains(&c),
                    ));
                }
            }
            println!(
                "obstacles: {} coded survey point(s) and {points} LiDAR point(s) of the \
                 point rules' \
             classes {wanted:?} within {width:.1} m of the centreline (voltage {})",
                coded().count(),
                kv.map_or("not given".to_owned(), |v| format!("{v} kV"))
            );
            Ok(notes)
        })?;
    }
    // The time before the run: the size of a round and its time sampled
    // (none of it when the problem is refused: the run says why).
    if let Ok(size) = rp.problem.size() {
        let sampled = rp
            .problem
            .round_seconds(1000, Duration::from_millis(30))
            .ok()
            .flatten();
        let rounds = if options.cases.is_empty() {
            String::new()
        } else {
            format!(", up to {} rounds", ohl_spotting::route::MAX_ROUNDS)
        };
        println!(
            "{} candidate stations, {} states a round{rounds}{}",
            size.stations,
            size.states,
            sampled.map_or(String::new(), |t| format!(
                ": about {t:.2} s a round (from a sample)"
            ))
        );
    }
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
    if let Some(path) = &args.report {
        std::fs::write(path, ohl_spotting::governed::report_csv(&rp, &result))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {} (what governed)", path.display());
    }
    if let Some(path) = &args.out {
        spotted
            .resolve(&every_type, &every_ins)
            .map_err(|e| format!("the spotted line: {e}"))?;
        ohl_files::write_whole(path, spotted.to_json().as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "wrote {} ({} structures, {} sections)",
            path.display(),
            spotted.structures.len(),
            spotted.sections.len()
        );
    }
    Ok(())
}
