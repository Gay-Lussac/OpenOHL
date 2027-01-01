// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl thermal`: thermal ratings of a conductor (ampacity, temperature,
//! transient) and the clearance-limited temperature of a line.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand};
use ohl_clearance::NotChecked;
use ohl_core::files::shipped_library;
use ohl_core::text::csv_field;
use ohl_thermal::limit::{Limit, LimitOptions, SectionLimit, Targets};
use ohl_thermal::{Ambient, AmbientCases, Conductor, HeatBalance, Method};

use crate::chosen::Chosen;
use crate::rule_stretches::EachSection;
use crate::verdict::{self, Verdict};

/// Thermal rating commands.
#[derive(Subcommand)]
pub enum ThermalCommand {
    /// Steady-state ampacity for a maximum temperature (--max-temp), the
    /// temperature for a current (--current), or the temperature after a
    /// step of current (--current with --from-current).
    Ampacity(Box<AmpacityArgs>),
    /// Per section, the highest conductor temperature at which the ground
    /// and point clearances are met, and the ampacity at it per ambient
    /// case. Exit status 0: every section checked and with a limit; 1: a
    /// section below a rule at the lowest temperature already; 2: an error;
    /// 3: none, but not all checked (spans without ground under them, rules
    /// of other weather cases).
    ClearanceLimit(Box<LimitArgs>),
    /// Per section, the conductor temperature at a current (given, or the
    /// systems' operating currents of the line file) in the hottest of the
    /// ambient cases, the section solved at it and checked by the ground
    /// and point clearance rules: pass or fail, the least clearance. Exit
    /// status 0: all checked and pass; 1: some fail; 2: an error; 3: none
    /// fails, but not all checked.
    ClearanceCheck(Box<CheckArgs>),
}

/// Arguments of `ohl thermal ampacity`.
#[derive(Args)]
pub struct AmpacityArgs {
    /// Wire library: .ohlw file or directory (default: the shipped
    /// libraries/cables).
    #[arg(long)]
    library: Option<PathBuf>,
    /// Wire type id (`--cable` is still read).
    #[arg(long = "wire-type", alias = "cable")]
    cable: String,
    /// Ambient cases (.ohlta).
    #[arg(long)]
    ambient: PathBuf,
    /// Ambient case to run, by name (`*` `?` wildcards; repeatable;
    /// default: all).
    #[arg(long)]
    case: Vec<String>,
    /// Method: ieee738, cigre601 or cigre207.
    #[arg(long, default_value = "ieee738")]
    method: String,
    /// Maximum conductor temperature, °C: the ampacity.
    #[arg(long, conflicts_with = "current", required_unless_present = "current")]
    max_temp: Option<f64>,
    /// Current, A: the steady-state conductor temperature.
    #[arg(long)]
    current: Option<f64>,
    /// Current before the step, A: the temperature after switching from it
    /// (steady state) to --current.
    #[arg(long, requires = "current")]
    from_current: Option<f64>,
    /// Duration of the transient, s.
    #[arg(long, default_value_t = 3600.0)]
    duration: f64,
    /// Time step of the transient, s (default: the default values', else
    /// 10 s).
    #[arg(long)]
    time_step: Option<f64>,
    /// Default values (.ohldef, Criteria › Default values exported):
    /// emissivity, absorptivity, roughness, albedo and time step where the
    /// wire type or the case gives none (default: the program's).
    #[arg(long)]
    defaults: Option<PathBuf>,
    /// Print the transient every this many seconds.
    #[arg(long, default_value_t = 300.0)]
    print_every: f64,
    /// Heat capacity of the conductor, J/(m·K) (default: estimated from
    /// its materials).
    #[arg(long)]
    heat_capacity: Option<f64>,
    /// Write the results (per case; the transient: every step) as CSV.
    #[arg(long)]
    csv: Option<PathBuf>,
}

