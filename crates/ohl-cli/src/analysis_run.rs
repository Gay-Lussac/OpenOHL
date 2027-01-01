// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl clearance galloping|row` and `ohl lidar classify|vegetation|
//! fit-wires`: analyses of a solved line against its galloping ellipses,
//! its right of way and LiDAR points ([`ohl_clearance::galloping`],
//! [`ohl_clearance::blowout`], [`ohl_clearance::vegetation`],
//! [`ohl_clearance::wirefit`], [`ohl_lidar::classify`]).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Args, Subcommand};
use ohl_clearance::galloping::{self, GallopingParams};
use ohl_clearance::positions::PositionKind;
use ohl_clearance::vegetation::{VegetationCheck, VegetationParams};
use ohl_clearance::wirefit::{FitParams, WireCollector};
use ohl_clearance::{Wire, wires_of};
use ohl_core::budget::Budget;
use ohl_core::text::csv_field;
use ohl_document::limit::{over, shown};
use ohl_io::vegetation_batches::{self, Batches, Pieces, Point, metres, millimetres};
use ohl_line::Line;
use ohl_line::solve::SectionShape;
use ohl_weather::{WeatherCase, WeatherCases};

use crate::verdict::{Verdict, left_out_words};

/// The line and where its libraries are.
#[derive(Args, Clone)]
pub struct ModelArgs {
    /// Line file (.ohl.json) or project file (.ohl).
    pub file: PathBuf,
    /// Wire library: .ohlw file or directory (default: the shipped
    /// libraries/cables).
    #[arg(long)]
    pub library: Option<PathBuf>,
    /// Structure type directory (.ohls) for typed structures (default: the
    /// `Structures` folder next to the line).
    #[arg(long)]
    pub structures: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli).
    #[arg(long)]
    pub insulators: Option<PathBuf>,
    /// The structures in the wire solve for this run, over the line's
    /// setting (Project › Criteria › Calculation options): rigid
    /// (calculation level 2) or linear (level 3: each structure with a
    /// model a linear stiffness at its attachment points; the checks
    /// that take it keep the worse of rigid and level 3) or full (level
    /// 4: from level 3's solution each such structure solved in full in
    /// every pass). The checks that do not take the level yet say so and
    /// stay rigid.
    #[arg(long, value_parser = parse_structures_as)]
    pub structures_as: Option<ohl_line::StructuresInSolve>,
    /// The line's reference state of the structures (Project › Criteria ›
    /// Calculation options; in active development): use (default) — when
    /// it is current against the libraries and the weather cases, every
    /// level-2 solve takes the structures as deflected in the reference
    /// case (the structure loads keep them as drawn); ignore — the
    /// structures as drawn. A state out of date is never used (said).
    #[arg(long, value_parser = crate::reference_run::parse_use, default_value = "use", action = clap::ArgAction::Set)]
    pub structure_reference: bool,
}

/// The structures in the wire solve for `--structures-as` (rigid, linear
/// or full).
pub(crate) fn parse_structures_as(text: &str) -> Result<ohl_line::StructuresInSolve, String> {
    ohl_line::StructuresInSolve::parse(text.trim())
        .ok_or_else(|| format!("structures \"{text}\": rigid, linear or full"))
}

/// Weather cases from a file.
#[derive(Args, Clone)]
pub struct CaseArgs {
    /// Weather case file (.ohlwc).
    #[arg(long)]
    pub weather: PathBuf,
    /// Weather case to run, by name (`*` and `?` wildcards; repeatable).
    #[arg(long, alias = "cases")]
    pub case: Vec<String>,
    /// Weather cases to run, by tag (repeatable).
    #[arg(long)]
    pub tag: Vec<String>,
    /// Take the structures' local conditions: their factors on the wind and
    /// the ice of their spans, as **Use local conditions** in OHL-Design
    /// (also taken when the rule file says `local = true` under
    /// `[check]`).
    #[arg(long)]
    pub local: bool,
}

/// Points: a project's point cloud or LAS/LAZ tiles.
#[derive(Args)]
pub struct PointArgs {
    /// Point cloud in a project file (`FILE.ohl` or `FILE.ohl#name`).
    #[arg(long, conflicts_with = "lidar")]
    pub pointcloud: Option<String>,
    /// LAS/LAZ file or directory of tiles.
    #[arg(long)]
    pub lidar: Option<PathBuf>,
    /// Class scheme (.ohlc); default: the cloud's own, else ASPRS LAS 1.4.
    #[arg(long)]
    pub lidar_classes: Option<PathBuf>,
}

/// `ohl clearance …`.
#[derive(Subcommand)]
pub enum ClearanceCommand {
    /// Galloping ellipses of the wires of each span (parameters: .ohlg
    /// file) and their clearances to each other.
    Galloping {
        #[command(flatten)]
        model: ModelArgs,
        #[command(flatten)]
        cases: CaseArgs,
        /// Galloping parameters (.ohlg).
        #[arg(long)]
        params: PathBuf,
        /// Write every pair and method as CSV.
        #[arg(long)]
        csv: Option<PathBuf>,
    },
    /// Blowout: how far the wires swing sideways in each (windy) case,
    /// against the right of way either side of the route centrelines.
    Row {
        #[command(flatten)]
        model: ModelArgs,
        #[command(flatten)]
        cases: CaseArgs,
        /// Half width of the right of way, m (both sides).
        #[arg(long)]
        half_width: f64,
        /// Width on the left of the centreline instead, m.
        #[arg(long)]
        left: Option<f64>,
        /// Width on the right of the centreline instead, m.
        #[arg(long)]
        right: Option<f64>,
        /// Write one row per wire as CSV.
        #[arg(long)]
        csv: Option<PathBuf>,
    },
}

/// `ohl lidar classify`.
#[derive(Args)]
pub struct ClassifyArgs {
    /// Points: LAS/LAZ file or directory, or `FILE.ohl#cloud`.
    pub input: String,
    /// Output: a .las/.laz file, or `FILE.ohl#cloud` (a new cloud).
    #[arg(long)]
    pub out: String,
    /// Only points within --corridor of this line's routes.
    #[arg(long)]
    pub line: Option<PathBuf>,
    /// Half width of the corridor, m.
    #[arg(long, default_value_t = 100.0)]
    pub corridor: f64,
    /// Grid cell of the ground filter, m.
    #[arg(long, default_value_t = 1.0)]
    pub cell: f64,
    /// Largest window of the ground filter, m (objects up to this size
    /// are removed).
    #[arg(long, default_value_t = 20.0)]
    pub max_window: f64,
    /// Terrain slope tolerated (rise over run).
    #[arg(long, default_value_t = 0.3)]
    pub slope: f64,
    /// Points within this height of the ground are ground, m.
    #[arg(long, default_value_t = 0.3)]
    pub ground_tolerance: f64,
    /// Classify points of these classes (repeatable; default 0 and 1).
    #[arg(long)]
    pub reclassify: Vec<u8>,
    /// Replace an existing cloud of the output's name.
    #[arg(long)]
    pub replace: bool,
    /// Most points read (held in memory, 32 bytes each).
    #[arg(long, default_value_t = 200_000_000)]
    pub max_points: usize,
}

