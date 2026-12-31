// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl zones`: the check of the desktop application's **Vertical
//! clearances…** and **Radial clearances…** windows without the window
//! ([`ohl_clearance::zone::run_zone_check`]): the zone, the rules, the
//! wind and what is solved come from a rule file (`.ohlr`, its `[check]`
//! and `[wind]`), the targets from the project — its point cloud and its
//! terrain surface — or from files given.
//!
//! Exit status ([`crate::verdict`]): 0 all checked with no violation, 1
//! with violations, 2 on an error, 3 with no violation found but not all
//! checked (spans without ground under them, rules without their weather
//! cases, surface or points).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ohl_clearance::zone::{self, Measure, Zone, ZoneCheckResult, ZoneFinding, ZoneGround};
use ohl_clearance::{RuleSet, Target, WindSteps};
use ohl_core::budget::Budget;
use ohl_core::text::csv_field;
use ohl_lidar::survey::SurveySplit;
use ohl_terrain::Terrain;
use ohl_weather::WeatherCases;

use crate::verdict::{self, Verdict};

/// The project setting naming the weather case file used last (as the
/// desktop application keeps it: a path, or the name of one of the
/// project's own weather case files).
const WEATHER_SETTING: &str = "app.weather";
/// The project setting naming the surface the checks use.
const CHECK_SURFACE_SETTING: &str = "app.check_surface";
/// The project setting of earlier builds with the active surface (JSON).
const SURFACES_SETTING: &str = "app.surfaces";

/// Arguments of `ohl zones`.
#[derive(clap::Args, Clone)]
pub struct ZonesArgs {
    /// Line file (.ohl.json) or project file (.ohl).
    pub file: PathBuf,
    /// Clearance rules (.ohlr; for a project, also the name of one of its
    /// own): the rules of one measure (vertical or radial) with ground or
    /// LiDAR class targets; its `[check]` (circuits, method, search
    /// distance) and `[wind]` are used.
    #[arg(long)]
    pub rules: PathBuf,
    /// The measure checked, when the rule file has both: vertical or
    /// radial.
    #[arg(long)]
    pub measure: Option<String>,
    /// Weather case file (.ohlwc; for a project, also the name of one of
    /// its own) (default: the file of the same name as the rule file, next
    /// to it or in a `weather` folder beside it — a design code's preset;
    /// else the project's weather case file used last, else its first).
    #[arg(long)]
    pub weather: Option<PathBuf>,
    /// Weather case to check, by name (`*` and `?` wildcards; repeatable;
    /// default: every case of the rules).
    #[arg(long)]
    pub case: Vec<String>,
    /// Point cloud: a project file (`FILE.ohl` or `FILE.ohl#name`) or a
    /// COPC file (`FILE.copc.laz`) (default: the project's own cloud, if
    /// it holds one).
    #[arg(long)]
    pub cloud: Option<String>,
    /// Read no point cloud (the ground only).
    #[arg(long, conflicts_with = "cloud")]
    pub no_cloud: bool,
    /// Survey points (CSV / XYZ) for the terrain surface (default: the
    /// project's surface of the checks, else its active surface, else the
    /// ground classes of the point cloud).
    #[arg(long)]
    pub terrain: Option<PathBuf>,
    /// A terrain surface stored in the project, by name, as the ground.
    #[arg(long, conflicts_with = "terrain")]
    pub surface: Option<String>,
    /// Class scheme (.ohlc) of the LiDAR (default: the point cloud's own,
    /// else ASPRS LAS 1.4): the classes of the rules' roles.
    #[arg(long)]
    pub lidar_classes: Option<PathBuf>,
    /// Wire library: .ohlw file or directory (default: a project's own,
    /// else the shipped libraries/cables).
    #[arg(long)]
    pub library: Option<PathBuf>,
    /// Structure type directory (.ohls), for typed structures (default: a
    /// project's own, else the `Structures` folder next to the line or
    /// project file).
    #[arg(long)]
    pub structures: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli) (default: a project's
    /// own, else the shipped libraries/insulators).
    #[arg(long)]
    pub insulators: Option<PathBuf>,
    /// LiDAR points farther from the wires are ignored, m (overrides the
    /// rule file's `search_distance`).
    #[arg(long)]
    pub search_distance: Option<f64>,
    /// Check only these circuits, by id or name (repeatable; `""`:
    /// sections in none; overrides the rule file's `circuits`; an unknown
    /// circuit is refused).
    #[arg(long)]
    pub circuits: Vec<String>,
    /// Check only the sections and jumpers on this route, by id
    /// (repeatable; with `--alignment`: on either; overrides the rule
    /// file's `routes` and `alignments`; an unknown id is refused).
    #[arg(long = "route")]
    pub routes: Vec<String>,
    /// Take the structures' local conditions: their factors on the wind and
    /// the ice of their spans, as **Use local conditions** in OHL-Design
    /// (also taken when the rule file says `local = true` under
    /// `[check]`).
    #[arg(long)]
    pub local: bool,
    /// Check only the sections and jumpers on this alignment, by id
    /// (repeatable; see `--route`).
    #[arg(long = "alignment")]
    pub alignments: Vec<String>,
    /// Solve every section by this method: fe (finite elements) or rs
    /// (ruling span) (overrides the rule file's `method`).
    #[arg(long)]
    pub method: Option<String>,
    /// Also check each span anywhere on its swing arc between still air
    /// and the full blowouts (the rule file's `[wind] arc = true`): three
    /// solves per windy case, a closed-form distance per point.
    #[arg(long)]
    pub swing_arc: bool,
    /// The swing band's margin, m (the rule file's `[wind] band_margin`;
    /// default 0.15 m, the measured worst excess of the intermediate
    /// pressures plus an allowance, conservative): every distance to a
    /// band is taken this much smaller; a smaller value is on the user's
    /// responsibility.
    #[arg(long)]
    pub band_margin: Option<f64>,
    /// The jumpers' swing band margin, m (the rule file's `[wind]
    /// jumper_band_margin`; default 0 m, no widening — the jumper's band
    /// then does not hold it between its blowouts: on the user's
    /// responsibility, a value to enter for their jumpers; exact: the
    /// wind steps).
    #[arg(long)]
    pub jumper_band_margin: Option<f64>,
    /// A swing band level at least every this many Pa (the rule file's
    /// `[wind] band_spacing`; default 200 Pa): the band also holds the
    /// wire solved at wind pressures between still air and the full one
    /// at most this far apart, evenly (each level one more solve per side;
    /// measured: the wire between two levels lies outside the band by
    /// about 0.3 mm per pascal of their spacing, 0.063 m at 200 Pa, within
    /// the 0.15 m margin — see the theory, Wind positions). 0: still air
    /// and the blowouts alone, as before 2026-11-16 (not on the safe
    /// side, said); above 200 Pa said not on the safe side.
    #[arg(long, value_name = "PA")]
    pub band_spacing: Option<f64>,
    /// At first (2026-11-16): the levels as a count a side (at least one
    /// every 200 Pa), read as it asked; --band-spacing replaces it.
    #[arg(long, hide = true)]
    pub band_levels: Option<usize>,
    /// Step the wind by this many Pa from 0 up to each case's pressure
    /// (the rule file's `[wind] steps` and `step`).
    #[arg(long)]
    pub wind_step: Option<f64>,
    /// The sides the wind blows from: both, left or right (the rule
    /// file's `[wind] sides`).
    #[arg(long)]
    pub wind_sides: Option<String>,
    /// Write every finding (the violations, then each rule's lowest
    /// clearance) as CSV.
    #[arg(long)]
    pub csv: Option<PathBuf>,
    /// Stop after this many seconds (solving and reading the points)
    /// (default: 900 s and 20 s more per million LiDAR points of the
    /// rules' classes in the cloud, as the desktop windows).
    #[arg(long)]
    pub time_limit: Option<f64>,
}