/// What the clearance commands check against, and how (shared by
/// `clearance-limit` and `clearance-check`).
#[derive(Args)]
pub struct TargetArgs {
    /// Line file (.ohl.json) or project file (.ohl).
    pub(crate) file: PathBuf,
    /// Wire library (default: a project's own, else the shipped
    /// libraries/cables).
    #[arg(long)]
    pub(crate) library: Option<PathBuf>,
    /// Structure type directory (default: a project's own, else the
    /// `Structures` folder next to the line).
    #[arg(long)]
    pub(crate) structures: Option<PathBuf>,
    /// Insulator library directory (default: a project's own, else
    /// libraries/insulators).
    #[arg(long)]
    pub(crate) insulators: Option<PathBuf>,
    /// Weather case file (.ohlwc, or the name of one of the project's own):
    /// the base case (--case) whose temperature is varied; default still air
    /// without ice.
    #[arg(long)]
    pub(crate) weather: Option<PathBuf>,
    /// The base weather case, by name.
    #[arg(long, requires = "weather")]
    pub(crate) case: Option<String>,
    /// Ambient cases (.ohlta): the ampacities at the limits
    /// (clearance-limit); the conductor temperature at the current
    /// (clearance-check, required there).
    #[arg(long)]
    pub(crate) ambient: Option<PathBuf>,
    /// Ambient case, by name (repeatable; default: all).
    #[arg(long)]
    pub(crate) ambient_case: Vec<String>,
    /// Method: ieee738, cigre601 or cigre207.
    #[arg(long, default_value = "ieee738")]
    pub(crate) method: String,
    /// Clearance rules (.ohlr): their ground and point rules are checked.
    #[arg(long)]
    pub(crate) rules: Option<PathBuf>,
    /// Required vertical ground clearance, m (adds a ground rule).
    #[arg(long)]
    pub(crate) clearance: Option<f64>,
    /// Survey points (CSV / XYZ) for the terrain surface.
    #[arg(long)]
    pub(crate) terrain: Option<PathBuf>,
    /// LiDAR tiles (LAS/LAZ file or directory).
    #[arg(long, conflicts_with = "terrain")]
    pub(crate) lidar: Option<PathBuf>,
    /// Point cloud stored in a project file (`FILE.ohl` or `FILE.ohl#name`).
    #[arg(long, conflicts_with_all = ["terrain", "lidar"])]
    pub(crate) pointcloud: Option<String>,
    /// Class scheme (.ohlc) of the LiDAR; default ASPRS LAS 1.4.
    #[arg(long)]
    pub(crate) lidar_classes: Option<PathBuf>,
    /// Role of the classes that make the terrain surface.
    #[arg(long, default_value = "ground")]
    pub(crate) ground_role: String,
    /// Half width of the LiDAR corridor around the spans, m.
    #[arg(long, default_value_t = 60.0)]
    pub(crate) corridor: f64,
    /// Longest triangle side of the LiDAR terrain surface, m.
    #[arg(long, default_value_t = 50.0)]
    pub(crate) max_edge: f64,
    /// Thin the LiDAR ground points: lowest point per cell of this size, m.
    #[arg(long)]
    pub(crate) thin: Option<f64>,
    /// The most points of the rules held in memory (13 bytes each): more are
    /// read again along each section, with the same results.
    #[arg(long, hide = true, default_value_t = ohl_io::rule_points::STRETCH)]
    pub(crate) held_points: usize,
    /// How much memory, in bytes, the pieces of the LiDAR ground made along
    /// the sections may take before those farthest away are let go, with the
    /// same results (the largest number: the ground made at once).
    #[arg(long, hide = true, default_value_t = ohl_io::ground_walk::HELD)]
    pub(crate) held_ground: usize,
    /// Only the sections on this route, by id (repeatable; with
    /// `--alignment`: on either): only they are solved, and the points and
    /// the ground read along them. An id the line does not have is refused.
    #[arg(long = "route")]
    pub(crate) routes: Vec<String>,
    /// Only the sections on this alignment, by id (repeatable). An id the
    /// line does not have is refused.
    #[arg(long = "alignment")]
    pub(crate) alignments: Vec<String>,
    /// Write one row per section as CSV.
    #[arg(long)]
    pub(crate) csv: Option<PathBuf>,
}

/// Arguments of `ohl thermal clearance-limit`.
#[derive(Args)]
pub struct LimitArgs {
    #[command(flatten)]
    pub(crate) targets: TargetArgs,
    /// Lowest conductor temperature tried, °C.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub(crate) min_temp: f64,
    /// Highest conductor temperature tried, °C.
    #[arg(long, default_value_t = 150.0)]
    pub(crate) max_temp: f64,
    /// Step of the upward scan, °C.
    #[arg(long, default_value_t = 10.0)]
    pub(crate) step: f64,
    /// Resolution of the limit, °C.
    #[arg(long, default_value_t = 0.5)]
    pub(crate) tolerance: f64,
}

/// Arguments of `ohl thermal clearance-check`.
#[derive(Args)]
pub struct CheckArgs {
    #[command(flatten)]
    targets: TargetArgs,
    /// Current, A rms per phase, in every phase section (shared by a
    /// bundle's subconductors); default: each section's system's operating
    /// current from the line file (`current_a`).
    #[arg(long)]
    current: Option<f64>,
}

/// Runs a thermal command.
pub fn run(command: ThermalCommand) -> ExitCode {
    match command {
        ThermalCommand::Ampacity(a) => crate::report(ampacity(&a)),
        ThermalCommand::ClearanceLimit(a) => verdict::exit(clearance_limit(&a)),
        ThermalCommand::ClearanceCheck(a) => verdict::exit(clearance_check(&a)),
    }
}

fn write_csv(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("written to {}", path.display());
    Ok(())
}

/// One line about a heat balance.
fn terms(b: &HeatBalance) -> String {
    let sun = match (b.solar.sun, b.solar.incidence) {
        (Some(s), Some(theta)) => format!(
            " (sun altitude {:.1}°, azimuth {:.1}°, {theta:.1}° to the line)",
            s.altitude, s.azimuth
        ),
        _ => String::new(),
    };
    format!(
        "Joule {:.2}, solar {:.2}{sun}, convection {:.2} ({}), radiation {:.2} W/m",
        b.joule,
        b.solar.heat,
        b.convection,
        b.convection_mode.as_str(),
        b.radiation
    )
}