/// `ohl lidar vegetation`.
#[derive(Args)]
pub struct VegetationArgs {
    #[command(flatten)]
    pub model: ModelArgs,
    #[command(flatten)]
    pub cases: CaseArgs,
    #[command(flatten)]
    pub points: PointArgs,
    /// Role of the vegetation classes (repeatable; default vegetation).
    #[arg(long)]
    pub role: Vec<String>,
    /// The vegetation classes by number, instead of by role (e.g.
    /// `--classes 42,43`; repeatable).
    #[arg(long, value_delimiter = ',')]
    pub classes: Vec<u8>,
    /// Role of the ground classes (heights above the ground).
    #[arg(long, default_value = "ground")]
    pub ground_role: String,
    /// The most vegetation points held in memory (16 bytes each): more are
    /// read a second time, a batch at a time, with the same results.
    #[arg(long, hide = true, default_value_t = 1 << 24)]
    pub held_points: usize,
    /// Required clearance from the wires: a distance (`5`, `"5 m"`), or by
    /// the voltage of each wire's system as a rule file writes it
    /// (`'{ by_voltage = [[220, 7], [380, 9]] }'`: up to kV, m;
    /// `'{ base = 3, per_kv = 0.01, above_kv = 110 }'`). Default 5 m.
    #[arg(long, value_parser = requirement)]
    pub clearance: Option<ohl_clearance::rules::Requirement>,
    /// Grow-in by a rectangle round the wire instead of --clearance: the
    /// horizontal distance (a distance, or by voltage as --clearance),
    /// with --clearance-up. A point nearer than both, each with the growth
    /// and the buffer added, grows in.
    #[arg(
        long,
        value_parser = requirement,
        requires = "clearance_up",
        conflicts_with = "clearance"
    )]
    pub clearance_across: Option<ohl_clearance::rules::Requirement>,
    /// The rectangle's vertical distance, below the wire and above it
    /// alike (with --clearance-across).
    #[arg(long, value_parser = requirement, requires = "clearance_across")]
    pub clearance_up: Option<ohl_clearance::rules::Requirement>,
    /// Growth per year, m.
    #[arg(long, default_value_t = 0.0)]
    pub growth: f64,
    /// Years until the next cut.
    #[arg(long, default_value_t = 0.0)]
    pub years: f64,
    /// Also look for trees that could fall onto the wires.
    #[arg(long)]
    pub fall_in: bool,
    /// Tallest tree looked for, m.
    #[arg(long, default_value_t = 40.0)]
    pub max_tree_height: f64,
    /// Largest horizontal distance from a tree to the nearest ground
    /// point for its base to be taken from the ground, m (`inf`: no
    /// limit); beyond it no fall-in check.
    #[arg(long, default_value_t = ohl_clearance::vegetation::DEFAULT_MAX_BASE_GROUND_DISTANCE)]
    pub max_base_ground_distance: f64,
    /// Buffer added to the clearance for grow-in (e.g. the survey's
    /// accuracy), m.
    #[arg(long, default_value_t = 0.0)]
    pub buffer: f64,
    /// Root-ball radius as a fraction of the grown tree's height: the
    /// tree turns about a hinge this far from its trunk (0: about its
    /// base).
    #[arg(long, default_value_t = ohl_clearance::vegetation::DEFAULT_ROOT_BALL)]
    pub root_ball: f64,
    /// A falling trunk turns on through the ground, down to straight
    /// below its hinge, instead of resting on it (more trees found below
    /// a steep slope; off by default).
    #[arg(long)]
    pub fall_through_ground: bool,
    /// Clearance allowance of a falling tree (flashover clearance,
    /// buffers): a distance, or by voltage as --clearance. Default 2 m.
    #[arg(long, value_parser = requirement)]
    pub fall_allowance: Option<ohl_clearance::rules::Requirement>,
    /// Also check each span anywhere along its swing arc between its left
    /// and right blowout (windy cases).
    #[arg(long)]
    pub swing_arc: bool,
    /// The swing band's margin, m (--swing-arc): every distance to a band
    /// is taken this much smaller. Default 0.15 m, the measured worst
    /// excess of the intermediate pressures plus an allowance
    /// (conservative); a smaller value is on the user's responsibility.
    #[arg(long, default_value_t = ohl_clearance::positions::BAND_MARGIN)]
    pub band_margin: f64,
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
    /// Step the wind of each windy case by this pressure, Pa: still air
    /// and every pressure up to the case's are checked too (alongside or
    /// instead of --swing-arc), as the desktop clearance windows step it.
    #[arg(long)]
    pub wind_step: Option<f64>,
    /// The sides the stepped wind blows from: both, left or right (the
    /// full pressure is checked from both sides in any case).
    #[arg(long, default_value = "both", value_parser = ohl_clearance::rules::WindSides::parse)]
    pub wind_sides: ohl_clearance::rules::WindSides,
    /// Unbalanced ice on each span with vegetation within reach, solved
    /// with its section on its own, the span in a weather case of its
    /// own: `case` (the case's ice on that span only), `thickness=m` (the
    /// case with that much more radial ice on the span), `extra=N/m` (the
    /// case with that much more ice load per wire on the span) or
    /// `load=N` (a concentrated load at mid-span, the whole bundle's).
    #[arg(long, value_parser = unbalanced_ice)]
    pub unbalanced_ice: Option<ohl_clearance::positions::UnbalancedIce>,
    /// Search distance: half width of the corridor around the spans'
    /// chords, m (the points read, and the isoclearance lines). Points are
    /// read farther out by themselves where the check looks farther.
    #[arg(long, default_value_t = ohl_clearance::vegetation::DEFAULT_SEARCH_DISTANCE)]
    pub corridor: f64,
    /// Write per span the counts and the nearest, worst falling and worst
    /// points, with the case and position of each, as CSV.
    #[arg(long)]
    pub csv: Option<PathBuf>,
    /// Group the findings into work sites for the people who cut, listed
    /// and written as CSV: a row per site with its place, its spans, its
    /// size, its points and its worst margins.
    #[arg(long, value_name = "FILE")]
    pub sites: Option<PathBuf>,
    /// Write every finding with the number of its work site as CSV.
    #[arg(long, value_name = "FILE")]
    pub site_points: Option<PathBuf>,
    /// The grouping distance of the work sites, m: findings no farther
    /// apart in plan, or joined by a chain of such steps, are one site
    /// (larger: fewer and larger sites; 0: every place alone; no finding
    /// changes).
    #[arg(long, default_value_t = ohl_clearance::work_sites::DEFAULT_DISTANCE)]
    pub site_distance: f64,
    /// Write the findings, the work sites with their outlines and the
    /// questionable trees for an earth viewer (WGS 84; refused when the
    /// line's coordinates are not of a known system).
    #[arg(long, value_name = "FILE")]
    pub kml: Option<PathBuf>,
    /// Write the same as zipped shapefiles in the line's coordinates.
    #[arg(long, value_name = "FILE")]
    pub shapefile: Option<PathBuf>,
    /// Write the report as a printable page (HTML), as Plans & sheets ›
    /// Reports… › Vegetation and danger trees: the work sites, a
    /// cross-section at the worst point of each, the questionable trees.
    #[arg(long, value_name = "FILE")]
    pub report: Option<PathBuf>,
    /// Write isoclearance lines over the corridor: .geojson, .dxf or .csv
    /// by the extension (repeatable).
    #[arg(long)]
    pub isoclearance: Vec<PathBuf>,
    /// Interval of the isoclearance lines, m.
    #[arg(long, default_value_t = 5.0)]
    pub iso_interval: f64,
    /// Isoclearance lines above this clearance are not drawn, m.
    #[arg(long, default_value_t = 40.0)]
    pub iso_max: f64,
    /// Grid spacing of the isoclearance lines, m.
    #[arg(long, default_value_t = 1.0)]
    pub iso_spacing: f64,
    /// Spacing of the coarse grid first computed, m.
    #[arg(long, default_value_t = 8.0)]
    pub iso_coarse: f64,
    /// Exit clause: stop after this many seconds (an error, never a
    /// partial result).
    #[arg(long, default_value_t = 3600)]
    pub time_limit: u64,
}

/// A required clearance as a rule file writes it.
fn requirement(text: &str) -> Result<ohl_clearance::rules::Requirement, String> {
    ohl_clearance::rules::Requirement::parse(text)
}

/// `case`, `thickness=m`, `extra=N/m` or `load=N`.
fn unbalanced_ice(text: &str) -> Result<ohl_clearance::positions::UnbalancedIce, String> {
    use ohl_clearance::positions::UnbalancedIce;
    let number = |v: &str| {
        v.trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite() && *x > 0.0)
            .ok_or_else(|| format!("{text}: a positive number after ="))
    };
    match text.trim().split_once('=') {
        None if text.trim() == "case" => Ok(UnbalancedIce::CaseIce),
        Some(("thickness", v)) => match number(v)? {
            // Metres, as every length here: 10 is not 10 mm.
            t if t > 0.5 => Err(format!("{text}: the thickness in metres (e.g. 0.01)")),
            t => Ok(UnbalancedIce::ExtraThickness(t)),
        },
        Some(("extra", v)) => Ok(UnbalancedIce::ExtraLoad(number(v)?)),
        Some(("load", v)) => Ok(UnbalancedIce::Concentrated(number(v)?)),
        _ => Err(format!(
            "{text}: write case, thickness=m, extra=N/m or load=N"
        )),
    }
}

/// `ohl lidar fit-wires`.
#[derive(Args)]
pub struct FitArgs {
    #[command(flatten)]
    pub model: ModelArgs,
    #[command(flatten)]
    pub points: PointArgs,
    /// Role of the wire classes (repeatable; default conductor and
    /// shield_wire).
    #[arg(long)]
    pub role: Vec<String>,
    /// Weather case file, for the creep and load conditions of the
    /// sections (`Criteria › Creep-Stretch`).
    #[arg(long)]
    pub weather: Option<PathBuf>,
    /// Temperature of the model compared with, °C (still air).
    #[arg(long, default_value_t = 15.0)]
    pub temperature: f64,
    /// Largest plan distance of a point from the span's plane, m.
    #[arg(long, default_value_t = 1.0)]
    pub lateral: f64,
    /// Largest height difference of a point from the modelled wire, m.
    #[arg(long, default_value_t = 3.0)]
    pub vertical: f64,
    /// Lowest temperature searched, °C.
    #[arg(long, default_value_t = -30.0, allow_hyphen_values = true)]
    pub min_temperature: f64,
    /// Highest temperature searched, °C.
    #[arg(long, default_value_t = 120.0)]
    pub max_temperature: f64,
    /// Do not estimate the temperature at the survey.
    #[arg(long)]
    pub no_temperature: bool,
    /// Write one row per span as CSV.
    #[arg(long)]
    pub csv: Option<PathBuf>,
}

/// The line with its structure types resolved, and the wire library: a
/// project's own libraries unless given, as `ohl line` reads them
/// ([`crate::project::Libraries`]).
///
/// For a check that does not take the line's calculation level: its report
/// says that the structures are rigid in it
/// ([`ohl_clearance::solve_notes`]), or the command does
/// ([`say_rigid`]).
pub(crate) fn load(m: &ModelArgs) -> Result<(Line, ohl_cables::Library), String> {
    let l = load_with_structures(m)?;
    Ok((l.line, l.library))
}

/// Of a command whose results say nothing of the structures in the solve:
/// when the line (or `--structures-as`) asks for another calculation level
/// than rigid, that the command stays rigid
/// ([`ohl_line::rigid_check_note`]).
pub(crate) fn say_rigid(line: &Line) {
    if let Some(n) = ohl_line::rigid_check_note(line) {
        println!("note: {n}");
    }
}

/// A line read for a check that takes its calculation level: its wires,
/// structure types and the structure models' sections.
pub(crate) struct Loaded {
    /// The line, its structure types resolved, `--structures-as` over its
    /// own setting.
    pub line: Line,
    /// Its wires.
    pub library: ohl_cables::Library,
    /// Its structure types (empty: none typed).
    pub types: ohl_structures::StructureLibrary,
    /// The cross-section library of the structure models (empty: none).
    pub sections: ohl_sections::SectionLibrary,
    /// The libraries' folders, kept while the line is used (a project's
    /// working folder holds the structure models read at level 3).
    _libraries: crate::project::Libraries,
}

impl Loaded {
    /// The libraries' folders.
    pub(crate) fn libraries(&self) -> &crate::project::Libraries {
        &self._libraries
    }

    /// The cross-section library of the structure models (empty: none).
    pub(crate) fn section_library(&self) -> Result<ohl_sections::SectionLibrary, String> {
        match &self._libraries.sections {
            Some(p) => ohl_sections::SectionLibrary::load(p).map_err(|e| e.to_string()),
            None => Ok(ohl_sections::SectionLibrary::default()),
        }
    }
}