/// `ohl zones`, with its exit status.
pub fn command(args: &ZonesArgs) -> ExitCode {
    verdict::exit(run_full(args).map(|c| c.verdict()))
}

/// The measure of a rule set's ground and point rules: the only one, or
/// the one asked for.
fn measure_of(set: &RuleSet, asked: Option<&str>) -> Result<Measure, String> {
    let ours = set
        .rules
        .iter()
        .filter(|r| matches!(r.target, Target::Ground | Target::Points { .. }));
    let (mut vertical, mut radial) = (false, false);
    for r in ours {
        vertical |= r.vertical.is_some();
        radial |= r.radial.is_some();
    }
    match asked {
        Some("vertical") => Ok(Measure::Vertical),
        Some("radial") => Ok(Measure::Radial),
        Some(other) => Err(format!("--measure {other}: write vertical or radial")),
        None => match (vertical, radial) {
            (true, false) => Ok(Measure::Vertical),
            (false, true) => Ok(Measure::Radial),
            (true, true) => Err(
                "the rule file has vertical and radial clearances: choose one with --measure \
                 vertical or --measure radial"
                    .into(),
            ),
            (false, false) => Err(
                "the rule file has no vertical or radial clearance to the ground or to LiDAR \
                 classes"
                    .into(),
            ),
        },
    }
}

/// Refuses a route or an alignment id the line does not have
/// (`--route`, `--alignment`; `ohl line --clearance-route`,
/// `--clearance-alignment`), in the words of a rule file's refusal
/// (decided 2026-12-15): every unknown id, the line's ids of that kind.
pub fn known_routes(
    line: &ohl_line::Line,
    routes: &[String],
    alignments: &[String],
    flags: [&str; 2],
) -> Result<(), String> {
    ohl_clearance::rules::routes_known_as(line, routes, alignments, flags)
}

/// Opens a project file (`None`: a line file).
fn session_of(file: &Path) -> Result<Option<ohl_session::Session>, String> {
    if !crate::project::is_project(file) {
        return Ok(None);
    }
    crate::project::open_read_only(file).map(Some)
}

/// The weather cases: given, the preset's (same name as the rule file),
/// else the project's used last, else the project's first weather case
/// file; with where they come from. A project is a file from anybody: the
/// file it names as used last is one of its own, never one of this
/// computer's by its path (that one is said, to give it with `--weather`).
fn weather_cases(
    args: &ZonesArgs,
    session: Option<&ohl_session::Session>,
    libs: &crate::project::Libraries,
) -> Result<(WeatherCases, String), String> {
    if let Some(p) = &args.weather {
        return Ok((WeatherCases::load(p)?, libs.describe(p)));
    }
    let ext = ohl_weather::WEATHER_FILE_EXTENSION;
    if let (Some(dir), Some(stem)) = (args.rules.parent(), args.rules.file_stem()) {
        let name = format!("{}.{ext}", stem.to_string_lossy());
        for p in [dir.join(&name), dir.join("../weather").join(&name)] {
            if p.is_file() {
                return Ok((WeatherCases::load(&p)?, libs.describe(&p)));
            }
        }
    }
    let mut outside = String::new();
    if let Some(s) = session
        && let Ok(Some(used)) = s.setting(WEATHER_SETTING)
    {
        // One of the project's own weather case files.
        let own = s.library_files("weather").map_err(|e| e.to_string())?;
        if let Some((name, text)) = own.iter().find(|(n, _)| *n == used) {
            let set = WeatherCases::parse(text).map_err(|e| format!("{name}: {e}"))?;
            return Ok((set, format!("{name} (the project's)")));
        }
        let shown: String = used.chars().take(200).collect();
        outside = format!(
            "; those used last are not in the project ({shown:?}): to take them, give the file \
             with --weather"
        );
    }
    if let Some(p) = libs.first("weather") {
        let from = libs.describe(&p);
        return Ok((WeatherCases::load(&p)?, format!("{from}{outside}")));
    }
    Err(format!("no weather case file: give --weather{outside}"))
}

/// The point cloud: given, else the project's own (if it holds one).
fn cloud_of(args: &ZonesArgs) -> Result<Option<String>, String> {
    if args.no_cloud {
        return Ok(None);
    }
    match &args.cloud {
        Some(c) => Ok(Some(c.clone())),
        None => project_cloud(&args.file),
    }
}

/// The point cloud of `file`, where it is a project that has one. One whose
/// clouds do not read is an error, not a project without.
pub(crate) fn project_cloud(file: &Path) -> Result<Option<String>, String> {
    if !ohl_core::files::is_project_file(file) {
        return Ok(None);
    }
    let clouds = ohl_pointcloud::of_spec::clouds_of(file)?;
    Ok((!clouds.is_empty()).then(|| file.display().to_string()))
}

/// A surface stored in the project.
fn stored_surface(session: &ohl_session::Session, name: &str) -> Result<Terrain, String> {
    let (points, triangles) = session.surface(name).map_err(|e| format!("{name}: {e}"))?;
    Terrain::from_mesh(points, triangles).map_err(|e| format!("{name}: {e}"))
}

/// What the points of the project's cloud and the surfaces built from them
/// (`surfaces`, by name; `points`: the cloud itself is read) leave out where
/// files of an import are lost and gone on without, in the words of a list
/// of what was not checked.
pub(crate) fn missing_points(
    file: &Path,
    s: &ohl_session::Session,
    surfaces: &[&str],
) -> Result<Vec<String>, String> {
    use ohl_pointcloud::importing::{built_without_words, names, without_words};
    let mut now = Vec::new();
    for cloud in ohl_pointcloud::of_spec::clouds_of(file)? {
        let spec = format!("{}#{cloud}", file.display());
        now.extend(ohl_pointcloud::of_spec::missing_of(&spec)?);
    }
    let is_now = |f: &String| now.iter().any(|n| &names(std::slice::from_ref(n)) == f);
    let (mut lidar, mut out) = (false, Vec::new());
    for i in s.surfaces().map_err(|e| e.to_string())? {
        if !surfaces.contains(&i.name.as_str()) || ohl_lidar::cell_of_source(&i.source).is_none() {
            continue;
        }
        lidar = true;
        let mut then = ohl_lidar::without_of_source(&i.source);
        then.retain(|f| !is_now(f));
        out.extend(built_without_words(&i.name, &then));
    }
    out.extend(lidar.then(|| without_words(&now)).flatten());
    Ok(out)
}