fn ampacity(a: &AmpacityArgs) -> Result<(), String> {
    let method = Method::parse(&a.method)?;
    let library_path = a
        .library
        .clone()
        .unwrap_or_else(|| shipped_library("cables"));
    let library = crate::wires::load(&library_path)?;
    let cable = library
        .get(&a.cable)
        .ok_or_else(|| format!("wire type {} is not in {}", a.cable, library_path.display()))?;
    let defaults = match &a.defaults {
        Some(p) => std::fs::read_to_string(p)
            .map_err(|e| format!("{}: {e}", p.display()))
            .and_then(|t| {
                ohl_line::Defaults::parse(&t).map_err(|e| format!("{}: {e}", p.display()))
            })?,
        None => ohl_line::Defaults::default(),
    };
    let time_step = a.time_step.unwrap_or(defaults.thermal_time_step);
    let mut conductor = Conductor::from_cable(cable)
        .map_err(|e| e.to_string())?
        .with_defaults(&defaults);
    if let Some(mc) = a.heat_capacity {
        conductor.heat_capacity = vec![(mc, 0.0)];
    }
    let cases = AmbientCases::load(&a.ambient)?.select(&a.case)?;
    for n in ohl_thermal::sections::cable_notes(cable) {
        println!("{n}");
    }
    println!(
        "{} — {}, {} ambient cases",
        cable.name,
        method.title(),
        cases.len()
    );
    let mut csv = String::new();
    match (a.max_temp, a.current, a.from_current) {
        (Some(t), _, _) => {
            csv.push_str("case,max_temperature_c,ampacity_a,joule_w_per_m,solar_w_per_m,convection_w_per_m,radiation_w_per_m\n");
            for case in &cases {
                match ohl_thermal::ampacity(method, &conductor, case, t) {
                    Ok(b) => {
                        println!("  {:<24} {:>8.0} A at {t} °C", case.name, b.current);
                        println!("    {}", terms(&b));
                        let _ = writeln!(
                            csv,
                            "{},{t},{:.3},{:.4},{:.4},{:.4},{:.4}",
                            csv_field(&case.name),
                            b.current,
                            b.joule,
                            b.solar.heat,
                            b.convection,
                            b.radiation
                        );
                    }
                    Err(e) => println!("  {:<24} {e}", case.name),
                }
            }
        }
        (None, Some(i), None) => {
            csv.push_str("case,current_a,temperature_c,joule_w_per_m,solar_w_per_m,convection_w_per_m,radiation_w_per_m\n");
            for case in &cases {
                let b = ohl_thermal::temperature(
                    method,
                    &conductor,
                    case,
                    i,
                    &ohl_thermal::default_steady_budget(),
                )
                .map_err(|e| format!("{}: {e}", case.name))?;
                println!("  {:<24} {:>7.1} °C at {i} A", case.name, b.temperature);
                println!("    {}", terms(&b));
                let _ = writeln!(
                    csv,
                    "{},{i},{:.4},{:.4},{:.4},{:.4},{:.4}",
                    csv_field(&case.name),
                    b.temperature,
                    b.joule,
                    b.solar.heat,
                    b.convection,
                    b.radiation
                );
            }
        }
        (None, Some(i), Some(i0)) => {
            println!(
                "  heat capacity {:.0} J/(m·K) at 20 °C; time step {} s",
                conductor.heat_capacity_at(20.0),
                time_step
            );
            csv.push_str("case,time_s,temperature_c\n");
            for case in &cases {
                let budget = ohl_thermal::default_steady_budget();
                let start = ohl_thermal::temperature(method, &conductor, case, i0, &budget)
                    .map_err(|e| format!("{}: {e}", case.name))?;
                let end = ohl_thermal::temperature(method, &conductor, case, i, &budget)
                    .map_err(|e| format!("{}: {e}", case.name))?;
                let steps = ohl_thermal::transient(
                    method,
                    &conductor,
                    case,
                    start.temperature,
                    i,
                    a.duration,
                    time_step,
                )
                .map_err(|e| format!("{}: {e}", case.name))?;
                println!(
                    "  {}: {i0} A → {i} A, from {:.1} °C towards {:.1} °C",
                    case.name, start.temperature, end.temperature
                );
                let mut next = 0.0;
                for (k, (time, t)) in steps.iter().enumerate() {
                    if *time >= next - 1e-9 || k + 1 == steps.len() {
                        println!("    {:>8.0} s {:>7.1} °C", time, t);
                        next += a.print_every.max(time_step);
                    }
                    let _ = writeln!(csv, "{},{time},{t:.4}", csv_field(&case.name));
                }
            }
        }
        _ => return Err("give --max-temp or --current".into()),
    }
    if let Some(path) = &a.csv {
        write_csv(path, &csv)?;
    }
    Ok(())
}

/// What a clearance command works on: the line, the wires, the base
/// weather case, the ambient cases and what the rules check against.
struct Inputs {
    line: ohl_line::Line,
    library: ohl_cables::Library,
    base: ohl_weather::WeatherCase,
    ambient: Vec<Ambient>,
    prepared: crate::clearance_run::Prepared,
    /// The sections on the routes and alignments chosen; none: every one.
    chosen: Option<Chosen>,
}

impl Inputs {
    /// The sections solved and checked; none: every one.
    fn only(&self) -> Option<&BTreeSet<String>> {
        self.chosen.as_ref().map(Chosen::sections)
    }

    /// With routes chosen, the part of the line their sections are solved on
    /// and the notes are made of: what they read of it, as for `ohl line`.
    /// (On the whole line every temperature tried looks through all of it.)
    fn part(&self) -> Option<ohl_line::Line> {
        Some(self.chosen.as_ref()?.part(&self.line).line)
    }
}

/// The options that choose routes and alignments.
const CHOICE: [&str; 2] = ["--route", "--alignment"];

/// The sections of `line` on the routes and alignments `a` chooses, and what
/// the points are read for; none where it chooses none. (Each section is
/// solved on its own and compared with no other wire, so no other is needed.)
fn scope_of(
    a: &TargetArgs,
    line: &ohl_line::Line,
) -> Result<Option<crate::clearance_run::WiresOn>, String> {
    if a.routes.is_empty() && a.alignments.is_empty() {
        return Ok(None);
    }
    crate::zones_run::known_routes(line, &a.routes, &a.alignments, CHOICE)?;
    let (sections, _) = line.wires_on(&a.routes, &a.alignments);
    if sections.is_empty() {
        return Err("no section is on the routes and alignments chosen: nothing to check".into());
    }
    Ok(Some((sections, BTreeSet::new())))
}