/// [`load`] with the structure types and sections kept, the line's
/// structures in the wire solve set from `--structures-as` when given,
/// nothing said.
pub(crate) fn load_with_structures(m: &ModelArgs) -> Result<Loaded, String> {
    let libs = crate::project::Libraries::resolve(
        &m.file,
        crate::project::GivenLibraries {
            cables: m.library.as_deref(),
            structures: m.structures.as_deref(),
            insulators: m.insulators.as_deref(),
            sections: None,
        },
    )?;
    let mut line = crate::project::load_line(&m.file)?;
    if let Some(s) = m.structures_as {
        line.solver.structures = s;
    }
    let (line, types) = ohl_session::libraries::resolved(line, &libs.structures, &libs.insulators)?;
    let sections = match &libs.sections {
        Some(p)
            if !line.solver.structures.is_default()
                || line.reference.is_some()
                || line.has_foot_movements() =>
        {
            ohl_sections::SectionLibrary::load(p).map_err(|e| e.to_string())?
        }
        _ => ohl_sections::SectionLibrary::default(),
    };
    let library = crate::wires::load(&libs.cables)?;
    // A reference state of the structures (or their foot movements):
    // checked once the weather cases are read ([`cases`]).
    if line.reference.is_some() || line.has_foot_movements() {
        crate::reference_run::keep(crate::reference_run::Inputs {
            library: library.clone(),
            types: types.clone(),
            sections: sections.clone(),
            use_it: m.structure_reference,
        });
    }
    Ok(Loaded {
        line,
        library,
        types,
        sections,
        _libraries: libs,
    })
}

/// The structures of `l` set up for a check in weather cases `cases` at
/// the line's calculation level (its setting, or `--structures-as`): at
/// level 3 one condensation per structure first (said, with the time);
/// at level 4 one full solve per structure more.
pub(crate) fn check_level(
    l: &Loaded,
    cases: &[WeatherCase],
) -> Result<ohl_loads::CheckLevel, String> {
    check_level_on(l, &l.line, cases)
}

/// [`check_level`] with the structures as they stand on `line`: that of `l`
/// under another parameter set.
pub(crate) fn check_level_on(
    l: &Loaded,
    line: &Line,
    cases: &[WeatherCase],
) -> Result<ohl_loads::CheckLevel, String> {
    let level = l.line.solver.structures.level();
    let started = Instant::now();
    let out = ohl_loads::prepare_check_level(
        line,
        &l.library,
        &l.types,
        &l.sections,
        cases,
        level,
        &ohl_wirefe::default_fe_budget(),
        None,
        None,
    );
    if let Some(setup) = &out.setup {
        println!(
            "calculation level {} (in active development): {} structures flexible, {} rigid; set \
             up in {:.1?}",
            level.number(),
            setup.setup.structures.flexible.len(),
            setup.setup.structures.rigid.len(),
            started.elapsed()
        );
    }
    Ok(out)
}

/// A weather case solved for a check at the line's calculation level
/// ([`solve_for_rules`]).
pub(crate) struct RuleSolve {
    /// The weather case's name.
    pub case: String,
    /// The rule's calculation.
    pub calc: ohl_clearance::calculation::Calc,
    /// The rigid solve's sections (failures left out: [`Self::failed`]).
    pub rigid: Vec<SectionShape>,
    /// The level-3 solve's (none: level 2, or the case without one).
    pub flexible: Option<Vec<SectionShape>>,
    /// The sections not solved, each with what is said of it.
    pub failed: Vec<(String, String)>,
}

impl RuleSolve {
    /// Only the sections `on` says (by id).
    pub(crate) fn keep(&mut self, on: &dyn Fn(&str) -> bool) {
        self.rigid.retain(|x| on(&x.section));
        (self.flexible.iter_mut()).for_each(|f| f.retain(|x| on(&x.section)));
        self.failed.retain(|(id, _)| on(id));
    }
}

/// The chosen weather cases (the line gets the file's condition cases).
pub(crate) fn cases(c: &CaseArgs, line: &mut Line) -> Result<Vec<WeatherCase>, String> {
    let set = WeatherCases::load(&c.weather)?;
    crate::reference_run::give_weather(line, &set.cases);
    // The reference state of the structures checked against them.
    crate::reference_run::checked(line, &set.cases);
    let chosen = set.select(&c.case, &c.tag)?;
    if chosen.is_empty() {
        return Err("no weather case to run".into());
    }
    Ok(chosen)
}

/// The weather cases `rules` name that the weather case file does not have,
/// a note each.
pub(crate) fn cases_gone<'a, R: ohl_clearance::case_names::NamesCases + 'a>(
    c: &CaseArgs,
    rules: impl IntoIterator<Item = &'a R>,
) -> Result<Vec<String>, String> {
    let names: Vec<String> = (WeatherCases::load(&c.weather)?.cases.into_iter())
        .map(|c| c.name)
        .collect();
    let rules: Vec<&R> = rules.into_iter().collect();
    Ok(ohl_clearance::case_names::not_in_project(rules, names.iter().map(String::as_str)).notes())
}

/// What a check that takes nothing of its rule file's `[check]` but `local`
/// says of the rest (2026-12-28; before, dropped without a word).
pub(crate) fn check_not_taken(set: &ohl_clearance::RuleSet, line: &Line) -> Vec<String> {
    use ohl_clearance::check_scope::Key;
    // (It reads no LiDAR point.)
    (set.check.as_ref()).map_or_else(Vec::new, |c| {
        c.not_taken(Some(line), &[Key::SearchDistance])
    })
}

/// Solves the line in each weather case of `cases` the rules apply to,
/// once per calculation they ask (`applies`, `calc`; 2026-11-01), at the
/// calculation level `level`: per case and calculation the rigid solve
/// and, at level 3, the level-3 solve (failures printed and left out);
/// with what the level-3 solves took.
pub(crate) fn solve_for_rules<R>(
    line: &Line,
    library: &ohl_cables::Library,
    cases: &[WeatherCase],
    rules: &[R],
    applies: impl Fn(&R, &str) -> bool,
    calc: impl Fn(&R) -> ohl_clearance::calculation::Calc,
    level: &ohl_loads::CheckLevel,
) -> (Vec<RuleSolve>, ohl_loads::LevelTally) {
    let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
    let budget = ohl_wirefe::default_fe_budget();
    let mut tally = ohl_loads::LevelTally::default();
    let solved = ohl_clearance::calculation::solves(&names, rules, applies, calc)
        .into_iter()
        .map(|(k, c)| {
            let case = &cases[k];
            let l = ohl_clearance::calculation::line_for(line, c);
            let solve = level.solve(&l, library, case, &budget);
            tally.add(&solve);
            let label = ohl_clearance::calculation::label(&case.name, c);
            let mut failed = Vec::new();
            let mut keep = |results: &[Result<SectionShape, ohl_line::LineError>], what: &str| {
                let mut shapes = Vec::new();
                for (section, r) in l.sections.iter().zip(results) {
                    match r {
                        Ok(s) => shapes.push(s.clone()),
                        Err(e) => {
                            let id = &section.id;
                            let why = format!("\"{label}\"{what}: section {id} not solved: {e}");
                            failed.push((id.clone(), why));
                        }
                    }
                }
                shapes
            };
            let rigid = keep(&solve.rigid, "");
            let flexible = solve
                .flexible()
                .map(|f| keep(f, &format!(" (level {})", level.level.number())));
            RuleSolve {
                case: case.name.clone(),
                calc: c,
                rigid,
                flexible,
                failed,
            }
        })
        .collect();
    (solved, tally)
}

/// The sections of `solves` that were not solved, each a note that says it
/// was not checked.
pub(crate) fn not_solved(solves: &[RuleSolve]) -> Vec<String> {
    solves
        .iter()
        .flat_map(|s| &s.failed)
        .map(|(_, f)| format!("{}: {f}", ohl_clearance::not_checked::MARK))
        .collect()
}

/// Solves every section; failures are printed, left out and added to the
/// CSV `rows` ([`not_checked_row`]), the suspension strings the wire lifts
/// said.
fn solve(
    line: &Line,
    library: &ohl_cables::Library,
    case: &WeatherCase,
    rows: &mut String,
) -> Vec<SectionShape> {
    let (shapes, failed) = crate::solved::sections(line, library, case);
    for (id, e) in failed {
        println!("  section {id} not solved: {e}");
        not_checked_row(
            rows,
            &format!("\"{}\": section {id} not solved: {e}", case.name),
        );
    }
    for n in ohl_clearance::solve_notes::of_states([(case.name.as_str(), &shapes[..])]) {
        println!("  {n}");
    }
    shapes
}

/// A row of the CSV `rows` (its first line the columns) for what was not
/// checked: "not checked: `why`" in the first column, the others empty but
/// for a last one `status` ("not checked").
fn not_checked_row(rows: &mut String, why: &str) {
    let head = rows.lines().next().unwrap_or_default();
    let columns = head.matches(',').count();
    let status = if head.ends_with(",status") {
        "not checked"
    } else {
        ""
    };
    let first = csv_field(&format!("not checked: {why}"));
    let _ = writeln!(rows, "{first}{}{status}", ",".repeat(columns));
}

/// Prints `notes` (the local conditions') and what the wires' solve leaves
/// out for `check`; how many of them say that something is not checked.
fn say(
    notes: &[String],
    line: &Line,
    library: &ohl_cables::Library,
    check: ohl_clearance::solve_notes::Check<'_>,
) -> usize {
    let of = ohl_clearance::solve_notes::of(line, Some(library), [], check);
    for n in notes.iter().chain(&of) {
        println!("note: {n}");
    }
    ohl_clearance::not_checked::left_out(notes) + ohl_clearance::not_checked::left_out(&of)
}