/// The name of the stored surface that is the ground: `surface`, else the
/// project's surface of the checks, else its active surface (none: no such
/// setting).
pub(crate) fn ground_surface(s: &ohl_session::Session, surface: Option<&str>) -> Option<String> {
    let active = || {
        s.setting(SURFACES_SETTING)
            .ok()
            .flatten()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("active")?.as_str().map(str::to_owned))
    };
    (surface.map(str::to_owned))
        .or_else(|| s.setting(CHECK_SURFACE_SETTING).ok().flatten())
        .or_else(active)
}

/// A surface stored in the project as the ground: `surface` by name, else
/// the project's surface of the checks, else its active surface (none:
/// no such setting); with where it comes from, in words. Also `ohl
/// report`'s.
pub(crate) fn stored_ground(
    s: &ohl_session::Session,
    surface: Option<&str>,
) -> Result<Option<(Terrain, String)>, String> {
    // A stored surface in words: built from LiDAR said (help review
    // 2026-12-06, Q12).
    let named = |s: &ohl_session::Session, name: &str| {
        let cell = s
            .surfaces()
            .ok()
            .and_then(|v| v.into_iter().find(|i| i.name == name))
            .and_then(|i| ohl_lidar::cell_of_source(&i.source));
        match cell {
            Some(c) => format!("surface {name} (built from LiDAR: lowest point per {c} m cell)"),
            None => format!("surface {name}"),
        }
    };
    match ground_surface(s, surface) {
        Some(name) => Ok(Some((stored_surface(s, &name)?, named(s, &name)))),
        None => Ok(None),
    }
}

/// What a command says where it was given no ground and the project names
/// none, though it keeps surfaces to choose from: `lidar`, it takes the one
/// made from the LiDAR points, else none ([`ohl_session::surfaces::not_chosen_words`],
/// OHL-Design's words).
pub(crate) fn no_ground_chosen(s: &ohl_session::Session, lidar: bool) -> Option<String> {
    let names: Vec<String> = (s.surfaces().ok()?.into_iter()).map(|i| i.name).collect();
    ohl_session::surfaces::not_chosen_words(
        &names,
        "for this run",
        lidar,
        "give --surface NAME, or choose the surface of the checks in OHL-Design (Project › \
         Terrain › Terrain surfaces (TIN)…, column \"checks\")",
    )
}

/// The survey file's points (`--terrain`) sorted by the class scheme's
/// survey codes (O28): the ground's points and the targets.
fn read_survey(
    path: &std::path::Path,
    scheme: &ohl_lidar::ClassScheme,
) -> Result<SurveySplit, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let points = ohl_terrain::read_points(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut split = ohl_lidar::survey::split_owned(points, scheme, "ground");
    if split.no_height.1 == 0 {
        // Said by the check of the ground made from them.
        split.no_height.0 = 0;
    }
    Ok(split)
}

/// The survey's coded points without a height, as not checked.
pub(crate) fn coded_without_height(s: &SurveySplit) -> Option<String> {
    let n = s.no_height.1;
    (n > 0).then(|| {
        format!(
            "{n} coded survey point{} without a height",
            if n == 1 { "" } else { "s" }
        )
    })
}

/// The ground: survey points given, a surface named, the project's surface
/// of the checks, its active surface; else, to be built from the ground
/// classes of the point cloud along the spans ([`cloud_ground`], as the
/// desktop application does) once the wires are solved; with where it
/// comes from.
fn ground_of(
    args: &ZonesArgs,
    session: Option<&ohl_session::Session>,
    cloud: Option<&str>,
    (scheme, survey): (&ohl_lidar::ClassScheme, Option<&SurveySplit>),
) -> Result<Option<(GroundFrom, String)>, String> {
    if let (Some(p), Some(survey)) = (&args.terrain, survey) {
        // The points that stay ground by their codes (O28).
        let t = Terrain::from_points(&survey.ground, None)
            .map_err(|e| format!("{}: {e}", p.display()))?;
        return Ok(Some((
            GroundFrom::Surface(t),
            format!("survey file {}", p.display()),
        )));
    }
    if let Some(s) = session
        && let Some((t, from)) = stored_ground(s, args.surface.as_deref())?
    {
        return Ok(Some((GroundFrom::Surface(t), from)));
    }
    if args.surface.is_some() {
        return Err("--surface: a project file holds the surfaces".into());
    }
    let Some(spec) = cloud else {
        return Ok(None);
    };
    let classes = scheme.codes_with_role("ground");
    if classes.is_empty() {
        return Ok(None);
    }
    let from = format!("LiDAR ground: lowest point per 1 m cell (classes {classes:?} of {spec})");
    Ok(Some((
        GroundFrom::Cloud {
            spec: spec.to_owned(),
            classes,
        },
        from,
    )))
}

/// Where [`ground_of`] has the ground from.
enum GroundFrom {
    /// A surface there is.
    Surface(Terrain),
    /// The ground classes of a point cloud, read by [`cloud_ground`].
    Cloud { spec: String, classes: Vec<u8> },
}

/// How far beside the spans' chords the ground of a point cloud is read at
/// least, m (the desktop application's `--corridor`).
const GROUND_CORRIDOR: f64 = 60.0;

/// The ground from the points of `classes` of the cloud `spec` within
/// `width` of the spans' chords (at least [`GROUND_CORRIDOR`]): the lowest
/// point per square metre, triangles of up to 50 m (the desktop
/// application's LiDAR ground). None: too few points.
fn cloud_ground(
    line: &ohl_line::Line,
    spec: &str,
    classes: &[u8],
    width: f64,
    budget: &Budget,
) -> Result<Option<Terrain>, String> {
    let source = ohl_pointcloud::of_spec::open_whole_read_only(spec)?;
    let corridor = ohl_lidar::Corridor::along_spans(line, width.max(GROUND_CORRIDOR));
    let mut lowest = ohl_lidar::LowestPerCell::new(Some(1.0));
    source.visit(Some(&corridor), Some(classes), budget, &mut |x, y, z, _| {
        lowest.add(x, y, z)
    })?;
    if lowest.points().len() < 3 {
        println!("ground: none (no points of its classes along the spans)");
        return Ok(None);
    }
    if let Some(n) = ohl_clearance::reach::read_within(
        width,
        GROUND_CORRIDOR,
        &format!("{GROUND_CORRIDOR} m otherwise"),
    ) {
        println!("ground: {n}");
    }
    lowest
        .terrain(Some(50.0))
        .map(Some)
        .map_err(|e| e.to_string())
}

/// A check run by [`run_full`]: its result, the measure, the LiDAR class
/// scheme and the line as checked.
pub struct Checked {
    /// The result, its notes with those printed before it ran (on the
    /// rules, the survey and the points; 2026-12-29: before, neither its
    /// report nor its exit status had them).
    pub result: ZoneCheckResult,
    /// Vertical or radial.
    pub measure: Measure,
    /// The classes of the rules' roles.
    pub scheme: ohl_lidar::ClassScheme,
    /// The line.
    pub line: ohl_line::Line,
}