/// The [`Inputs`] `a` asks for; the base case without `--weather` is
/// still air at `still` °C (its temperature is replaced).
fn prepare(a: &TargetArgs, still: f64) -> Result<Inputs, String> {
    let libs = crate::project::Libraries::resolve(
        &a.file,
        crate::project::GivenLibraries {
            cables: a.library.as_deref(),
            structures: a.structures.as_deref(),
            insulators: a.insulators.as_deref(),
            sections: None,
        },
    )?;
    libs.print_project(&a.file, &["cables", "structures", "insulators"]);
    // (A project's own weather cases, rules and ambient cases by name.)
    let named = |kind: &str, given: &Option<PathBuf>| given.as_ref().map(|p| libs.named(kind, p).0);
    let (weather, rules) = (named("weather", &a.weather), named("rules", &a.rules));
    let line = crate::project::load_line(&a.file)?;
    let mut line = ohl_session::libraries::resolved(line, &libs.structures, &libs.insulators)?.0;
    let library = crate::wires::load(&libs.cables)?;
    let base = match &weather {
        Some(path) => {
            let set = ohl_weather::WeatherCases::load(path)?;
            crate::reference_run::give_weather(&mut line, &set.cases);
            let name = a
                .case
                .clone()
                .ok_or("--weather needs --case: the base case whose temperature is varied")?;
            set.select(&[name], &[])?
                .into_iter()
                .next()
                .ok_or("no such weather case")?
        }
        None => ohl_weather::WeatherCase::still(
            "thermal limit",
            ohl_core::units::Temperature::from_celsius(still),
        ),
    };
    for n in crate::local::ignored(
        &line,
        ohl_line::local::Purpose::Clearance,
        std::slice::from_ref(&base),
        "This command never takes them",
    ) {
        println!("note: {n}");
    }
    let ambient: Vec<Ambient> = match &named("ambient", &a.ambient) {
        Some(p) => AmbientCases::load(p)?.select(&a.ambient_case)?,
        None => Vec::new(),
    };
    let scope = scope_of(a, &line)?;
    let on = ohl_clearance::CheckScope {
        routes: a.routes.clone(),
        alignments: a.alignments.clone(),
        ..Default::default()
    };
    let prepared = crate::clearance_run::prepare(
        &line,
        &crate::clearance_run::Options {
            terrain: a.terrain.as_deref(),
            lidar: a.lidar.as_deref(),
            pointcloud: a.pointcloud.as_deref(),
            lidar_classes: a.lidar_classes.as_deref(),
            ground_role: &a.ground_role,
            corridor: a.corridor,
            corridor_option: Some("--corridor"),
            max_edge: a.max_edge,
            thin: a.thin,
            rules: rules.as_deref(),
            clearance: a.clearance,
            cases: std::slice::from_ref(&base),
            // (Its wires are the spans': the jumpers are not checked.)
            wires: &ohl_clearance::WiresChecked::of(&line, &on, None).spans_only(),
            other_lines: &[],
            structures: &libs.structures,
            insulators: &libs.insulators,
            given: Default::default(),
            // Its terrain surfaces, for the ground rules naming one.
            project: crate::project::is_project(&a.file).then_some(a.file.as_path()),
            scope: scope.clone(),
            whole_ground: false,
            held_ground: crate::clearance_run::in_pieces(a.held_ground),
            held: a.held_points,
            time_limit: None,
        },
    )?;
    for n in prepared.method_notes(&line) {
        println!("note: {n}");
    }
    let line = prepared.by_method(line);
    let chosen = scope.and_then(|on| Chosen::of(&line, &on, &Default::default()));
    if let Some(c) = &chosen {
        println!("note: {}", c.words_alone(&line, CHOICE));
    }
    Ok(Inputs {
        line,
        library,
        base,
        ambient,
        prepared,
        chosen,
    })
}

/// "Rule span 2 vertical 4.99 m < 5.00 m".
fn governing_words(g: &ohl_thermal::limit::Governing) -> String {
    format!(
        "{} span {} {} {:.2} m {} {:.2} m",
        g.rule,
        g.span + 1,
        g.measure,
        g.clearance,
        if g.met() { "≥" } else { "<" },
        g.required
    )
}

/// The point cloud read as far as the rules look from the sections'
/// wires at `temperatures` (section id, °C) in weather case `base`
/// ([`ohl_thermal::limit::wires_at`],
/// [`crate::clearance_run::Prepared::read_for`]).
fn read_at(
    prepared: &mut crate::clearance_run::Prepared,
    line: &ohl_line::Line,
    library: &ohl_cables::Library,
    base: &ohl_weather::WeatherCase,
    temperatures: &[(String, f64)],
) -> Result<(), String> {
    if !prepared.reads_cloud() {
        return Ok(());
    }
    let read = line.reading_wires();
    let budget = ohl_thermal::limit::check_budget(temperatures.len());
    let wires = ohl_thermal::limit::wires_at(line, library, base, temperatures, &budget)?;
    prepared.read_for(&read, &base.name, &wires)
}

/// The limits of a line ([`search`]) and what they were searched with.
pub(crate) struct Searched {
    /// The line, its libraries resolved.
    pub line: ohl_line::Line,
    /// Its wires.
    pub library: ohl_cables::Library,
    /// The base case.
    pub base: ohl_weather::WeatherCase,
    /// The ambient cases of the ampacities.
    pub ambient: Vec<Ambient>,
    /// Their method.
    pub method: Method,
    /// The range.
    pub options: LimitOptions,
    /// The limits, a section each.
    pub limits: Vec<SectionLimit>,
    /// What of the line the notes are made of ([`Inputs::noted`]; none: the
    /// whole).
    noted: Option<ohl_line::Line>,
    /// The notes printed while the ground and the points were read.
    said: Vec<String>,
    /// Their cross-sections ([`ohl_reports::thermal_limit::drawn`]; empty:
    /// not asked for).
    pub drawn: Vec<Option<ohl_reports::thermal_limit::Drawn>>,
    /// How long the search took.
    pub took: std::time::Duration,
}