/// A row of `ohl clearance row`: how far the wire of this span (`of`, with
/// its structures) goes to the right and to the left of the centreline,
/// whose edges are at `edges`; what goes beyond its edge with as many digits
/// as show it. `named`: the column `parameters`, where the file has one: whose
/// the wire is under. `all`: the case compared everything.
pub(crate) fn row_row(
    rows: &mut String,
    case: &str,
    of: (&Wire, [String; 2]),
    r: &ohl_clearance::blowout::RowResult,
    edges: [f64; 2],
    named: Option<&str>,
    all: bool,
) {
    let (w, [from, to]) = of;
    let named = named.map_or(String::new(), |n| format!("{},", csv_field(n)));
    let [right, left] = edges;
    let at = if r.right.0 - right >= r.left.0 - left {
        r.right.1
    } else {
        r.left.1
    };
    let _ = writeln!(
        rows,
        "{},{},{},{},{},{},{},{},{:.3},{:.3},{:.3},{named}{}",
        csv_field(case),
        csv_field(&w.section),
        w.span,
        csv_field(&from),
        csv_field(&to),
        shown(r.right.0, Some(right), 3),
        shown(r.left.0, Some(left), 3),
        shown(r.encroachment, Some(0.0), 3),
        at[0],
        at[1],
        at[2],
        ohl_clearance::written::status_at_most(r.encroachment, Some(0.0), all),
    );
}

fn wire_name(w: &Wire) -> String {
    format!("{} span {}", w.section, w.span)
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("written to {}", path.display());
    Ok(())
}

/// [`write`] of what `write` writes, a piece at a time.
fn write_with(
    path: &Path,
    write: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>,
) -> Result<(), String> {
    use std::io::Write as _;
    let all = || {
        let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
        write(&mut out)?;
        out.flush()
    };
    all().map_err(|e: std::io::Error| format!("{}: {e}", path.display()))?;
    println!("written to {}", path.display());
    Ok(())
}

/// The weather cases of `chosen` the galloping parameters apply to (an
/// error: none).
pub(crate) fn galloping_cases<'a>(
    params: &GallopingParams,
    chosen: &'a [WeatherCase],
) -> Result<Vec<&'a WeatherCase>, String> {
    let applying: Vec<_> = chosen.iter().filter(|c| params.applies(&c.name)).collect();
    if applying.is_empty() {
        let names: Vec<&str> = chosen.iter().map(|c| c.name.as_str()).collect();
        return Err(format!(
            "no weather case to run: the parameters' cases ({}) match none of those chosen ({})",
            params.cases.join(", "),
            names.join(", ")
        ));
    }
    Ok(applying)
}

/// The galloping ellipses of `line` checked in `case`, solved by the
/// parameters' calculation (2026-11-01; none: each section's own); `notes`
/// and what is said of the case's solve with them; and the sections that
/// did not solve, with why.
pub(crate) fn galloping_case(
    line: &Line,
    library: &ohl_cables::Library,
    params: &GallopingParams,
    case: &WeatherCase,
    mut notes: Vec<String>,
) -> Result<(ohl_reports::galloping::Checked, crate::solved::Failed), String> {
    let by = ohl_clearance::calculation::line_for(line, params.calculation);
    let (shapes, failed) = crate::solved::sections(&by, library, case);
    let words: Vec<String> = (failed.iter())
        .map(|(s, why)| format!("{s}: {why}"))
        .collect();
    notes.extend(ohl_clearance::solve_notes::of_states([(
        case.name.as_str(),
        &shapes[..],
    )]));
    let wires = galloping::galloping_wires(line, &shapes, library);
    // Exit clause: well under a second for any line; 5 min is far beyond.
    let budget = Budget::new().time_limit(Duration::from_secs(300));
    let c = ohl_reports::galloping::checked(params, &wires, &case.name, &words, notes, &budget)?;
    Ok((c, failed))
}

/// The CSV row of pair `p` in `case`, its spans' structures those of `line`
/// (2026-12-02); `all`: nothing was left out of the case
/// ([`ohl_clearance::written::status`]).
pub(crate) fn galloping_row(
    rows: &mut String,
    case: &str,
    p: &ohl_reports::galloping::Pair,
    line: &Line,
    all: bool,
) {
    let [a_from, a_to] = line.span_structures(&p.a.0, p.a.1);
    let [b_from, b_to] = line.span_structures(&p.b.0, p.b.1);
    let [distance, required, _] = ohl_clearance::written::cells(p.distance, p.required);
    let _ = writeln!(
        rows,
        "{},{},{},{},{},{},{},{},{},{},{distance},{required},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{}",
        csv_field(case),
        csv_field(&p.method),
        csv_field(&p.a.0),
        p.a.1,
        csv_field(&a_from),
        csv_field(&a_to),
        csv_field(&p.b.0),
        p.b.1,
        csv_field(&b_from),
        csv_field(&b_to),
        p.distance <= 0.0,
        p.at,
        p.axes[0][0],
        p.axes[0][1],
        p.axes[1][0],
        p.axes[1][1],
        p.rest[0][0],
        p.rest[0][1],
        p.rest[0][2],
        ohl_clearance::written::status(p.distance, p.required, all),
    );
}

/// Runs `ohl clearance …`.
pub fn clearance(command: ClearanceCommand) -> Result<Verdict, String> {
    // Not kept, and not checked, over the cases.
    let (mut broken, mut open) = (0, 0);
    match command {
        ClearanceCommand::Galloping {
            model,
            cases: case_args,
            params,
            csv,
        } => {
            let (mut line, library) = load(&model)?;
            let chosen = cases(&case_args, &mut line)?;
            let (line, local) = crate::local::conditions(
                line,
                ohl_line::local::Purpose::Strength,
                &chosen,
                case_args.local,
                crate::local::TO_TAKE_FLAG,
            );
            let of_line = say(
                &local,
                &line,
                &library,
                ohl_clearance::solve_notes::Check::own(ohl_clearance::solve_notes::Own::Galloping),
            );
            open += of_line;
            let params = GallopingParams::load(&params)?;
            println!(
                "galloping: {} — {} methods",
                if params.name.is_empty() {
                    "parameters"
                } else {
                    &params.name
                },
                params.methods.len()
            );
            let mut rows = String::from(
                "case,method,section,span,from_structure,to_structure,other_section,other_span,other_from_structure,other_to_structure,distance_m,required_m,overlap,at_fraction,major_m,minor_m,other_major_m,other_minor_m,x,y,z,status\n",
            );
            for case in galloping_cases(&params, &chosen)? {
                let started = Instant::now();
                let (c, failed) = galloping_case(&line, &library, &params, case, Vec::new())?;
                for (id, e) in &failed {
                    not_checked_row(
                        &mut rows,
                        &format!("\"{}\": section {id} not solved: {e}", case.name),
                    );
                }
                let alone = (c.rows.is_empty() && c.safety.is_empty()).then(|| {
                    format!(
                        "{}: no two wires of a span to compare",
                        ohl_clearance::not_checked::MARK
                    )
                });
                let left_out = [&c.safety, &c.notes]
                    .map(|n| ohl_clearance::not_checked::left_out(n))
                    .iter()
                    .sum::<usize>()
                    + alone.iter().count();
                broken += c.below();
                open += left_out;
                println!(
                    "case \"{}\": {} wire pairs × methods checked, {} overlapping, {} below the required clearance ({:.1?}){}",
                    c.case,
                    c.rows.len(),
                    c.rows.iter().filter(|p| p.distance <= 0.0).count(),
                    c.below(),
                    started.elapsed(),
                    left_out_words(left_out)
                );
                // What was not checked (2026-11-15), and what the case's
                // solve leaves out.
                for note in c.safety.iter().chain(&alone).chain(&c.notes) {
                    println!("  {note}");
                }
                for p in c.rows.iter().take(20) {
                    let d = p
                        .required
                        .map_or(2, |r| ohl_clearance::written::decimals(p.distance, r, 2));
                    println!(
                        "  {:<22} {:<16} {:<16} {:>8.d$} m{} at {:.0} % (ellipses {:.2} × {:.2}, {:.2} × {:.2} m)",
                        p.method,
                        format!("{} span {}", p.a.0, p.a.1),
                        format!("{} span {}", p.b.0, p.b.1),
                        p.distance,
                        p.required
                            .map_or(String::new(), |r| format!(" (required {r:.d$} m)")),
                        p.at * 100.0,
                        p.axes[0][0],
                        p.axes[0][1],
                        p.axes[1][0],
                        p.axes[1][1],
                    );
                }
                let all = of_line + left_out == 0 && !c.incomplete();
                for p in &c.rows {
                    galloping_row(&mut rows, &c.case, p, &line, all);
                }
            }
            if let Some(path) = csv {
                write(&path, &rows)?;
            }
        }
        ClearanceCommand::Row {
            model,
            cases: case_args,
            half_width,
            left,
            right,
            csv,
        } => {
            let (mut line, library) = load(&model)?;
            let chosen = cases(&case_args, &mut line)?;
            let (line, local) = crate::local::conditions(
                line,
                ohl_line::local::Purpose::Clearance,
                &chosen,
                case_args.local,
                crate::local::TO_TAKE_FLAG,
            );
            let of_line = say(
                &local,
                &line,
                &library,
                ohl_clearance::solve_notes::Check {
                    every_set: true,
                    ..ohl_clearance::solve_notes::Check::own(
                        ohl_clearance::solve_notes::Own::RightOfWay,
                    )
                },
            );
            // Under every set the routes of a section give (2027-01-01).
            let again = ohl_clearance::parameter_sets::solves_again(&line, &|_| true, false);
            let of_sets = ohl_clearance::parameter_sets::of_each_wire(
                &line,
                line.sections.iter().map(|s| s.id.as_str()).collect(),
                None,
                "swing further out",
            );
            for n in &of_sets {
                println!("note: {n}");
            }
            let of_line = of_line + ohl_clearance::not_checked::left_out(&of_sets);
            open += of_line;
            let (left, right) = (left.unwrap_or(half_width), right.unwrap_or(half_width));
            let centres = ohl_clearance::blowout::centrelines(&line);
            let mut rows = String::from(
                "case,section,span,from_structure,to_structure,right_m,left_m,encroachment_m,x,y,z",
            );
            // (A column more, before the status, on a line whose routes have
            // parameters of their own, as `ohl zones`.)
            let sets = line.has_route_parameters();
            rows.push_str(if sets { ",parameters" } else { "" });
            rows.push_str(",status\n");
            for case in &chosen {
                let shapes = solve(&line, &library, case, &mut rows);
                let wires = wires_of(&line, &shapes, &[]);
                let mut results = ohl_clearance::blowout::row_check(&wires, &centres, left, right);
                let (under, failed) = ohl_clearance::blowout::worst_of_sets(
                    &again,
                    &library,
                    case,
                    &centres,
                    [left, right],
                    &wires,
                    &mut results,
                );
                for f in &failed {
                    println!("  section {f}");
                    not_checked_row(&mut rows, &format!("section {f}"));
                }
                let mut results: Vec<_> = results.into_iter().zip(under).collect();
                results.sort_by(|a, b| b.0.encroachment.total_cmp(&a.0.encroachment));
                let beyond = results
                    .iter()
                    .filter(|r| over(r.0.encroachment, 0.0))
                    .count();
                broken += beyond;
                let mut left_out = Vec::new();
                match line.sections.len() - shapes.len() {
                    0 => {}
                    n => left_out.push(format!(
                        "{n} section(s) not solved: how far their wires swing is not known. Safe: \
                         see above why each does not solve"
                    )),
                }
                match failed.len() {
                    0 => {}
                    n => left_out.push(format!(
                        "{n} solve(s) of a section under another route's parameters failed: how far \
                         its wires swing under them is not known. Safe: see above why each does not \
                         solve"
                    )),
                }
                match wires.len() - results.len() {
                    0 => {}
                    n => left_out.push(format!(
                        "{n} wire(s) without points or a route's centreline: they are compared \
                         with nothing. Safe: an alignment along them"
                    )),
                }
                open += left_out.len();
                println!(
                    "case \"{}\": {} wires, {beyond} beyond the right of way (left {left} m, right {right} m){}",
                    case.name,
                    results.len(),
                    left_out_words(left_out.len())
                );
                for n in &left_out {
                    println!("  {}: {n}", ohl_clearance::not_checked::MARK);
                }
                for (r, under) in results.iter().take(10) {
                    println!(
                        "  {:<18} right {:>7} m  left {:>7} m  {}{}",
                        wire_name(&wires[r.wire]),
                        shown(r.right.0, Some(right), 2),
                        shown(r.left.0, Some(left), 2),
                        if over(r.encroachment, 0.0) {
                            format!("{} m beyond", shown(r.encroachment, Some(0.0), 2))
                        } else {
                            format!("{:.2} m inside", -r.encroachment)
                        },
                        (under.as_ref()).map_or(String::new(), |u| format!(", {u}"))
                    );
                }
                let all = of_line + left_out.len() == 0;
                for (r, under) in &results {
                    let w = &wires[r.wire];
                    // The span's structures (2026-12-02).
                    let of = (w, line.span_structures(&w.section, w.span));
                    let named = sets.then(|| under.as_deref().unwrap_or_default());
                    row_row(&mut rows, &case.name, of, r, [right, left], named, all);
                }
            }
            if let Some(path) = csv {
                write(&path, &rows)?;
            }
        }
    }
    Ok(Verdict::of(broken, open))
}