impl Checked {
    /// What the check says as a whole: every note printed that says
    /// something is not checked leaves it open.
    fn verdict(&self) -> Verdict {
        let zone = &self.result.zone;
        Verdict::with_notes(
            self.result.violations(),
            zone.not_checked.entries().len(),
            &zone.notes,
        )
    }
}

/// Runs the check and prints its report (and writes the CSV): with what the
/// clearance report needs.
pub fn run_full(args: &ZonesArgs) -> Result<Checked, String> {
    // A project's own libraries (unless given), and its own rule and
    // weather case files by name.
    let libs = crate::project::Libraries::resolve(
        &args.file,
        crate::project::GivenLibraries {
            cables: args.library.as_deref(),
            structures: args.structures.as_deref(),
            insulators: args.insulators.as_deref(),
            sections: None,
        },
    )?;
    let mut own = args.clone();
    own.rules = libs.named("rules", &args.rules).0;
    own.weather = args.weather.as_deref().map(|w| libs.named("weather", w).0);
    let args = &own;
    if args.time_limit.is_some_and(|t| !(t.is_finite() && t > 0.0)) {
        return Err("--time-limit must be > 0 s".into());
    }
    let started = Instant::now();
    let (library, insulators, structures) = (&libs.cables, &libs.insulators, &libs.structures);
    let (mut line, _) = crate::project::load_resolved(&args.file, structures, insulators)?;
    let library = crate::wires::load(library)?;
    let session = session_of(&args.file)?;

    // The rules, their measure, zone, wind and check.
    let set = RuleSet::load_with(&args.rules, &(&line.defaults).into())?;
    let measure = measure_of(&set, args.measure.as_deref())?;
    let cloud = cloud_of(args)?;
    let scheme = match (&args.lidar_classes, &cloud) {
        (Some(p), _) => ohl_lidar::ClassScheme::load(p)?,
        (None, Some(spec)) => ohl_pointcloud::of_spec::scheme_of(
            ohl_pointcloud::of_spec::open_read_only(spec)?.as_ref(),
        )?,
        (None, None) => ohl_lidar::ClassScheme::asprs(),
    };
    let imported = zone::from_rule_set(
        &set,
        measure,
        |role| scheme.codes_with_role(role),
        &zone::line_voltages(&line),
    );
    if imported.rules.is_empty() {
        return Err(format!(
            "no {} rule to the ground or to LiDAR classes in {}{}",
            measure.as_str(),
            libs.describe(&args.rules),
            if imported.notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", imported.notes.join("; "))
            }
        ));
    }
    let mut z = Zone::with_defaults(measure, &line.defaults);
    if let Some(w) = imported.width {
        z.width = w;
    }
    if let Some(d) = imported.depth {
        z.depth = d;
    }
    let mut wind = imported.wind.unwrap_or_default();
    if args.swing_arc {
        wind.arc = true;
    }
    if let Some(m) = args.band_margin {
        if let Some(e) = ohl_clearance::rules::band_margin_problem(m) {
            return Err(format!("--band-margin: {e}"));
        }
        wind.band_margin = m;
    }
    if let Some(m) = args.jumper_band_margin {
        if let Some(e) = ohl_clearance::rules::band_margin_problem(m) {
            return Err(format!("--jumper-band-margin: {e}"));
        }
        wind.jumper_band_margin = m;
    }
    wind.band_levels = ohl_clearance::positions::BandLevels::from_options(
        args.band_spacing,
        args.band_levels,
        wind.band_levels,
    )
    .map_err(|e| format!("--band-spacing: {e}"))?;
    if let Some(step) = args.wind_step {
        if !(step.is_finite() && step > 0.0) {
            return Err("--wind-step must be > 0 Pa".into());
        }
        wind.stepped = true;
        wind.step = step;
    }
    if let Some(sides) = &args.wind_sides {
        wind.sides =
            ohl_clearance::WindSides::parse(sides).map_err(|e| format!("--wind-sides: {e}"))?;
    }
    let mut check = imported.check.clone().unwrap_or_default();
    if let Some(d) = args.search_distance {
        if !(d.is_finite() && d > 0.0) {
            return Err("--search-distance must be > 0 m".into());
        }
        check.search_distance = Some(d);
    }
    if !args.circuits.is_empty() {
        // By id or name: the circuits' names (an unknown one refused).
        check.circuits = line
            .circuit_names_for(&args.circuits)
            .map_err(|e| format!("--circuits: {e}"))?;
    } else {
        // The rule file's list: an unknown name refused too (its wires
        // would be left out unsaid), before the points are read.
        check
            .circuits_known(&line)
            .map_err(|e| format!("{}: {e}", libs.describe(&args.rules)))?;
    }
    if !args.routes.is_empty() || !args.alignments.is_empty() {
        known_routes(
            &line,
            &args.routes,
            &args.alignments,
            ["--route", "--alignment"],
        )?;
        check.routes = args.routes.clone();
        check.alignments = args.alignments.clone();
    } else {
        // The rule file's routes and alignments: an unknown id refused
        // too (its wires would be left out unsaid), before the points are
        // read.
        check
            .routes_known(&line)
            .map_err(|e| format!("{}: {e}", libs.describe(&args.rules)))?;
    }
    if let Some(m) = &args.method {
        check.method =
            Some(ohl_clearance::rules::parse_method(m).map_err(|e| format!("--method {e}"))?);
    }
    z.search = check.search_distance;
    // "Down to the ground" by the terrain's classes (decided 2026-11-11):
    // the rules that do not give it take it when all their classes are
    // classes the terrain surface is built from; said with the notes.
    let mut rules = imported.rules;
    let by_default =
        zone::default_to_ground(&mut rules, measure, &scheme.codes_with_role("ground"));

    // The weather cases and the wind positions.
    let (weather, weather_from) = weather_cases(args, session.as_ref(), &libs)?;
    crate::reference_run::give_weather(&mut line, &weather.cases);
    let cases = weather.select(&args.case, &[])?;
    let gone = ohl_clearance::case_names::not_in_project(
        &rules,
        weather.cases.iter().map(|c| c.name.as_str()),
    );
    let (line, local) = crate::local::conditions(
        line,
        ohl_line::local::Purpose::Clearance,
        &cases,
        crate::local::asked(args.local, &set),
        crate::local::TO_TAKE,
    );
    let states = zone::wind_states(&cases, |n| rules.iter().any(|r| r.applies(n)), &wind);
    if states.is_empty() {
        return Err(format!(
            "no weather case of the rules in {weather_from}{}",
            if args.case.is_empty() {
                ""
            } else {
                " (of those chosen with --case)"
            }
        ));
    }

    // The targets: the ground of the rules naming no surface, and the
    // surfaces the others name (read from the project).
    let mut named: Vec<(String, Terrain)> = Vec::new();
    for r in rules.iter().filter(|r| r.ground) {
        if let Some(n) = &r.surface
            && !named.iter().any(|(m, _)| m == n)
        {
            match session.as_ref() {
                Some(s) => match stored_surface(s, n) {
                    Ok(t) => named.push((n.clone(), t)),
                    Err(e) => println!("  note: \"{}\": {e}", r.name),
                },
                None => println!(
                    "  note: \"{}\": surface {n} — a project file holds the surfaces",
                    r.name
                ),
            }
        }
    }
    // The rules that apply: in a weather case checked, to a wire checked.
    let checked = ohl_clearance::WiresChecked::of(&line, &check, None);
    let applying: Vec<_> = rules
        .iter()
        .filter(|r| checked.any(&r.voltages, r.wires) && cases.iter().any(|c| r.applies(&c.name)))
        .collect();
    let wants_ground = rules.iter().any(|r| r.ground && r.surface.is_none());
    let wants_points = rules.iter().any(|r| !r.classes.is_empty());
    // The time limit: given, else scaled with the LiDAR points of the
    // rules' classes (decided 2026-10-27).
    let points: u64 = match cloud.as_deref().filter(|_| wants_points) {
        Some(spec) => ohl_pointcloud::of_spec::open_read_only(spec)
            .ok()
            .and_then(|s| s.class_counts())
            .unwrap_or_default()
            .iter()
            .filter(|(c, _)| applying.iter().any(|r| r.classes.contains(c)))
            .map(|(_, n)| n)
            .sum(),
        None => 0,
    };
    let limit = match args.time_limit {
        Some(t) => Duration::from_secs_f64(t),
        None => zone::time_limit(points),
    };
    let limit_text = match args.time_limit {
        Some(t) => format!("{t} s (--time-limit)"),
        None => format!("{} (--time-limit to change)", zone::time_limit_text(points)),
    };
    let budget = Budget::new().time_limit(limit);
    let stopped = |e: String| {
        if started.elapsed() >= limit {
            format!(
                "the check stopped at its time limit of {limit_text}: {e} — a larger wind step, \
                 fewer rules or weather cases, a smaller search distance or --route/--alignment \
                 make it faster"
            )
        } else {
            e
        }
    };
    // The survey file's coded points (O28): targets as the LiDAR points,
    // one rule set for both.
    let survey = match &args.terrain {
        Some(p) => Some(read_survey(p, &scheme)?),
        None => None,
    };
    let survey_targets: Vec<([f64; 3], u8)> = survey
        .iter()
        .flat_map(|s| s.targets.iter().map(|t| (t.xyz, t.class)))
        .collect();
    let mut survey_notes = survey.as_ref().map(SurveySplit::notes).unwrap_or_default();
    if let Some(s) = &survey {
        let classes: Vec<u8> = applying
            .iter()
            .flat_map(|r| r.classes.iter().copied())
            .collect();
        survey_notes.extend(ohl_lidar::survey::unchecked_notes(
            &s.targets,
            &classes,
            applying.iter().any(|r| r.ground),
        ));
    }
    let ground = if wants_ground {
        ground_of(
            args,
            session.as_ref(),
            cloud.as_deref(),
            (&scheme, survey.as_ref()),
        )?
    } else {
        None
    };
    if let Some(s) = &session
        && wants_ground
        && !matches!(ground, Some((GroundFrom::Surface(_), _)))
    {
        survey_notes.extend(no_ground_chosen(s, ground.is_some()));
    }
    let cloud = cloud.filter(|_| wants_points);
    // The files gone on without, of the points read and of the stored
    // surfaces checked.
    let mut missing = Vec::new();
    let mut from_cloud = cloud.clone();
    if let Some((GroundFrom::Cloud { spec, .. }, _)) = &ground {
        from_cloud.get_or_insert_with(|| spec.clone());
    }
    if let Some(spec) = &from_cloud {
        let files = ohl_pointcloud::of_spec::missing_of(spec)?;
        missing.extend(ohl_pointcloud::importing::without_words(&files));
    }
    if let Some(s) = &session {
        let main = match &ground {
            Some((GroundFrom::Surface(_), _)) if args.terrain.is_none() => {
                ground_surface(s, args.surface.as_deref())
            }
            _ => None,
        };
        let mut on: Vec<&str> = (applying.iter().filter(|r| r.ground))
            .filter_map(|r| r.surface.as_deref())
            .collect();
        on.extend(main.as_deref());
        for words in missing_points(&args.file, s, &on)? {
            if !missing.contains(&words) {
                missing.push(words);
            }
        }
    }
    // The withheld points of the classes read (O41): of the point rules and
    // of a ground made from the cloud.
    let mut read: Vec<(&str, Vec<u8>)> = Vec::new();
    if let Some(spec) = &cloud {
        let classes = applying.iter().flat_map(|r| r.classes.iter().copied());
        read.push((spec, classes.collect()));
    }
    if let Some((GroundFrom::Cloud { spec, classes }, _)) = &ground {
        read.push((spec, classes.clone()));
    }
    let of: std::collections::BTreeSet<u8> = read.iter().flat_map(|r| r.1.clone()).collect();
    // (Opened more than once until the end: the same points each time.)
    let held = ohl_pointcloud::of_spec::Held::of(read.first().map(|r| r.0))?;
    if let Some((spec, _)) = read.first() {
        survey_notes.extend(ohl_pointcloud::of_spec::withheld_note(
            &ohl_pointcloud::of_spec::withheld_of(spec)?,
            |c| of.contains(&c),
        ));
    }

    println!(
        "{} clearances: {} — {} rule row(s){}",
        measure.as_str(),
        if set.name.is_empty() {
            libs.describe(&args.rules)
        } else {
            format!("{} ({})", set.name, libs.describe(&args.rules))
        },
        rules.len(),
        describe_check(&z, &wind, &check)
    );
    for n in condense_notes(&imported.notes) {
        println!("  note: {n}");
    }
    for n in by_default.iter().chain(&survey_notes) {
        println!("  note: {n}");
    }
    libs.print(&["cables", "structures", "insulators"]);
    println!(
        "weather: {weather_from} — {} case(s), {} wind position(s)",
        cases.len(),
        states.len()
    );
    println!(
        "ground: {}",
        match (&ground, wants_ground) {
            (Some((_, from)), _) => from.clone(),
            (None, true) => "none (the ground rules find nothing)".into(),
            (None, false) => "not needed".into(),
        }
    );
    // What a ground of the lowest point per cell leaves out.
    if let Some((_, from)) = &ground
        && let Some(c) = from
            .split("lowest point per ")
            .nth(1)
            .and_then(|r| r.split(" m cell").next()?.parse::<f64>().ok())
    {
        println!("  note: {}", ohl_lidar::lowest_per_cell_note(c));
    }
    if !named.is_empty() {
        println!(
            "surfaces named by rules: {}",
            named
                .iter()
                .map(|(n, t)| format!("{n} ({} triangles)", t.num_triangles()))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let surfaces: Vec<(String, &Terrain)> = named.iter().map(|(n, t)| (n.clone(), t)).collect();
    println!(
        "points: {}",
        match (&cloud, wants_points) {
            (Some(spec), _) => spec.clone(),
            (None, true) => "none (the class rules find nothing; give --cloud)".into(),
            (None, false) => "not needed".into(),
        }
    );

    println!("time limit: {limit_text}");
    let read_progress = ohl_pointcloud::ReadProgress::default();
    let read = |polylines: &[Vec<[f64; 2]>],
                reach: f64,
                classes: &[u8],
                budget: &Budget,
                visit: &mut dyn FnMut(f64, f64, f64, u8)| {
        // The survey's coded points of the classes asked for (O28).
        for (p, c) in &survey_targets {
            if classes.contains(c) {
                visit(p[0], p[1], p[2], *c);
            }
        }
        let Some(spec) = cloud.as_deref() else {
            return Ok(());
        };
        // Each read counts from nothing (one per calculation).
        for a in [
            &read_progress.total,
            &read_progress.done,
            &read_progress.visited,
        ] {
            a.store(0, Ordering::Relaxed);
        }
        ohl_pointcloud::of_spec::open_whole_read_only(spec)?
            .visit_with(
                Some(&ohl_lidar::Corridor::new(polylines, reach)),
                Some(classes),
                budget,
                Some(&read_progress),
                visit,
            )
            .map(|_| ())
    };
    // A cloud's ground, read once the wires are solved: as far beside them
    // as the check looks.
    let read_ground = |width: f64| match &ground {
        Some((GroundFrom::Cloud { spec, classes }, _)) => {
            cloud_ground(&line, spec, classes, width, &budget)
        }
        _ => Ok(None),
    };
    // Where the cloud has no points around the wires, as far.
    let noise = scheme.codes_with_role("noise");
    let look_for_gaps = |chords: &[Vec<[f64; 2]>], width: f64| match cloud.as_deref() {
        Some(spec) => ohl_pointcloud::of_spec::open_whole_read_only(spec)?
            .gaps(&ohl_lidar::Corridor::new(chords, width), &noise, &budget)
            .map(Some),
        None => Ok(None),
    };
    let done = ohl_clearance::zone_progress::ZoneProgress::new();
    // How far it has got, on the standard error every 30 s (a large
    // project's run takes many minutes): the step, its share, the
    // points handed on and the time left at the pace so far.
    let finished = AtomicBool::new(false);
    let mut result = std::thread::scope(|s| {
        s.spawn(|| progress_lines(&done, &read_progress, &finished));
        let result = zone::run_zone_check_reading(
            &line,
            &library,
            z,
            &check,
            rules,
            states,
            wind.arc.then_some(wind.margins()),
            (cloud.is_some() || !survey_targets.is_empty()).then_some(&read as _),
            match &ground {
                Some((GroundFrom::Cloud { .. }, _)) => ZoneGround::Read(&read_ground),
                Some((GroundFrom::Surface(t), _)) => ZoneGround::Given(Some(t)),
                None => ZoneGround::Given(None),
            },
            Some(&look_for_gaps),
            &surfaces,
            None,
            &budget,
            &done,
            &Default::default(),
        );
        finished.store(true, Ordering::Relaxed);
        result
    })
    .map_err(stopped)?;
    held.still()?;
    result.zone.notes.splice(0..0, local);
    // What its [check] asks besides (2026-12-28; before, not said).
    {
        use ohl_clearance::check_scope::Key::{Circuits, Method, Routes, SearchDistance};
        let rest = check.not_taken(None, &[Circuits, Routes, Method, SearchDistance]);
        result.zone.notes.extend(rest);
    }
    if let Some(n) = survey.as_ref().and_then(coded_without_height) {
        result.zone.not_checked.other(n);
    }
    for words in missing {
        result.zone.not_checked.other(words);
    }
    result.zone.not_checked.merge(gone);
    print_report(&result, &scheme);
    // (Printed above.)
    let mut said = imported.notes;
    said.extend(by_default);
    said.extend(survey_notes);
    said.retain(|n| !result.zone.notes.contains(n));
    let open = ohl_clearance::not_checked::left_out(&said)
        + ohl_clearance::not_checked::left_out(&result.zone.notes);
    if open > 0 && result.zone.not_checked.is_empty() {
        println!("{}", crate::verdict::see_the_notes(open));
    }
    if let Some(out) = &args.csv {
        std::fs::write(out, csv(&result, &scheme, &line))
            .map_err(|e| format!("{}: {e}", out.display()))?;
        println!("findings written to {}", out.display());
    }
    result.zone.notes.splice(0..0, said);
    Ok(Checked {
        result,
        measure,
        scheme,
        line,
    })
}

/// Writes how far a run has got to the standard error every
/// [`PROGRESS_EVERY`] until `finished`: "progress: step 4 of 5: reading
/// and checking the points — 41 % (3.2 M points checked), about 6 min
/// left (12 min in the step)".
fn progress_lines(
    steps: &ohl_clearance::zone_progress::ZoneProgress,
    read: &ohl_pointcloud::ReadProgress,
    finished: &AtomicBool,
) {
    let mut last = Instant::now();
    while !finished.load(Ordering::Relaxed) {
        // Looks at `finished` often, so the run's end is not held up.
        std::thread::sleep(Duration::from_millis(200));
        if last.elapsed() < PROGRESS_EVERY {
            continue;
        }
        last = Instant::now();
        let Some(snap) = steps.snapshot() else {
            continue;
        };
        let mut line = format!("progress: {}", snap.words());
        // The points' step: the share of the blocks read (its own
        // counter), else the step's.
        let points = snap.step == ohl_clearance::zone_progress::Step::Points;
        let total = read.total.load(Ordering::Relaxed);
        let share = if points && total > 0 {
            Some((read.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0))
        } else {
            snap.share()
        };
        if let Some(share) = share {
            let _ = write!(line, " — {:.0} %", share * 100.0);
        }
        let visited = read.visited.load(Ordering::Relaxed);
        if points && visited > 0 {
            let _ = write!(line, " ({:.1} M points checked)", visited as f64 / 1e6);
        }
        if let Some(share) = share.filter(|s| (0.02..1.0).contains(s)) {
            let elapsed = snap.elapsed.as_secs_f64();
            let _ = write!(
                line,
                ", about {} left",
                minutes(elapsed / share * (1.0 - share))
            );
        }
        let _ = write!(
            line,
            " ({} in the step)",
            minutes(snap.elapsed.as_secs_f64())
        );
        eprintln!("{line}");
    }
}

/// How often [`progress_lines`] writes.
const PROGRESS_EVERY: Duration = Duration::from_secs(30);

/// "40 s", "6 min".
fn minutes(s: f64) -> String {
    if s < 120.0 {
        format!("{s:.0} s")
    } else {
        format!("{:.0} min", s / 60.0)
    }
}

/// ", zone ±1.5 m in slices of 0.2 m, wind stepped by 50 Pa from both
/// sides, circuits North, method fe, points within 30 m".
fn describe_check(z: &Zone, wind: &WindSteps, check: &ohl_clearance::CheckScope) -> String {
    let mut parts = Vec::new();
    if z.measure == Measure::Vertical {
        parts.push(format!("zone ±{} m in slices of {} m", z.width, z.depth));
    }
    let sides = match wind.sides {
        ohl_clearance::WindSides::Both => "the left and the right",
        ohl_clearance::WindSides::Left => "the left",
        ohl_clearance::WindSides::Right => "the right",
    };
    let margin = format!(
        "band margin {} m, jumpers {} m, band levels {}",
        wind.band_margin,
        wind.jumper_band_margin,
        wind.band_levels.words()
    );
    parts.push(if wind.stepped && wind.arc {
        format!(
            "wind stepped by {} Pa from {sides}, and the swing arc ({margin})",
            wind.step
        )
    } else if wind.arc {
        format!("the cases' wind from {sides} and the swing arc ({margin})")
    } else if wind.stepped {
        format!("wind stepped by {} Pa from {sides}", wind.step)
    } else {
        format!("the cases' wind from {sides}")
    });
    if !check.circuits.is_empty() {
        parts.push(format!("circuits {}", check.circuits.join(", ")));
    }
    if let Some(m) = check.method {
        parts.push(format!("method {}", ohl_clearance::rules::method_name(m)));
    }
    if let Some(d) = check.search_distance {
        parts.push(format!("points within {d} m"));
    }
    format!("; {}", parts.join(", "))
}

/// "S1 span 2", "jumper T3".
fn span_name(f: &ZoneFinding) -> String {
    match f.section.strip_prefix("jumper:") {
        Some(j) => format!("jumper {j}"),
        None => format!("{} span {}", f.section, f.span + 1),
    }
}

/// "ground", "class 5 High Vegetation".
fn target_name(class: Option<u8>, scheme: &ohl_lidar::ClassScheme) -> String {
    match class {
        None => "ground".into(),
        Some(c) => match scheme.class(c) {
            Some(d) => format!("class {c} {}", d.name),
            None => format!("class {c}"),
        },
    }
}

/// The findings: the violations (worst first), then each rule's lowest
/// clearance that keeps its required clearance — `(status, finding)`.
fn rows(r: &ZoneCheckResult) -> Vec<(&'static str, &ZoneFinding)> {
    let mut out: Vec<(&'static str, &ZoneFinding)> =
        r.zone.findings.iter().map(|f| ("violation", f)).collect();
    out.extend(
        r.zone
            .lowest
            .iter()
            .flatten()
            .filter(|f| f.distance >= f.required)
            .map(|f| ("ok", f)),
    );
    out
}

/// The summary and the findings table.
fn print_report(r: &ZoneCheckResult, scheme: &ohl_lidar::ClassScheme) {
    println!(
        "solved {} section(s) in {} wind position(s){} in {:.1?}; checked in {:.1?}; {} LiDAR \
         points read",
        r.sections.len(),
        r.states.len(),
        if r.arcs.is_empty() {
            String::new()
        } else {
            format!(", {} swing arcs", r.arc_spans)
        },
        r.solving,
        r.checking,
        r.zone.points
    );
    // Where the time went (measured).
    for l in zone::breakdown(r) {
        println!("  {l}");
    }
    for n in condense_notes(&r.zone.notes) {
        println!("  note: {n}");
    }
    let not = &r.zone.not_checked;
    for n in not.notes() {
        println!("  {n}");
    }
    println!("{}", r.summary());
    crate::clearance_run::print_spans(not);
    let rows = rows(r);
    if rows.is_empty() {
        println!("nothing within reach of the rules");
        return;
    }
    println!(
        "  {:<9} {:<28} {:<16} {:<44} {:<26} {:>9} {:>10} {:>8}",
        "status", "rule", "span", "case & wind", "target", "surface m", "required m", "count"
    );
    for (status, f) in rows {
        let unit = match (f.class, f.count) {
            (None, 1) => "piece",
            (None, _) => "pieces",
            (Some(_), 1) => "point",
            (Some(_), _) => "points",
        };
        // A screen: the distance in plan and the band b, said as such
        // (decided 2026-10-27).
        let (distance, required, note) = match f.band {
            Some(b) => (
                (f.wire[0] - f.target[0]).hypot(f.wire[1] - f.target[1]),
                b,
                "  (in plan, within b: a screen)",
            ),
            None => (f.distance, f.required, ""),
        };
        let d = ohl_clearance::written::decimals(distance, required, 2);
        println!(
            "  {:<9} {:<28} {:<16} {:<44} {:<26} {:>9.d$} {:>10.d$} {:>8}{note}",
            status,
            r.rules[f.rule].name,
            span_name(f),
            f.position(&r.states),
            target_name(f.class, scheme),
            distance,
            required,
            if status == "ok" {
                String::new()
            } else {
                format!("{} {unit}", f.count)
            }
        );
    }
    let empty: Vec<(&str, &[f64])> = r
        .zone
        .lowest
        .iter()
        .enumerate()
        .filter(|(_, low)| low.is_none())
        .map(|(k, _)| (r.rules[k].name.as_str(), r.rules[k].voltages.as_slice()))
        .collect();
    for line in nothing_within_reach(&empty, &r.zone.notes) {
        println!("  {line}");
    }
}

/// A note "\"NAME\": no wire of 150 kV" (a rule row that checks no wire,
/// section or jumper of its voltage): (name, wire kind, voltage text).
fn unused_row(note: &str) -> Option<(&str, &str, &str)> {
    let rest = note.strip_prefix('"')?;
    let (name, rest) = rest.split_once("\": no ")?;
    let (kind, rest) = rest.split_once(" of ")?;
    let kv = rest.strip_suffix(" kV")?;
    let mut voltages = kv.split(" or ").flat_map(|p| p.split(", "));
    (matches!(kind, "wire" | "section" | "jumper") && voltages.all(|v| v.parse::<f64>().is_ok()))
        .then_some((name, kind, kv))
}

/// The notes of a check for the summary: the rule rows of a voltage the
/// line does not have (one per rule and voltage) in one note per wire
/// kind — "no wire of 150, 125, 110 kV: 12 rule rows not used" — and a
/// note repeated once with its count. The CSV keeps every finding.
pub fn condense_notes(notes: &[String]) -> Vec<String> {
    // Kind -> (voltages in order, rows); other notes -> count, in order.
    let mut unused: Vec<(&str, Vec<&str>, usize)> = Vec::new();
    let mut others: Vec<(&str, usize)> = Vec::new();
    // Where each group goes among the notes (the first of it).
    let mut order: Vec<(bool, usize)> = Vec::new();
    for n in notes {
        if let Some((_, kind, kv)) = unused_row(n) {
            match unused.iter_mut().position(|(k, _, _)| *k == kind) {
                Some(i) => {
                    let (_, kvs, rows) = &mut unused[i];
                    if !kvs.contains(&kv) {
                        kvs.push(kv);
                    }
                    *rows += 1;
                }
                None => {
                    order.push((true, unused.len()));
                    unused.push((kind, vec![kv], 1));
                }
            }
        } else {
            match others.iter_mut().position(|(t, _)| *t == n.as_str()) {
                Some(i) => others[i].1 += 1,
                None => {
                    order.push((false, others.len()));
                    others.push((n, 1));
                }
            }
        }
    }
    order
        .into_iter()
        .map(|(is_unused, i)| {
            if is_unused {
                let (kind, kvs, rows) = &unused[i];
                format!(
                    "no {kind} of {} kV: {rows} rule row{} not used",
                    kvs.join(", "),
                    if *rows == 1 { "" } else { "s" }
                )
            } else {
                match others[i] {
                    (text, 1) => text.to_owned(),
                    (text, n) => format!("{text} ({n} times)"),
                }
            }
        })
        .collect()
}

/// The summary's "nothing within reach" lines: one per rule name (in
/// order), with the voltages of its rows when it has several — the rows
/// that check no wire of their voltage left out (a note says so); `rows`:
/// the name and voltage of each rule row without a clearance found.
pub fn nothing_within_reach(rows: &[(&str, &[f64])], notes: &[String]) -> Vec<String> {
    let unused: Vec<(&str, &str)> = notes
        .iter()
        .filter_map(|n| unused_row(n))
        .map(|(name, _, kv)| (name, kv))
        .collect();
    let mut by_name: Vec<(&str, Vec<String>, usize)> = Vec::new();
    for (name, kv) in rows {
        // A row's voltages as its note writes them ("220", "110 or 220").
        let kv = (!kv.is_empty()).then(|| {
            let t = ohl_clearance::zone::voltages_text(kv);
            t.strip_suffix(" kV").unwrap_or(&t).to_owned()
        });
        if let Some(v) = &kv
            && unused.contains(&(*name, v.as_str()))
        {
            continue;
        }
        let i = match by_name.iter().position(|(n, _, _)| n == name) {
            Some(i) => i,
            None => {
                by_name.push((name, Vec::new(), 0));
                by_name.len() - 1
            }
        };
        let (_, kvs, count) = &mut by_name[i];
        *count += 1;
        if let Some(v) = kv
            && !kvs.contains(&v)
        {
            kvs.push(v);
        }
    }
    by_name
        .into_iter()
        .map(|(name, kvs, count)| {
            if count > 1 && !kvs.is_empty() {
                format!("{name}: nothing within reach ({} kV)", kvs.join(", "))
            } else {
                format!("{name}: nothing within reach")
            }
        })
        .collect()
}

/// The CSV header of [`csv`].
pub const CSV_HEADER: &str = "status,rule,section,span,from_structure,to_structure,case,wind_pa,wind_from,target,class,clearance_m,required_m,count,wire_x,wire_y,wire_z,target_x,target_y,target_z,arc_deg\n";

/// Every finding as CSV: the violations, then what was not checked
/// (`status` "not checked", `target` why, the wire's point the middle of
/// the part without ground), then each rule's lowest clearance that keeps
/// its required clearance (`status` ok); each span's
/// structures taken from `line` (2026-12-02; a jumper: empty).
pub fn csv(r: &ZoneCheckResult, scheme: &ohl_lidar::ClassScheme, line: &ohl_line::Line) -> String {
    let mut out = String::from(CSV_HEADER);
    let mut not_checked = String::new();
    for row in r.zone.not_checked.rows() {
        let (section, span, [from, to], at) = match row.span {
            Some(s) => match s.section.strip_prefix("jumper:") {
                Some(j) => (
                    format!("jumper {j}"),
                    String::new(),
                    Default::default(),
                    Some(s.at),
                ),
                None => (
                    s.section.clone(),
                    (s.span + 1).to_string(),
                    line.span_structures(&s.section, s.span),
                    Some(s.at),
                ),
            },
            None => Default::default(),
        };
        let _ = writeln!(
            not_checked,
            "not checked,{},{},{span},{},{},,,,{},,,,,{},,,,",
            csv_field(&row.entry.rule),
            csv_field(&section),
            csv_field(&from),
            csv_field(&to),
            csv_field(&row.why()),
            at.map_or(",,".into(), |p| p.map(|v| format!("{v:.3}")).join(",")),
        );
    }
    let mut not_checked = Some(not_checked);
    for (status, f) in rows(r) {
        if status == "ok"
            && let Some(rows) = not_checked.take()
        {
            out.push_str(&rows);
        }
        let s = &r.states[f.state];
        let (section, span, [from, to]) = match f.section.strip_prefix("jumper:") {
            Some(j) => (format!("jumper {j}"), String::new(), Default::default()),
            None => (
                f.section.clone(),
                (f.span + 1).to_string(),
                line.span_structures(&f.section, f.span),
            ),
        };
        let _ = writeln!(
            out,
            "{status},{},{},{span},{},{},{},{:.0},{},{},{},{:.3},{:.3},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{}",
            csv_field(&r.rules[f.rule].name),
            csv_field(&section),
            csv_field(&from),
            csv_field(&to),
            csv_field(&s.name),
            if f.arc.is_some() { s.full } else { s.pressure },
            match f.arc {
                Some(_) => "arc",
                None => s.side.map_or("", |d| d.as_str()),
            },
            csv_field(&target_name(f.class, scheme)),
            f.class.map_or(String::new(), |c| c.to_string()),
            // A screen: the distance in plan and the band b.
            f.band.map_or(f.distance, |_| (f.wire[0] - f.target[0])
                .hypot(f.wire[1] - f.target[1])),
            f.band.unwrap_or(f.required),
            f.count,
            f.wire[0],
            f.wire[1],
            f.wire[2],
            f.target[0],
            f.target[1],
            f.target[2],
            f.arc.map_or(String::new(), |a| format!("{a:.1}")),
        );
    }
    out.push_str(&not_checked.unwrap_or_default());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rule of many voltages: one note for the rows of voltages the line
    /// lacks, one "nothing within reach" line per rule name.
    #[test]
    fn summary_groups_rule_rows_by_name() {
        let mut notes: Vec<String> = [150.0, 125.0, 110.0, 150.0]
            .iter()
            .map(|v| format!("\"Trees\": no wire of {v} kV"))
            .collect();
        notes.push("\"Roads\": no wire of 110 kV".into());
        notes.push("\"Ground\": none of its weather cases is in the model".into());
        notes.push("\"Ground\": none of its weather cases is in the model".into());
        notes.push("\"Earth\": no jumper of 16.7 kV".into());
        assert_eq!(
            condense_notes(&notes),
            [
                "no wire of 150, 125, 110 kV: 5 rule rows not used",
                "\"Ground\": none of its weather cases is in the model (2 times)",
                "no jumper of 16.7 kV: 1 rule row not used",
            ]
        );
        // Of the rows without a clearance: those of a voltage not on the
        // line are in the note; the others grouped by name.
        let rows: [(&str, &[f64]); 6] = [
            ("Trees", &[150.0]),
            ("Trees", &[220.0]),
            ("Trees", &[380.0]),
            ("Trees", &[220.0]),
            ("Roads", &[110.0]),
            ("Ground", &[]),
        ];
        assert_eq!(
            nothing_within_reach(&rows, &notes),
            [
                "Trees: nothing within reach (220, 380 kV)",
                "Ground: nothing within reach",
            ]
        );
        // A row of several voltages (one rule, 2026-10-21): its note
        // "110 or 220 kV" is understood.
        let several = vec!["\"Fences\": no wire of 110 or 220 kV".to_owned()];
        assert_eq!(
            nothing_within_reach(&[("Fences", &[110.0, 220.0])], &several),
            Vec::<String>::new()
        );
        // "any voltage" is not a voltage: kept as it is.
        let any = vec!["\"X\": no wire of any voltage".to_owned()];
        assert_eq!(condense_notes(&any), any);
    }
}