/// Searches the clearance-limited temperatures `l` asks for, with their
/// cross-sections where `draw`.
pub(crate) fn search(l: &LimitArgs, draw: bool) -> Result<Searched, String> {
    let a = &l.targets;
    let method = Method::parse(&a.method)?;
    let options = LimitOptions {
        min_temperature: l.min_temp,
        max_temperature: l.max_temp,
        scan_step: l.step,
        tolerance: l.tolerance,
    };
    options.validate()?;
    let inputs = prepare(a, l.min_temp)?;
    let (only, noted) = (inputs.only().cloned(), inputs.part());
    let only = only.as_ref();
    let Inputs {
        line,
        library,
        base,
        ambient,
        mut prepared,
        ..
    } = inputs;
    read_at(
        &mut prepared,
        &line,
        &library,
        &base,
        &options.ends(&line, only),
    )?;
    let surfaces: Vec<(String, &ohl_terrain::Terrain)> = prepared
        .surfaces
        .iter()
        .map(|(n, t)| (n.clone(), t))
        .collect();
    let points = EachSection::of(&prepared, &line)?;
    let mut feed =
        |classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)| points.feed(classes, visit);
    let mut at_section = |id: &str| points.next(id);
    let order = |id: &str| points.place(id);
    let mut targets = Targets {
        ground: prepared.ground.as_ref(),
        surfaces: &surfaces,
        point_classes: prepared.point_classes(),
        points: prepared.has_points.then_some(&mut feed as _),
        at_section: Some(&mut at_section),
        order: Some(&order),
        gaps: prepared.gaps.as_ref(),
    };
    let started = std::time::Instant::now();
    let solved = noted.as_ref().unwrap_or(&line);
    let rated = ohl_thermal::sections::ratings(solved, only);
    let budget = ohl_thermal::limit::default_budget(&options, rated);
    let mut limits = ohl_thermal::limit::clearance_limits_of(
        solved,
        &library,
        &base,
        prepared.rules(),
        &mut targets,
        &options,
        only,
        &budget,
        &mut |_, _| {},
    )?;
    points.whole()?;
    let took = started.elapsed();
    for l in &mut limits {
        for words in prepared.missing() {
            l.not_checked.other(words.clone());
        }
    }
    let drawn = if draw {
        ohl_reports::thermal_limit::drawn(
            &line,
            &library,
            &base,
            prepared.rules(),
            &limits,
            prepared.ground.as_ref(),
            &surfaces,
            &ohl_thermal::limit::check_budget(line.sections.len()),
        )?
    } else {
        Vec::new()
    };
    Ok(Searched {
        line,
        library,
        base,
        ambient,
        method,
        options,
        limits,
        noted,
        said: prepared.said().to_vec(),
        drawn,
        took,
    })
}

fn clearance_limit(l: &LimitArgs) -> Result<Verdict, String> {
    let a = &l.targets;
    let Searched {
        line,
        library,
        base,
        ambient,
        method,
        options,
        limits,
        noted,
        said: mut notes,
        took,
        ..
    } = search(l, false)?;
    let on = limits.iter().map(|l| l.section.clone()).collect();
    let noted = noted.as_ref().unwrap_or(&line);
    println!(
        "clearance-limited temperature of {} sections ({}–{} °C, ±{} °C; base case \"{}\"; {:.1?}):",
        limits.len(),
        options.min_temperature,
        options.max_temperature,
        options.tolerance,
        base.name,
        took
    );
    for n in ohl_thermal::limit::line_notes(noted, &library, Some(&on))
        .into_iter()
        .chain(ohl_thermal::sections::elevation_note(noted, &ambient))
    {
        println!("  {n}");
        notes.push(n);
    }
    // What the limits leave out, not on the safe side: each note once.
    for n in limits.iter().flat_map(|l| &l.notes) {
        if !notes.contains(n) {
            notes.push(n.clone());
            println!("  {n}");
        }
    }
    let mut not_checked = NotChecked::default();
    for l in &limits {
        not_checked.merge(l.not_checked.clone());
    }
    print_not_checked(&not_checked);
    let mut header =
        "section,cable,limit_c,status,rule,span,from_structure,to_structure,measure,clearance_m,required_m".to_owned();
    for c in &ambient {
        let _ = write!(header, ",{}", csv_field(&format!("ampacity_a {}", c.name)));
    }
    let mut csv = header + ",reason\n";
    for s in &limits {
        let (limit, status) = match &s.result {
            Ok(Limit::At(t)) => (Some(*t), format!("{t:.1} °C")),
            Ok(Limit::AboveRange) => (
                Some(options.max_temperature),
                format!("above {} °C", options.max_temperature),
            ),
            Ok(Limit::BelowRange) => (None, format!("below {} °C", options.min_temperature)),
            Ok(Limit::NotChecked) => (None, "NOT CHECKED".to_owned()),
            Err(e) => (None, format!("error: {e}")),
        };
        let governing = s.governing.as_ref().map_or(String::new(), |g| {
            format!("{} at {:.1} °C", governing_words(g), g.temperature)
        });
        // A limit found though some of its spans were not checked.
        let part = if s.result != Ok(Limit::NotChecked) && s.not_checked.can_lower() {
            "  (NOT ALL CHECKED: it can be lower)"
        } else {
            ""
        };
        // (Whose of several ways it is searched.)
        let wire = ohl_thermal::sections::named(&s.cable, s.under.as_deref());
        let head = format!(
            "  {:<12} {wire:<20} {status:<18} {governing}{part}",
            s.section
        );
        println!("{}", head.trim_end());
        let mut row = format!(
            "{},{},{},{},",
            csv_field(&s.section),
            csv_field(&wire),
            limit.map_or(String::new(), |t| format!("{t:.2}")),
            match &s.result {
                Ok(Limit::At(_)) => "limited",
                Ok(Limit::AboveRange) => "above_range",
                Ok(Limit::BelowRange) => "below_range",
                Ok(Limit::NotChecked) => "not_checked",
                Err(_) => "error",
            }
        );
        match &s.governing {
            Some(g) => {
                // The governing span's structures (2026-12-02).
                let [from, to] = line.span_structures(&s.section, g.span);
                let [cells, _] = governing_cells(g, [&from, &to]);
                row.push_str(&cells);
            }
            None => row.push_str(",,,,,,"),
        }
        let conductors = ohl_thermal::sections::conductors_of(&library, &s.wires);
        // Per phase, as OHL-Design gives it (2026-12-24; before, per
        // subconductor).
        let bundle = line
            .sections
            .iter()
            .find(|x| x.id == s.section)
            .map_or(1.0, |x| f64::from(x.bundle.max(1)));
        for c in &ambient {
            let rating = match (limit, &conductors) {
                (Some(t), Ok(of)) => of
                    .ampacity(method, c, t)
                    .map(|(b, whose)| (b.current * bundle, whose)),
                (_, Err(e)) => Err(e.clone()),
                (None, _) => Err("no limit".into()),
            };
            match &rating {
                Ok((i, whose)) => {
                    // Above the range: the rating at its top, a lower bound.
                    let at_least = if s.result == Ok(Limit::AboveRange) {
                        "at least "
                    } else {
                        ""
                    };
                    println!(
                        "      {:<24} {at_least}{i:.0} A per phase ({}{})",
                        c.name,
                        method.title(),
                        whose.map_or(String::new(), |w| format!(", the least: {w}"))
                    );
                    let _ = write!(row, ",{i:.1}");
                }
                Err(e) => {
                    println!("      {:<24} {e}", c.name);
                    row.push(',');
                }
            }
        }
        // Why there is no limit, or that it can be lower (2027-01-01).
        let reason = match &s.result {
            Err(e) => e.as_str(),
            Ok(Limit::NotChecked) => "nothing of it checked",
            Ok(_) if part.is_empty() => "",
            Ok(_) => "not all checked: it can be lower",
        };
        let _ = writeln!(csv, "{row},{}", csv_field(reason));
    }
    if let Some(path) = &a.csv {
        write_csv(path, &csv)?;
    }
    // Below a rule at the lowest temperature of the range already: broken.
    let below = limits
        .iter()
        .filter(|l| l.result == Ok(Limit::BelowRange))
        .count();
    let failed = limits.iter().filter(|l| l.result.is_err()).count();
    let left_out = not_checked.entries().len() + failed;
    Ok(Verdict::with_notes(below, left_out, &notes))
}