/// A point source and its class scheme.
fn source(
    p: &PointArgs,
) -> Result<(Box<dyn ohl_pointcloud::PointSource>, ohl_lidar::ClassScheme), String> {
    let source: Box<dyn ohl_pointcloud::PointSource> = match (&p.pointcloud, &p.lidar) {
        (Some(spec), _) => {
            let (file, name) = ohl_lidar::cloud_spec(spec);
            Box::new(ohl_pointcloud::CloudSource::open_whole_read_only(
                file, name,
            )?)
        }
        (None, Some(dir)) => Box::new(ohl_pointcloud::TileSource {
            tiles: ohl_lidar::tiles_in(dir).map_err(|e| e.to_string())?,
            scheme: None,
        }),
        (None, None) => return Err("give --pointcloud or --lidar".into()),
    };
    let scheme = match (&p.lidar_classes, source.class_scheme()) {
        (Some(path), _) => ohl_lidar::ClassScheme::load(path)?,
        (None, Some(text)) => ohl_lidar::ClassScheme::parse(&text)?,
        (None, None) => ohl_lidar::ClassScheme::asprs(),
    };
    Ok((source, scheme))
}

/// Class numbers of `roles` (default `fallback`), an error when none.
fn classes_of(
    scheme: &ohl_lidar::ClassScheme,
    roles: &[String],
    fallback: &[&str],
) -> Result<Vec<u8>, String> {
    let roles: Vec<String> = if roles.is_empty() {
        fallback.iter().map(|r| r.to_string()).collect()
    } else {
        roles.to_vec()
    };
    let mut codes: Vec<u8> = roles
        .iter()
        .flat_map(|r| scheme.codes_with_role(r))
        .collect();
    codes.sort_unstable();
    codes.dedup();
    if codes.is_empty() {
        return Err(format!(
            "no class of \"{}\" has the role {}",
            scheme.name,
            roles.join(" or ")
        ));
    }
    Ok(codes)
}

/// Exit clause of point reading: ~1 min per 10⁸ points from LAZ.
const READING_LIMIT: Duration = Duration::from_secs(1800);

fn reading_budget() -> Budget {
    Budget::new().time_limit(READING_LIMIT)
}

/// The vegetation points checked at a time when they are more than are held
/// (16 bytes each).
const VEGETATION_BATCH: usize = 1 << 22;

/// Runs `ohl lidar classify`.
pub fn classify(a: ClassifyArgs) -> Result<(), String> {
    use ohl_lidar::LidarPoint;
    let started = Instant::now();
    let corridor = match &a.line {
        Some(path) => {
            let line = crate::project::load_line(path)?;
            let routes: Vec<Vec<[f64; 2]>> = ohl_clearance::blowout::centrelines(&line)
                .iter()
                .map(|c| c.points.iter().map(|p| [p[0], p[1]]).collect())
                .collect();
            Some(ohl_lidar::Corridor::new(&routes, a.corridor))
        }
        None => None,
    };
    let mut points: Vec<LidarPoint> = Vec::new();
    let mut too_many = false;
    let mut push = |p: LidarPoint| {
        if points.len() < a.max_points {
            points.push(p);
        } else {
            too_many = true;
        }
    };
    let is_cloud = a.input.contains('#') || ohl_core::files::is_project_file(Path::new(&a.input));
    let (crs, scheme_text) = if is_cloud {
        let (file, name) = ohl_lidar::cloud_spec(&a.input);
        let src = ohl_pointcloud::CloudSource::open_whole_read_only(file, name)?;
        ohl_pointcloud::PointSource::visit(
            &src,
            corridor.as_ref(),
            None,
            &reading_budget(),
            &mut |x, y, z, class| {
                push(LidarPoint {
                    x,
                    y,
                    z,
                    class,
                    intensity: 0,
                    return_number: 1,
                    number_of_returns: 1,
                })
            },
        )?;
        if let Some(n) = ohl_pointcloud::PointSource::missing(&src) {
            println!("{n}");
        }
        (src.cloud().crs.clone(), src.cloud().class_scheme.clone())
    } else {
        let tiles = ohl_lidar::tiles_in(Path::new(&a.input)).map_err(|e| e.to_string())?;
        ohl_lidar::for_each_record(&tiles, corridor.as_ref(), &reading_budget(), |p| push(*p))
            .map_err(|e| e.to_string())?;
        (String::new(), None)
    };
    if too_many {
        return Err(format!(
            "more than {} points: classify a corridor (--line) or raise --max-points",
            a.max_points
        ));
    }
    println!("read {} points ({:.1?})", points.len(), started.elapsed());
    let params = ohl_lidar::classify::ClassifyParams {
        cell: a.cell,
        max_window: a.max_window,
        slope: a.slope,
        ground_tolerance: a.ground_tolerance,
        reclassify: if a.reclassify.is_empty() {
            vec![0, 1]
        } else {
            a.reclassify.clone()
        },
        ..Default::default()
    };
    // Exit clause: ~3 million points a second; 30 min is far beyond.
    let budget = Budget::new().time_limit(Duration::from_secs(1800));
    let t = Instant::now();
    let stats =
        ohl_lidar::classify::classify(&mut points, &params, &budget).map_err(|e| e.to_string())?;
    println!(
        "classified {} points, kept {} ({} of {} cells ground, {:.1?})",
        stats.classified,
        stats.kept,
        stats.ground_cells,
        stats.cells,
        t.elapsed()
    );
    let names = ohl_lidar::ClassScheme::asprs();
    for (class, n) in stats.counts.iter().enumerate().filter(|(_, n)| **n > 0) {
        let name = names
            .class(class as u8)
            .map_or(String::new(), |c| c.name.clone());
        println!("  {class:>3} {n:>12}  {name}");
    }
    let lower = a.out.to_lowercase();
    if lower.ends_with(".las") || lower.ends_with(".laz") {
        ohl_lidar::classify::write_las(Path::new(&a.out), &points, &budget)
            .map_err(|e| e.to_string())?;
        println!("written to {}", a.out);
    } else {
        let (file, name) = ohl_lidar::cloud_spec(&a.out);
        let name = name.ok_or("write the output as FILE.ohl#cloud-name (or a .las/.laz file)")?;
        let mut store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
        if store
            .clouds()
            .map_err(|e| e.to_string())?
            .iter()
            .any(|c| c.name == name)
        {
            if !a.replace {
                return Err(format!(
                    "{} already holds a cloud \"{name}\" (--replace to replace it)",
                    file.display()
                ));
            }
            store.delete_cloud(name).map_err(|e| e.to_string())?;
        }
        let (cloud, _) = store
            .import_points(
                name,
                &crs,
                scheme_text.as_deref(),
                ohl_pointcloud::DEFAULT_CHUNK,
                ohl_pointcloud::DEFAULT_SCALE,
                points.iter().cloned(),
                &budget,
            )
            .map_err(|e| e.to_string())?;
        println!(
            "stored as \"{}\" in {} ({} points)",
            cloud.name,
            file.display(),
            cloud.points
        );
    }
    Ok(())
}