/// Says what was not checked.
fn print_not_checked(not: &NotChecked) {
    for n in not.notes() {
        println!("  {n}");
    }
    crate::clearance_run::print_spans(not);
}

/// `ohl thermal clearance-check`: per section the steady temperature at
/// the current (the hottest of the ambient cases), the section solved at
/// it in the base case, checked by the ground and point rules — the solve
/// and check of `clearance-limit`, at one temperature.
fn clearance_check(c: &CheckArgs) -> Result<Verdict, String> {
    let a = &c.targets;
    let method = Method::parse(&a.method)?;
    if a.ambient.is_none() {
        return Err(
            "--ambient: the ambient cases (.ohlta) the temperature at the current is found in"
                .into(),
        );
    }
    let current = match c.current {
        Some(i) if !(i.is_finite() && i >= 0.0) => {
            return Err(format!("--current {i}: a current ≥ 0 A"));
        }
        Some(i) => ohl_thermal::sections::Current::Given(i),
        None => ohl_thermal::sections::Current::Line,
    };
    let inputs = prepare(a, 15.0)?;
    let (only, part) = (inputs.only().cloned(), inputs.part());
    let only = only.as_ref();
    let Inputs {
        line,
        library,
        base,
        ambient,
        mut prepared,
        ..
    } = inputs;
    let solved = part.as_ref().unwrap_or(&line);
    let heats = ohl_thermal::sections::section_temperatures(
        solved, &library, method, &ambient, current, only,
    );
    // The sections with a temperature, at the hottest case's.
    let temps: Vec<(String, f64)> = heats
        .iter()
        .filter_map(|h| h.hottest().map(|(_, t)| (h.section.clone(), t)))
        .collect();
    if temps.is_empty() {
        let why = heats
            .iter()
            .find_map(|h| h.current.as_ref().err().cloned())
            .unwrap_or_else(|| "no section".into());
        return Err(format!(
            "no section has a temperature at the current ({why}): give --current A or the systems' operating currents in the line file"
        ));
    }
    read_at(&mut prepared, &line, &library, &base, &temps)?;
    let surfaces: Vec<(String, &ohl_terrain::Terrain)> = prepared
        .surfaces
        .iter()
        .map(|(n, t)| (n.clone(), t))
        .collect();
    let points = EachSection::of(&prepared, &line)?;
    let mut feed =
        |classes: &[u8], visit: &mut dyn FnMut(f64, f64, f64, u8)| points.feed(classes, visit);
    let mut at_section = |id: &str| points.next(id);
    let order = |id: &str| points.place(id);
    let mut targets = Targets {
        ground: prepared.ground.as_ref(),
        surfaces: &surfaces,
        point_classes: prepared.point_classes(),
        points: prepared.has_points.then_some(&mut feed as _),
        at_section: Some(&mut at_section),
        order: Some(&order),
        gaps: prepared.gaps.as_ref(),
    };
    let started = std::time::Instant::now();
    let checks = ohl_thermal::limit::clearance_at(
        solved,
        &library,
        &base,
        prepared.rules(),
        &mut targets,
        &temps,
        &ohl_thermal::limit::check_budget(ohl_thermal::sections::ratings(solved, only)),
        &mut |_, _| {},
    )?;
    points.whole()?;
    let mut notes = prepared.said().to_vec();
    let on = checks.iter().map(|c| c.section.clone()).collect();
    println!(
        "clearance at the current of {} sections ({}; the hottest of {} ambient cases; base case \"{}\"; {:.1?}):",
        heats.len(),
        method.title(),
        ambient.len(),
        base.name,
        started.elapsed()
    );
    for n in ohl_thermal::limit::line_notes(solved, &library, Some(&on))
        .into_iter()
        .chain(ohl_thermal::sections::elevation_note(solved, &ambient))
    {
        println!("  {n}");
        notes.push(n);
    }
    let mut not_checked = NotChecked::default();
    for k in &checks {
        not_checked.merge(k.not_checked.clone());
    }
    for words in prepared.missing() {
        not_checked.other(words.clone());
    }
    print_not_checked(&not_checked);
    let mut csv = "section,cable,current_a,bundle,temperature_c,ambient_case,status,rule,span,from_structure,to_structure,measure,clearance_m,required_m,margin_m,reason\n".to_owned();
    let (mut passed, mut failed) = (0, 0);
    for h in &heats {
        let check = checks.iter().find(|k| k.section == h.section);
        let (case, temp) = match h.hottest() {
            Some((k, t)) => (ambient[k].name.clone(), Some(t)),
            None => (String::new(), None),
        };
        let (status, words, g) = match (check, &h.current) {
            (_, Err(e)) => ("no_current", e.clone(), None),
            (None, Ok(_)) => (
                "error",
                h.cases
                    .iter()
                    .find_map(|r| r.as_ref().err().cloned())
                    .unwrap_or_default(),
                None,
            ),
            (Some(k), Ok(_)) => match &k.result {
                Ok(Some(g)) if g.met() => ("pass", governing_words(g), Some(g)),
                Ok(Some(g)) => ("fail", governing_words(g), Some(g)),
                Ok(None) => ("not_checked", "nothing of it checked".into(), None),
                Err(e) => ("error", e.clone(), None),
            },
        };
        match status {
            "pass" => passed += 1,
            "fail" => failed += 1,
            _ => {}
        }
        // (Whose of several ways it is rated.)
        let wire = ohl_thermal::sections::named(&h.cable, h.under.as_deref());
        let head = format!(
            "  {:<12} {wire:<20} {:>8} {:>9} {:<5} {}",
            h.section,
            h.current
                .as_ref()
                .map_or("—".into(), |i| format!("{i:.0} A")),
            temp.map_or("—".into(), |t| format!("{t:.1} °C")),
            match status {
                "pass" => "pass",
                "fail" => "FAIL",
                _ => "—",
            },
            words
        );
        println!("{}", head.trim_end());
        let _ = write!(
            csv,
            "{},{},{},{},{},{},{status},",
            csv_field(&h.section),
            csv_field(&wire),
            h.current.as_ref().map_or(String::new(), |i| format!("{i}")),
            h.bundle,
            temp.map_or(String::new(), |t| format!("{t:.2}")),
            csv_field(&case),
        );
        match g {
            Some(g) => {
                // The governing span's structures (2026-12-02).
                let [from, to] = line.span_structures(&h.section, g.span);
                let [cells, margin] = governing_cells(g, [&from, &to]);
                let _ = writeln!(csv, "{cells},{margin},");
            }
            // Why there is none (2027-01-01).
            None => {
                let _ = writeln!(csv, ",,,,,,,,{}", csv_field(&words));
            }
        }
    }
    // (An earthed section carries no operating current: nothing to check.)
    let phases = line.section_phases().unwrap_or_default();
    let not = heats
        .iter()
        .filter(|h| phases.get(&h.section).copied().flatten().is_some())
        .count()
        .saturating_sub(passed + failed);
    let more = match (not, not_checked.summary()) {
        (0, None) => String::new(),
        (0, Some(s)) => format!("; NOT ALL CHECKED: {s}"),
        (n, None) => format!("; {n} not checked"),
        (n, Some(s)) => format!("; {n} not checked; NOT ALL CHECKED: {s}"),
    };
    println!(
        "{passed} pass, {failed} fail{more}{}",
        crate::verdict::left_out_words(match not_checked.is_empty() {
            true => ohl_clearance::not_checked::left_out(&notes),
            false => 0,
        })
    );
    if let Some(path) = &a.csv {
        write_csv(path, &csv)?;
    }
    let left_out = not + not_checked.entries().len();
    Ok(Verdict::with_notes(failed, left_out, &notes))
}