impl VegetationArgs {
    /// Whether the findings are grouped into work sites.
    fn wants_sites(&self) -> bool {
        self.sites.is_some()
            || self.site_points.is_some()
            || self.kml.is_some()
            || self.shapefile.is_some()
            || self.report.is_some()
    }
}

/// What a report of `ohl lidar vegetation` holds beside its findings.
struct VegetationRun<'a> {
    params: &'a VegetationParams,
    ground: Option<&'a ohl_terrain::Terrain>,
    questionable: &'a [ohl_clearance::vegetation::Questionable],
    questionable_points: u64,
    points: u64,
    classes: &'a [(u8, String)],
    notes: &'a [String],
}

/// The findings of `ohl lidar vegetation` in work sites: listed, and
/// written as asked.
fn work_sites(
    a: &VegetationArgs,
    line: &Line,
    positions: &Arc<ohl_clearance::positions::Positions>,
    findings: &ohl_clearance::found::FoundBySpan,
    questionable: &[([f64; 3], u8, String)],
    run: &VegetationRun<'_>,
) -> Result<(), String> {
    use ohl_clearance::work_sites as ws;
    let names = ws::span_names(positions, line);
    let sites = ws::work_sites(findings, a.site_distance);
    println!(
        "work sites: {} of {} findings, those within {} m of each other in plan together",
        sites.sites.len(),
        findings.len(),
        a.site_distance
    );
    const SHOWN: usize = 20;
    for (k, s) in sites.sites.iter().take(SHOWN).enumerate() {
        let worst = s.worst(findings);
        let d = ohl_clearance::written::decimals(worst, 0.0, 2);
        println!(
            "  site {}: {} points ({} grow in, {} fall in), worst margin {worst:.d$} m, {:.0} × {:.0} m at ({:.1}, {:.1}): {}",
            k + 1,
            s.points,
            s.grow_in,
            s.fall_in,
            s.length,
            s.width,
            s.centre[0],
            s.centre[1],
            ws::spans_words(s, &names)
        );
    }
    if sites.sites.len() > SHOWN {
        println!(
            "  … {} more (every one in the files)",
            sites.sites.len() - SHOWN
        );
    }
    if let Some(path) = &a.sites {
        write(path, &ws::sites_csv(&sites, findings, &names))?;
    }
    if let Some(path) = &a.site_points {
        write_with(path, |out| {
            ws::write_site_points_csv(out, &sites, findings, &names)
        })?;
    }
    if let Some(path) = &a.report {
        use ohl_reports::danger_trees as trees;
        let drawn = trees::drawn(findings, &sites, &names, positions, run.params, run.ground);
        let listed: Vec<trees::Questionable> = (run.questionable.iter())
            .zip(questionable)
            .map(|(q, (point, class, why))| {
                let w = &positions.spans[q.span].wire;
                trees::Questionable {
                    point: *point,
                    class: *class,
                    near: ws::SpanName {
                        section: w.section.clone(),
                        span: w.span,
                        structures: line.span_structures(&w.section, w.span),
                    },
                    distance: q.distance,
                    why: why.clone(),
                }
            })
            .collect();
        let inp = trees::Inputs {
            line,
            findings,
            sites: &sites,
            names: &names,
            drawn: &drawn,
            questionable: &listed,
            questionable_points: run.questionable_points,
            params: run.params,
            has_ground: run.ground.is_some(),
            points: run.points,
            cases: &positions.cases,
            classes: run.classes,
            notes: run.notes,
            source: "ohl lidar vegetation",
            stale: None,
            // (It ends with an error where not every point was checked.)
            unchecked: &[],
            sections: line.sections.len(),
        };
        let title = ohl_reports::title_of(line, "line");
        let made = trees::report(&inp, &title, &ohl_drawing::today());
        println!("report: {}", made.verdict);
        write(path, &made.document.html())?;
    }
    if a.kml.is_none() && a.shapefile.is_none() {
        return Ok(());
    }
    use ohl_reports::gis;
    let layers = gis::vegetation_layers(&gis::Vegetation {
        findings,
        sites: &sites,
        names: &names,
        questionable,
        unchecked: &[],
    });
    if let Some(path) = &a.shapefile {
        gis::write_shapefiles(path, &layers, &line.crs)?;
        println!("written to {}", path.display());
    }
    if let Some(path) = &a.kml {
        let what = format!(
            "Vegetation and danger trees: {} findings in {} work sites, {} points of questionable trees",
            findings.len(),
            sites.sites.len(),
            questionable.len()
        );
        gis::write_kml(path, &layers, &line.crs, &line.name, &what)
            .map_err(|e| format!("--kml: {e}"))?;
        println!("written to {}", path.display());
    }
    Ok(())
}

/// What the vegetation check goes through.
struct VegetationRead {
    /// The vegetation points, held while they are few
    /// ([`VegetationArgs::held_points`]); none: more, read again when they
    /// are checked, a batch at a time (2026-12-28: held, their memory grew
    /// with the survey).
    points: Option<Vec<Point>>,
    /// How many there are, held or not.
    count: usize,
    /// The ground made of the ground points.
    terrain: Option<ohl_terrain::Terrain>,
    /// How far from the spans they were read, m.
    width: f64,
}

/// Runs `ohl lidar vegetation`.
pub fn vegetation(a: VegetationArgs) -> Result<Verdict, String> {
    let (mut line, library) = load(&a.model)?;
    let chosen = cases(&a.cases, &mut line)?;
    let (line, local) = crate::local::conditions(
        line,
        ohl_line::local::Purpose::Clearance,
        &chosen,
        a.cases.local,
        crate::local::TO_TAKE_FLAG,
    );
    let solve_check = ohl_clearance::solve_notes::Check {
        // (Said by the check itself.)
        rigid: false,
        // (`solve_positions`: every set's positions.)
        every_set: true,
        ..ohl_clearance::solve_notes::Check::below(&[None])
    };
    say(&local, &line, &library, solve_check);
    let (source, scheme) = source(&a.points)?;
    let classes = if a.classes.is_empty() {
        classes_of(&scheme, &a.role, &["vegetation"])?
    } else {
        let mut c = a.classes.clone();
        c.sort_unstable();
        c.dedup();
        c
    };
    let ground_classes = scheme.codes_with_role(&a.ground_role);
    let mut wanted = classes.clone();
    wanted.extend(&ground_classes);
    wanted.sort_unstable();
    wanted.dedup();
    let (mut is_veg, mut is_ground) = ([false; 256], [false; 256]);
    classes.iter().for_each(|&c| is_veg[c as usize] = true);
    ground_classes
        .iter()
        .for_each(|&c| is_ground[c as usize] = true);
    // Points kept in memory as whole millimetres from the first structure.
    let origin = line.structures.first().map_or([0.0; 3], |s| s.position);
    use ohl_clearance::rules::Requirement;
    let fixed = |r: &Option<Requirement>| match r {
        Some(Requirement::Fixed(d)) => Some(*d),
        _ => None,
    };
    let by_voltage = |r: &Option<Requirement>| r.clone().filter(Requirement::by_voltage);
    let params = VegetationParams {
        clearance: fixed(&a.clearance).unwrap_or(5.0),
        clearance_by_voltage: by_voltage(&a.clearance),
        allowance_by_voltage: by_voltage(&a.fall_allowance),
        rectangle: a
            .clearance_across
            .clone()
            .zip(a.clearance_up.clone())
            .map(|(across, up)| ohl_clearance::vegetation::Rectangle { across, up }),
        growth_per_year: a.growth,
        years: a.years,
        buffer: a.buffer,
        fall_in: a.fall_in,
        root_ball: a.root_ball,
        fall_through_ground: a.fall_through_ground,
        fall_allowance: fixed(&a.fall_allowance)
            .unwrap_or(ohl_clearance::vegetation::DEFAULT_FALL_ALLOWANCE),
        max_tree_height: a.max_tree_height,
        max_base_ground_distance: Some(a.max_base_ground_distance).filter(|d| d.is_finite()),
        structures: line.solver.structures,
        // Every finding, for the work sites.
        keep_all: a.wants_sites(),
        ..VegetationParams::default()
    };
    if !a.site_distance.is_finite() || a.site_distance < 0.0 {
        return Err("--site-distance: a distance of 0 m or more".into());
    }
    let band_levels = ohl_clearance::positions::BandLevels::from_options(
        a.band_spacing,
        a.band_levels,
        ohl_clearance::positions::BandLevels::DEFAULT,
    )
    .map_err(|e| format!("--band-spacing: {e}"))?;
    // Exit clause of the whole run (solves, checks, lines).
    let budget = Budget::new().time_limit(Duration::from_secs(a.time_limit));
    let t = Instant::now();
    let mut positions = ohl_clearance::positions::solve_positions(
        &line,
        &library,
        &chosen,
        ohl_clearance::positions::PositionOptions {
            swing_arc: a.swing_arc,
            wind_steps: a.wind_step.map(|step| ohl_clearance::rules::WindSteps {
                stepped: true,
                step,
                sides: a.wind_sides,
                arc: false,
                band_margin: a.band_margin,
                ..Default::default()
            }),
            // The danger-tree check leaves the jumpers out.
            jumpers: false,
            band_margin: a.band_margin,
            band_levels,
            ..Default::default()
        },
        &budget,
    )?;
    let solved = t.elapsed();
    // The points and the ground, read once the wires are solved: as far as
    // the check looks from any wire in any position, by the largest
    // distances required at the wires' voltages (2026-12-25; before, the
    // search distance alone).
    let read = |width: f64, near: &mut dyn FnMut([f64; 2])| -> Result<VegetationRead, String> {
        let (mut points, mut count) = (Some(Vec::new()), 0usize);
        let mut ground = ohl_lidar::LowestPerCell::new(Some(1.0));
        let started = Instant::now();
        source.visit(
            Some(&ohl_lidar::Corridor::along_spans(&line, width)),
            Some(&wanted),
            &reading_budget(),
            &mut |x, y, z, c| {
                if is_ground[c as usize] {
                    ground.add(x, y, z);
                }
                if is_veg[c as usize] {
                    let p = millimetres([x, y, z], origin);
                    let [px, py, _] = metres(p, origin);
                    near([px, py]);
                    count += 1;
                    match &mut points {
                        Some(held) if held.len() < a.held_points => held.push((p, c)),
                        more => *more = None,
                    }
                }
            },
        )?;
        let terrain = if ground.points().len() >= 3 {
            Some(ground.terrain(Some(50.0)).map_err(|e| e.to_string())?)
        } else {
            None
        };
        println!(
            "points: {} — {} vegetation points of classes {classes:?}, ground {} points ({:.1?})",
            source.describe(),
            count,
            ground.points().len(),
            started.elapsed()
        );
        if let Some(n) = ohl_clearance::reach::read_within(
            width,
            a.corridor,
            &format!("--corridor {} m", a.corridor),
        ) {
            println!("  {n}");
        }
        Ok(VegetationRead {
            points,
            count,
            terrain,
            width,
        })
    };
    let width = a.corridor.max(params.read_width(&positions, &line));
    let reach = params.reach(&positions.voltages());
    let mut near =
        (a.unbalanced_ice).map(|_| ohl_clearance::vegetation::SpansNear::new(&positions, reach));
    let mut found = read(width, &mut |p| {
        if let Some(n) = &mut near {
            n.add(p);
        }
    })?;
    let spans = near.map(|n| n.spans());
    let t = Instant::now();
    if let Some((mode, spans)) = a.unbalanced_ice.zip(spans) {
        let solves = ohl_clearance::positions::add_unbalanced_ice(
            &mut positions,
            &line,
            &library,
            &chosen,
            mode,
            &spans,
            &budget,
        )?;
        println!(
            "unbalanced ice: {} of {} spans with vegetation within {reach:.1} m, {solves} solves",
            spans.len(),
            positions.spans.len()
        );
        // A wire with more ice on its own span swings further out.
        let wider = params.read_width(&positions, &line);
        if wider > width {
            found = read(wider, &mut |_| {})?;
        }
    }
    let solved = solved + t.elapsed();
    for n in &positions.notes {
        println!("  {n}");
    }
    // Where the cloud has no points as far as the check looks (2026-12-26).
    let looked = params.read_width(&positions, &line);
    let gaps = source.gaps(
        &ohl_lidar::Corridor::along_spans(&line, looked),
        &scheme.codes_with_role("noise"),
        &reading_budget(),
    )?;
    let scan_ends = params.scan_ends_note(&positions, &line, &gaps, &budget)?;
    if let Some(n) = &scan_ends {
        println!("  {n}");
    }
    let missing = source.missing();
    if let Some(n) = &missing {
        println!("  {n}");
    }
    let count = |k: PositionKind| positions.positions.iter().filter(|p| p.kind == k).count();
    println!(
        "positions: {} spans, {} cases — {} as the case, {} left, {} right, {} swing arcs{}, {} wind steps, {} with unbalanced ice ({:.1?})",
        positions.spans.len(),
        positions.cases.len(),
        count(PositionKind::Case),
        count(PositionKind::Left),
        count(PositionKind::Right),
        count(PositionKind::Arc),
        if a.swing_arc {
            format!(
                " (band margin {} m, band levels {})",
                a.band_margin,
                band_levels.words()
            )
        } else {
            String::new()
        },
        count(PositionKind::Still) + count(PositionKind::StepLeft) + count(PositionKind::StepRight),
        count(PositionKind::Ice) + count(PositionKind::IceLeft) + count(PositionKind::IceRight),
        solved
    );
    // Neither the arc nor the steps: said (safe side).
    let blowouts_only = (!a.swing_arc
        && a.wind_step.is_none()
        && chosen.iter().any(|c| c.wind_pressure.si() > 0.0))
    .then(|| {
        "NOT ON THE SAFE SIDE: without --swing-arc or --wind-step only still air and the full \
         blowouts are checked — a point nearer a wire between them is not found; safe: \
         --swing-arc"
            .to_owned()
    });
    if let Some(n) = &blowouts_only {
        println!("  {n}");
    }
    let positions = Arc::new(positions);
    let t = Instant::now();
    let mut check =
        VegetationCheck::with_positions(Arc::clone(&positions), &classes, params.clone());
    let VegetationRead {
        points: held,
        count: vegetation_points,
        terrain,
        width,
    } = found;
    match held {
        Some(points) => {
            let point = |(p, c): &Point| {
                let [x, y, z] = metres(*p, origin);
                (x, y, z, *c)
            };
            check.visit_parallel(terrain.as_ref(), &points, point, &budget)?;
        }
        // The exit clause of the run holds for the checks together.
        None => {
            let batches = Batches {
                source: source.as_ref(),
                pieces: &Pieces::whole(&line, width),
                classes: &classes,
                origin,
                ground: terrain.as_ref(),
                size: VEGETATION_BATCH.min(a.held_points.max(1)),
                limit: &|_, _| Duration::from_secs(a.time_limit),
                cancel: ohl_core::budget::CancelToken::new(),
                progress: None,
            };
            let ended = vegetation_batches::check(&mut check, &batches)?;
            // (Its results are of every point or none.)
            if let Some((_, why)) = ended.early {
                return Err(why);
            }
        }
    }
    let (points, work) = (check.points, check.work);
    for w in check.warnings() {
        println!("  warning: {w}");
    }
    if let Some(n) = check.too_tall_note() {
        println!("  warning: {n}");
    }
    let no_ground = a.fall_in && terrain.is_none();
    if no_ground {
        println!(
            "  {}: trees that could fall onto a wire: no ground points to take their height from. \
             A tree outside the clearance can still reach a wire when it falls. Safe: ground \
             points in the cloud (--ground-role)",
            ohl_clearance::not_checked::MARK
        );
    }
    // (A cloud whose vegetation has no class looks like a line without.)
    let no_trees = (vegetation_points == 0).then(|| {
        format!(
            "{}: no vegetation points of the classes {classes:?} as far as the check looks: \
             nothing is compared. Trees whose points have another class are not found. Safe: \
             points sorted into classes, or --classes with those the trees have",
            ohl_clearance::not_checked::MARK
        )
    });
    if let Some(n) = &no_trees {
        println!("  {n}");
    }
    // What the page of --report says too.
    let mut said = local;
    said.extend(no_trees);
    said.extend(ohl_clearance::solve_notes::of(
        &line,
        Some(&library),
        [],
        solve_check,
    ));
    said.extend(blowouts_only);
    said.extend(scan_ends);
    said.extend(missing);
    said.extend(positions.notes.iter().cloned());
    said.extend(check.warnings().iter().cloned());
    said.extend(check.too_tall_note());
    said.extend(ohl_clearance::vegetation::questionable_note(
        check.questionable_points,
        check.questionable().len(),
        check.fall_reach(),
    ));
    if params.fall_in && check.without_ground > 0 {
        println!(
            "  {} points without a tree base (no fall-in check): {} with no ground below them, {} with no ground point within {} m",
            check.without_ground,
            check.without_ground - check.ground_too_far,
            check.ground_too_far,
            params.max_base_ground_distance.unwrap_or(f64::INFINITY)
        );
    }
    // The questionable points (2026-11-11): none silently unchecked.
    let questionable_points = check.questionable_points;
    let questionable = check.questionable().to_vec();
    if let Some(n) = ohl_clearance::vegetation::questionable_note(
        questionable_points,
        questionable.len(),
        check.fall_reach(),
    ) {
        println!("  warning: {n}");
        const SHOWN: usize = 20;
        for q in questionable.iter().take(SHOWN) {
            let w = &positions.spans[q.span].wire;
            println!(
                "    questionable: class {} at ({:.2}, {:.2}, {:.2}), {:.1} m in plan from {} span {}: {}",
                q.class,
                q.point[0],
                q.point[1],
                q.point[2],
                q.distance,
                w.section,
                w.span + 1,
                q.why.words(params.max_base_ground_distance)
            );
        }
        if questionable.len() > SHOWN {
            println!(
                "    … {} more{}",
                questionable.len() - SHOWN,
                if a.csv.is_some() {
                    " (every one listed in the CSV)"
                } else {
                    " (--csv lists them)"
                }
            );
        }
    }
    // With the distances applied: by voltage, the largest of any wire.
    let params = check.params().clone();
    let (results, found) = check.finish_found();
    let (enc, fall): (u64, u64) = results
        .iter()
        .fold((0, 0), |(e, f), r| (e + r.encroaching, f + r.fall_in));
    let elapsed = t.elapsed();
    let within = match (&a.clearance_across, &a.clearance_up) {
        (Some(across), Some(up)) => format!(
            "the rectangle of {} across and {} up (each + growth {:.2} + buffer {:.2})",
            across,
            up,
            params.growth(),
            params.buffer,
        ),
        _ => format!(
            "{:.2} m (clearance {:.2} + growth {:.2} + buffer {:.2})",
            params.clearance + params.growth() + params.buffer,
            params.clearance,
            params.growth(),
            params.buffer,
        ),
    };
    // (The page says of itself that there is no ground.)
    let left_out = ohl_clearance::not_checked::left_out(&said) + usize::from(no_ground);
    println!(
        "{enc} points within {within}, {fall} points of trees that could fall in (root ball {}, allowance {:.2} m) — {points} points in {elapsed:.1?}, {:.2} µs a point{}",
        params.root_ball,
        params.fall_allowance,
        elapsed.as_secs_f64() * 1e6 / points.max(1) as f64,
        left_out_words(left_out)
    );
    println!(
        "  work: {} point–span pairs, {} distances to positions, {} fall sectors, {} sheltered by the ground",
        work.pairs, work.distances, work.sectors, work.sheltered
    );
    println!(
        "  {:<18} {:>8} {:>8} {:>10} {:<26} {:>13} {:<26}",
        "span",
        "grow-in",
        "fall-in",
        "nearest m",
        "case, position",
        "fall margin m",
        "case, position"
    );
    let place = |k: Option<usize>| k.map_or("-".to_owned(), |k| positions.describe(k));
    for (s, r) in positions.spans.iter().zip(&results) {
        if r.encroaching == 0 && r.fall_in == 0 {
            continue;
        }
        println!(
            "  {:<18} {:>8} {:>8} {:>10} {:<26} {:>13} {:<26}",
            wire_name(&s.wire),
            r.encroaching,
            r.fall_in,
            r.nearest
                .map_or("-".into(), |v| format!("{:.2}", v.distance)),
            place(r.nearest.and_then(|v| v.position)),
            r.worst_fall
                .and_then(|v| v.fall_margin)
                .map_or("-".into(), |f| format!("{f:.2}")),
            place(r.worst_fall.and_then(|v| v.fall_position)),
        );
    }
    if let Some(path) = &a.csv {
        let mut text = ohl_clearance::vegetation::danger_csv(&positions, &results, &params, &line);
        text.push_str(&ohl_clearance::vegetation::questionable_csv(
            &positions,
            &questionable,
            &params,
            &line,
        ));
        write(path, &text)?;
    }
    if a.wants_sites() {
        let names: Vec<(u8, String)> = (scheme.classes.iter())
            .map(|c| (c.code, c.name.clone()))
            .collect();
        let run = VegetationRun {
            params: &params,
            ground: terrain.as_ref(),
            questionable: &questionable,
            questionable_points,
            points,
            classes: &names,
            notes: &said,
        };
        let questionable: Vec<_> = questionable
            .iter()
            .map(|q| {
                (
                    q.point,
                    q.class,
                    q.why.words(params.max_base_ground_distance),
                )
            })
            .collect();
        work_sites(&a, &line, &positions, &found, &questionable, &run)?;
    }
    if !a.isoclearance.is_empty() {
        let Some(ground) = terrain.as_ref() else {
            return Err("isoclearance lines need the ground: no ground points".into());
        };
        let iso = ohl_clearance::isoclearance::IsoParams {
            interval: a.iso_interval,
            max_level: a.iso_max,
            spacing: a.iso_spacing,
            coarse: a.iso_coarse,
        };
        let corridor = ohl_lidar::Corridor::along_spans(&line, a.corridor);
        let bounds = corridor
            .bounds()
            .ok_or("isoclearance lines: no span to draw them along")?;
        let t = Instant::now();
        let lines = ohl_clearance::isoclearance::isoclearance(
            &positions,
            ground,
            bounds,
            &|x, y| corridor.contains(x, y),
            &iso,
            &budget,
        )?;
        println!(
            "isoclearance: {} lines every {} m up to {} m, {} of {} coarse cells refined to {} m, {} clearances ({:.1?}){}",
            lines.contours.len(),
            iso.interval,
            iso.max_level,
            lines.refined_cells,
            lines.coarse_cells,
            iso.spacing,
            lines.nodes,
            t.elapsed(),
            lines.lowest.map_or(String::new(), |(c, _)| format!(
                "; lowest clearance {c:.2} m"
            ))
        );
        for path in &a.isoclearance {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let text = match ext.as_str() {
                "geojson" | "json" => {
                    ohl_clearance::isoclearance::to_geojson(&lines.contours, &line.name, &line.crs)
                }
                "csv" => ohl_clearance::isoclearance::to_csv(&lines.contours),
                "dxf" => {
                    let l: Vec<(f64, Vec<[f64; 3]>)> = lines
                        .contours
                        .iter()
                        .map(|c| (c.level, c.points.clone()))
                        .collect();
                    ohl_drawing::dxf::write(&ohl_drawing::isoclearance_model(
                        &l,
                        iso.max_level,
                        2000.0,
                    ))
                }
                _ => {
                    return Err(format!(
                        "{}: write the isoclearance lines as .geojson, .dxf or .csv",
                        path.display()
                    ));
                }
            };
            write(path, &text)?;
        }
    }
    let found = results
        .iter()
        .filter(|r| r.encroaching + r.fall_in > 0)
        .count();
    Ok(Verdict::of(found, left_out))
}