/// The CSV cells of the clearance that governs, its span between `on`
/// (rule, span, structures, measure, clearance, required), and its margin.
pub(crate) fn governing_cells(g: &ohl_thermal::limit::Governing, on: [&str; 2]) -> [String; 2] {
    let [clearance, required, margin] =
        ohl_clearance::written::cells(g.clearance, Some(g.required));
    let cells = format!(
        "{},{},{},{},{},{clearance},{required}",
        csv_field(&g.rule),
        g.span + 1,
        csv_field(on[0]),
        csv_field(on[1]),
        g.measure,
    );
    [cells, margin]
}

#[cfg(test)]
mod tests {

    /// The wire type is given with `--wire-type`; `--cable`, its name
    /// before the glossary (2026-10-21), is still read.
    #[test]
    fn wire_type_flag_and_its_older_name() {
        #[derive(clap::Parser)]
        struct Cli {
            #[command(subcommand)]
            command: ThermalCommand,
        }
        for flag in ["--wire-type", "--cable"] {
            let cli = <Cli as clap::Parser>::try_parse_from([
                "ohl",
                "ampacity",
                flag,
                "acsr-x",
                "--ambient",
                "a.ohlta",
                "--max-temp",
                "80",
            ])
            .unwrap();
            let ThermalCommand::Ampacity(args) = cli.command else {
                panic!("not ampacity");
            };
            assert_eq!(args.cable, "acsr-x", "{flag}");
        }
    }
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The example line on its survey with a 5 m ground clearance, the
    /// base case "max temperature", every ambient case, CIGRE TB 601.
    fn targets(csv: Option<PathBuf>) -> TargetArgs {
        let ex = root().join("examples/synthetic-line");
        TargetArgs {
            file: ex.join("synthetic-line.ohl.json"),
            library: Some(root().join("libraries/cables")),
            structures: None,
            insulators: Some(root().join("libraries/insulators")),
            weather: Some(ex.join("weather-cases.ohlwc")),
            case: Some("max temperature".into()),
            ambient: Some(ex.join("thermal-ambient.ohlta")),
            ambient_case: Vec::new(),
            method: "cigre601".into(),
            rules: None,
            clearance: Some(5.0),
            terrain: Some(ex.join("synthetic-survey.csv")),
            lidar: None,
            pointcloud: None,
            lidar_classes: None,
            ground_role: "ground".into(),
            corridor: 60.0,
            max_edge: 50.0,
            thin: None,
            held_points: ohl_io::rule_points::STRETCH,
            held_ground: ohl_io::ground_walk::HELD,
            routes: Vec::new(),
            alignments: Vec::new(),
            csv,
        }
    }