/// Runs `ohl lidar fit-wires`.
pub fn fit_wires(a: FitArgs) -> Result<(), String> {
    let (mut line, library) = load(&a.model)?;
    say_rigid(&line);
    match &a.weather {
        Some(w) => {
            let all = WeatherCases::load(w)?.cases;
            crate::reference_run::give_weather(&mut line, &all);
            // Compared with the structures as deflected in the reference
            // case by default (--structure-reference ignore: as drawn).
            crate::reference_run::checked(&mut line, &all);
        }
        None => crate::reference_run::checked(&mut line, &[]),
    }
    let (source, scheme) = source(&a.points)?;
    let classes = classes_of(&scheme, &a.role, &["conductor", "shield_wire"])?;
    let case = WeatherCase::still(
        "model",
        ohl_core::units::Temperature::from_celsius(a.temperature),
    );
    let mut rows = String::from(
        "section,span,from_structure,to_structure,points,dropped,rms_m,catenary_m,sag_m,model_sag_m,sag_difference_m,mid_difference_m,low_x,low_y,low_z,low_difference_m,temperature_c\n",
    );
    let shapes = solve(&line, &library, &case, &mut rows);
    let wires = wires_of(&line, &shapes, &[]);
    let params = FitParams {
        lateral: a.lateral,
        vertical: a.vertical,
        ..FitParams::default()
    };
    let mut collector = WireCollector::new(wires, &classes, params.clone());
    let started = Instant::now();
    let corridor = ohl_lidar::Corridor::along_spans(&line, a.lateral + 2.0);
    let stats = source.visit(
        Some(&corridor),
        Some(&classes),
        &reading_budget(),
        &mut |x, y, z, c| collector.visit(x, y, z, c),
    )?;
    println!(
        "points: {} — {} of classes {classes:?} near the spans ({:.1?})",
        source.describe(),
        stats.points_visited,
        started.elapsed()
    );
    if let Some(n) = source.missing() {
        println!("  {n}");
        not_checked_row(&mut rows, &n);
    }
    // Exit clause per span: ~10 iterations usual.
    let fits = collector.fit(&Budget::new().max_iterations(500));
    println!(
        "  {:<18} {:>6} {:>7} {:>9} {:>9} {:>9} {:>9} {:>8}",
        "span", "points", "rms m", "sag m", "model m", "Δsag m", "Δmid m", "°C"
    );
    let (mut fitted, mut temps) = (0, Vec::new());
    // C3's question 24: the wires as their routes' library sets read them.
    let read = ohl_construction::pick::wires_of(&line);
    for (w, f) in collector.wires().iter().zip(&fits) {
        let Some(f) = f else { continue };
        let f = match f {
            Ok(f) => f,
            Err(e) => {
                println!("  {:<18} {e}", wire_name(w));
                not_checked_row(&mut rows, &format!("{}: {e}", wire_name(w)));
                continue;
            }
        };
        fitted += 1;
        let temperature = if a.no_temperature {
            None
        } else {
            let section = line
                .sections
                .iter()
                .find(|s| s.id == w.section)
                .ok_or("section not found")?;
            let wire = &read[section.id.as_str()];
            let cable = library
                .get(wire)
                .ok_or_else(|| format!("wire type {wire} not in the library"))?;
            // Exit clause: about 6 section solves are usual.
            let budget = Budget::new().max_iterations(60);
            ohl_clearance::wirefit::estimate_temperature(
                &line,
                section,
                cable,
                w.span,
                f.sag,
                (a.min_temperature, a.max_temperature),
                &budget,
            )
            .unwrap_or_else(|e| {
                let wire = wire_name(w);
                println!("  note: {wire}: no temperature at the survey: {e}");
                None
            })
        };
        temps.extend(temperature);
        println!(
            "  {:<18} {:>6} {:>7.3} {:>9.3} {:>9.3} {:>9.3} {:>9.3} {:>8}",
            wire_name(w),
            f.fit.points,
            f.fit.rms,
            f.sag,
            f.model_sag,
            f.sag - f.model_sag,
            f.mid_difference,
            temperature.map_or("-".into(), |t| format!("{t:.1}"))
        );
        // The span's structures (2026-12-02).
        let [from, to] = line.span_structures(&w.section, w.span);
        let _ = writeln!(
            rows,
            "{},{},{},{},{},{},{:.4},{:.2},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{}",
            csv_field(&w.section),
            w.span,
            csv_field(&from),
            csv_field(&to),
            f.fit.points,
            f.fit.dropped,
            f.fit.rms,
            f.fit.curve.c,
            f.sag,
            f.model_sag,
            f.sag - f.model_sag,
            f.mid_difference,
            f.low_point[0],
            f.low_point[1],
            f.low_point[2],
            f.low_difference,
            temperature.map_or(String::new(), |t| format!("{t:.2}")),
        );
    }
    println!(
        "fitted {fitted} of {} spans{}{}",
        fits.len(),
        // (Their spans are not among them.)
        match line.sections.len() - shapes.len() {
            0 => String::new(),
            n => format!("; NOT ALL CHECKED: {n} section(s) not solved, their spans not counted"),
        },
        if temps.is_empty() {
            String::new()
        } else {
            format!(
                "; temperature at the survey: mean {:.1} °C over {} spans",
                temps.iter().sum::<f64>() / temps.len() as f64,
                temps.len()
            )
        }
    );
    if let Some(path) = &a.csv {
        write(path, &rows)?;
    }
    Ok(())
}