    fn limit_args(targets: TargetArgs) -> LimitArgs {
        LimitArgs {
            targets,
            min_temp: 0.0,
            max_temp: 120.0,
            step: 10.0,
            tolerance: 0.5,
        }
    }

    /// The CSV row of section `id`.
    fn row(csv: &str, id: &str) -> Vec<String> {
        csv.lines()
            .find(|l| l.starts_with(&format!("{id},")))
            .unwrap()
            .split(',')
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn clearance_limit_of_the_example_line() {
        let out = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-thermal-limit-{}.csv", std::process::id())),
        );
        let mut t = targets(Some(out.clone()));
        t.ambient_case = vec!["winter night".into()];
        clearance_limit(&limit_args(t)).unwrap();
        let csv = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        let s2 = row(&csv, "S2");
        assert_eq!(s2[3], "limited");
        let t: f64 = s2[2].parse().unwrap();
        assert!((15.0..80.0).contains(&t), "{t}");
        assert_eq!((s2[5].as_str(), s2[8].as_str()), ("2", "vertical"));
        // The governing span's structures beside it (2026-12-02).
        let line =
            ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json"))
                .unwrap();
        let [from, to] = line.span_structures("S2", 1);
        assert!(!from.is_empty());
        assert_eq!(
            (s2[6].as_str(), s2[7].as_str()),
            (from.as_str(), to.as_str())
        );
        let amps: f64 = s2[11].parse().unwrap();
        assert!((500.0..2000.0).contains(&amps), "{amps}");
    }

    /// `clearance-check`: a small current keeps S2 cool and passing, a
    /// large one heats it past its clearance-limited temperature and fails
    /// it; the systems' operating current of the line file is the default;
    /// without any current, refused.
    #[test]
    fn clearance_check_at_a_current() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-thermal-check-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("check.csv");
        let check = |current: Option<f64>, file: Option<PathBuf>| {
            let mut t = targets(Some(out.clone()));
            if let Some(f) = file {
                t.file = f;
            }
            clearance_check(&CheckArgs {
                targets: t,
                current,
            })
            .map(|_| std::fs::read_to_string(&out).unwrap())
        };
        // The limit search's S2 limit, for comparison.
        let limits = dir.join("limit.csv");
        clearance_limit(&limit_args(targets(Some(limits.clone())))).unwrap();
        let limit: f64 = row(&std::fs::read_to_string(&limits).unwrap(), "S2")[2]
            .parse()
            .unwrap();
        let cool = check(Some(100.0), None).unwrap();
        let s2 = row(&cool, "S2");
        let t: f64 = s2[4].parse().unwrap();
        assert!(t < limit, "{t} {limit}");
        assert_eq!(s2[6], "pass");
        assert_eq!((s2[8].as_str(), s2[11].as_str()), ("2", "vertical"));
        let hot = check(Some(1500.0), None).unwrap();
        let s2 = row(&hot, "S2");
        let t: f64 = s2[4].parse().unwrap();
        assert!(t > limit, "{t} {limit}");
        assert_eq!(s2[6], "fail");
        let margin: f64 = s2[14].parse().unwrap();
        assert!(margin < 0.0, "{margin}");
        // No current anywhere: refused, saying how to give one.
        let e = check(None, None).unwrap_err();
        assert!(e.contains("--current"), "{e}");
        // The line's operating current is the default: the same as given.
        let mut line =
            ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json"))
                .unwrap();
        line.systems[0].current_a = Some(1500.0);
        let file = dir.join("with-current.ohl.json");
        std::fs::write(&file, line.to_json()).unwrap();
        let from_line = check(None, Some(file)).unwrap();
        assert_eq!(row(&from_line, "S2"), row(&hot, "S2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_surface_a_line_file_cannot_hold_is_reported() {
        // A ground rule naming a terrain surface, the line read from a line
        // file (no project, so no surfaces): refused, not passed.
        let rules = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-thermal-surface-{}.ohlr", std::process::id())),
        );
        std::fs::write(
            &rules,
            "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"t\"\n\n\
             [[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"5 m\"\n\
             surface = \"design TIN\"\n",
        )
        .unwrap();
        let mut t = targets(None);
        t.weather = None;
        t.case = None;
        t.ambient = None;
        t.rules = Some(rules.clone());
        t.clearance = None;
        let r = clearance_limit(&limit_args(t));
        let _ = std::fs::remove_file(&rules);
        let e = r.unwrap_err();
        assert!(e.contains("design TIN") && e.contains("Ground"), "{e}");
    }

    #[test]
    fn ampacity_temperature_and_transient() {
        let ex = root().join("examples/synthetic-line");
        let out = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-thermal-amp-{}.csv", std::process::id())),
        );
        let args = |max_temp, current, from_current| AmpacityArgs {
            library: Some(root().join("libraries/cables")),
            cable: "acsr-drake-26-7".into(),
            ambient: ex.join("thermal-ambient.ohlta"),
            case: Vec::new(),
            method: "ieee738".into(),
            max_temp,
            current,
            from_current,
            duration: 600.0,
            time_step: None,
            defaults: None,
            print_every: 300.0,
            heat_capacity: None,
            csv: Some(out.clone()),
        };
        ampacity(&args(Some(80.0), None, None)).unwrap();
        let csv = std::fs::read_to_string(&out).unwrap();
        assert_eq!(csv.lines().count(), 4);
        ampacity(&args(None, Some(900.0), None)).unwrap();
        ampacity(&args(None, Some(900.0), Some(400.0))).unwrap();
        let csv = std::fs::read_to_string(&out).unwrap();
        // Three cases, 61 times each.
        assert_eq!(csv.lines().count(), 1 + 3 * 61);
        let _ = std::fs::remove_file(&out);
    }
}
