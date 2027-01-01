// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl report`: the reports of a line as documents ([`ohl_reports`]) —
//! the line summary, the criteria report, the structure heights, the
//! clearance reports, the wind and weight spans, the departure angles and
//! the blowout, the structure loads, the usage, the alignment points, the material per
//! structure and the wire data, as a printable HTML page, their main table as CSV,
//! and their points and lines as KML and shapefiles. Reads the line and
//! solves the one weather case of the spans' points as `ohl line` does;
//! the clearance report runs the check as `ohl zones` does, the wire
//! clearance report as `ohl line --rules` does, the internal clearance
//! report as `ohl internal` does.

use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use ohl_reports::criteria::CriteriaFile;
use ohl_reports::summary::{CaseShapes, SummaryOptions};
use ohl_reports::{Ground, Run, gis};

use crate::analysis_run::{ModelArgs, load_with_structures};

/// Which report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Kind {
    /// The line summary: statistics, structures, the spans' attachment,
    /// mid and low points in one weather case with the ground under
    /// them, the sections with their sagging data and wire lengths, the
    /// circuits.
    Summary,
    /// The criteria: weather cases, final conditions, rule files, load
    /// cases, settings.
    Criteria,
    /// The structure heights and the wires' heights above the ground,
    /// flagged above --height-limit (else the rule files' `[aviation]`).
    Heights,
    /// The clearance report: the findings of a vertical or radial
    /// clearance check (`ohl zones`, --rules) with a cross-section drawn
    /// at each.
    Clearances,
    /// The wire clearance report: the findings of the wire clearance
    /// check (`ohl line --rules`: between the wires, to other lines
    /// (--other-line), the ground and points) with a cross-section drawn
    /// at each.
    Wires,
    /// The internal clearance report: the rows of the internal clearance
    /// check (`ohl internal`, --rules with `[[internal_rule]]`) with a
    /// view to scale at the worst.
    Internal,
    /// The galloping report: the ellipses of the wires of each span and the
    /// clearance between them (`ohl clearance galloping`, --params) in the
    /// weather cases the parameters name, with a cross-section drawn where
    /// two are nearest.
    Galloping,
    /// The temperature limited by the clearances: per section the highest
    /// temperature that keeps every ground and point rule (`ohl thermal
    /// clearance-limit`, --rules), the clearance that fails just above it
    /// with a cross-section, the ampacity at it (--ambient).
    ThermalLimit,
    /// The wind and weight spans: at each wire point the back, the ahead
    /// and the whole in each weather case (--case) and condition of the
    /// wires (--condition).
    Spans,
    /// The departure angles of the wires back and ahead of each wire
    /// point, and the largest blowout of each span to either side of the
    /// alignment, in each weather case (--case), the wind from both sides.
    Departure,
    /// The loads on the structures (`ohl line --load-cases`), per structure
    /// and load case with a drawing of the forces: factored and not, the set
    /// or combination of the routes' parameters named.
    StructureLoads,
    /// The usage of the wires, the strings and the structures, the
    /// governing row of each: runs the checks of `ohl tensions` and `ohl
    /// strings` (--rules) and of the structures (--load-cases); what
    /// cannot be run is said first, NOT CHECKED.
    Usage,
    /// The alignment points: station, coordinates, line angle, lengths
    /// between, the structure there.
    Alignments,
    /// The material per structure: the bill of parts (`ohl parts`,
    /// --parts) structure by structure and added up.
    Material,
    /// The wire data: every field of the wire types used, their source,
    /// their stress-strain polynomials with the curves.
    WireData,
}

impl Kind {
    /// Its name on the command line.
    fn name(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Criteria => "criteria",
            Self::Heights => "heights",
            Self::Clearances => "clearances",
            Self::Wires => "wires",
            Self::Internal => "internal",
            Self::Galloping => "galloping",
            Self::ThermalLimit => "thermal-limit",
            Self::Spans => "spans",
            Self::Departure => "departure",
            Self::StructureLoads => "structure-loads",
            Self::Usage => "usage",
            Self::Alignments => "alignments",
            Self::Material => "material",
            Self::WireData => "wire-data",
        }
    }
}

/// A condition of the wires (`--condition`).
fn parse_condition(text: &str) -> Result<ohl_loads::WireCondition, String> {
    ohl_loads::WireCondition::parse(&text.trim().replace('-', "_")).ok_or_else(|| {
        let all: Vec<&str> = ohl_loads::WireCondition::ALL
            .iter()
            .map(|c| c.as_str())
            .collect();
        format!("condition \"{text}\": {}", all.join(", "))
    })
}

/// `ohl report`.
#[derive(Args, Clone)]
pub struct ReportArgs {
    /// The report: summary, criteria, heights, clearances, wires,
    /// internal, galloping, thermal-limit, spans, departure, structure-loads,
    /// usage, alignments, material or wire-data.
    #[arg(value_enum)]
    pub kind: Kind,
    #[command(flatten)]
    pub model: ModelArgs,
    /// Weather case file (.ohlwc): the cases (summary: of the spans'
    /// points; criteria: listed; clearances: as `ohl zones --weather`).
    #[arg(long)]
    pub weather: Option<PathBuf>,
    /// Summary: the weather case of the spans' points, by name (default:
    /// the first of --weather). Heights: the case of the wires (default:
    /// the coldest of --weather without wind and ice). Clearances: the
    /// case checked (`*` `?`; default every case of the rules). Galloping,
    /// spans, departure, usage: the cases taken (`*` `?`; default every case).
    /// Thermal limit: the case whose temperature is varied (default: still
    /// air without ice).
    /// Structure loads: the load cases taken, by name (`*` `?`; default
    /// every one).
    #[arg(long)]
    pub case: Option<String>,
    /// Wires: another line's file (.ohl.json) or project (.ohl, solved with
    /// its own libraries; repeatable), its wires the targets of the rules to
    /// other lines (as `ohl line --other-line`).
    #[arg(long)]
    pub other_line: Vec<PathBuf>,
    /// Spans, departure: the condition of the wires: initial, creep, load
    /// or max_sag (repeatable; default: spans as strung (initial),
    /// departure each section's own calculation).
    #[arg(long, value_parser = parse_condition)]
    pub condition: Vec<ohl_loads::WireCondition>,
    /// Alignments: an alignment, by id or name (repeatable; default every
    /// one).
    #[arg(long)]
    pub alignment: Vec<String>,
    /// clearances, wires, internal, galloping, summary, spans, departure, structure-loads, usage: take the structures' local
    /// conditions, their factors on the wind and the ice of their spans, as
    /// **Use local conditions** in OHL-Design (also taken when the rule
    /// file says `local = true` under `[check]`).
    #[arg(long)]
    pub local: bool,
    /// Galloping: the galloping parameters (.ohlg; default: the one .ohlg
    /// file next to the line).
    #[arg(long)]
    pub params: Option<PathBuf>,
    /// Thermal limit: the ambient cases (.ohlta) of the ampacities at the
    /// limits (none: no ampacities).
    #[arg(long)]
    pub ambient: Option<PathBuf>,
    /// Thermal limit: an ambient case, by name (repeatable; default: all).
    #[arg(long, requires = "ambient")]
    pub ambient_case: Vec<String>,
    /// Thermal limit: ieee738 (default), cigre601 or cigre207.
    #[arg(long)]
    pub method: Option<String>,
    /// Thermal limit: the lowest conductor temperature tried, °C (default
    /// 0).
    #[arg(long, allow_hyphen_values = true)]
    pub min_temp: Option<f64>,
    /// Thermal limit: the highest conductor temperature tried, °C (default
    /// 150).
    #[arg(long)]
    pub max_temp: Option<f64>,
    /// Material: the parts library, a .ohlparts file or a folder of them
    /// (default: the project's own, else the .ohlparts files next to the
    /// line).
    #[arg(long)]
    pub parts: Option<PathBuf>,
    /// Structure loads, material: each structure on a printed page of its
    /// own.
    #[arg(long)]
    pub page_each: bool,
    /// Clearances: the measure checked when the rule file has both:
    /// vertical or radial.
    #[arg(long)]
    pub measure: Option<String>,
    /// Clearances: the point cloud (as `ohl zones --cloud`; default: the
    /// project's own). Wires, thermal limit: the same (default: none).
    #[arg(long)]
    pub cloud: Option<String>,
    /// Clearances, wires, thermal limit: read no point cloud (the ground
    /// only).
    #[arg(long, conflicts_with = "cloud")]
    pub no_cloud: bool,
    /// A section of the summary, the spans, the departure angles, the
    /// structure loads and the material (its structures) or the wire data, by id (repeatable; with --circuit: every
    /// section either takes; none: every section).
    #[arg(long)]
    pub section: Vec<String>,
    /// The sections of a circuit, by name (repeatable).
    #[arg(long)]
    pub circuit: Vec<String>,
    /// Survey points (CSV / XYZ) for the ground of the summary, the
    /// heights and the clearances (default for a project: its surface of
    /// the checks, else its active surface; none: no ground), of the wires
    /// and the thermal limit (default: the ground of --cloud, else none).
    #[arg(long)]
    pub terrain: Option<PathBuf>,
    /// Summary, heights, clearances: a terrain surface stored in the
    /// project, by name, as the ground. Refused by the wires and the
    /// thermal limit, whose ground is that of --terrain or --cloud.
    #[arg(long, conflicts_with = "terrain")]
    pub surface: Option<String>,
    /// Clearances: the ground from the ground classes of the point cloud
    /// even when the project keeps terrain surfaces (as `ohl zones
    /// --lidar-ground`).
    #[arg(long, conflicts_with_all = ["terrain", "surface", "no_cloud"])]
    pub lidar_ground: bool,
    /// Summary: leave out the sagging data (one Sagging panel table per
    /// section).
    #[arg(long)]
    pub no_sagging: bool,
    /// Summary: leave out the wire lengths (one still-air solve per
    /// section).
    #[arg(long)]
    pub no_wire_lengths: bool,
    /// Heights: the limit above the ground, m, above which a structure or
    /// a wire is flagged (aviation marking; overrides the rule files'
    /// `[aviation]` limit; none at all: not checked, said).
    #[arg(long)]
    pub height_limit: Option<f64>,
    /// Criteria: a rule file (.ohlr; repeatable; default: every .ohlr
    /// file next to the line or project file); heights: the rule files
    /// whose `[aviation]` limit is taken (the lowest; the same default);
    /// departure: the rule files whose `[[departure_limit]]` limits the
    /// angles are compared with (the same default); usage: the file with
    /// the tension rules and the one with the string rules (the same
    /// default).
    /// Clearances: the one rule
    /// file checked (as `ohl zones --rules`; for a project also one of
    /// its own by name).
    #[arg(long)]
    pub rules: Vec<PathBuf>,
    /// Criteria, structure loads, usage: the load case file (.ohllc; default: the one .ohllc file
    /// next to the line, if there is one).
    #[arg(long)]
    pub load_cases: Option<PathBuf>,
    /// Another report into the same printable page (--html), after the
    /// first one, with the same options (repeatable; the page then starts
    /// with its contents).
    #[arg(long, value_enum, requires = "html", conflicts_with_all = ["csv", "kml", "shapefile"])]
    pub also: Vec<Kind>,
    /// Leave a column out of the tables of the page and the CSV files, by
    /// its name as in the table (repeatable; the first column always
    /// stays; the page says it).
    #[arg(long)]
    pub without: Vec<String>,
    /// Write the report as a printable HTML page here.
    #[arg(long)]
    pub html: Option<PathBuf>,
    /// The notes on its first page: a file (.ohlnotes; default: the
    /// project's own, for a line file the one beside it, `LINE.ohlnotes`).
    #[arg(long, requires = "html")]
    pub notes: Option<PathBuf>,
    /// The page without the project's notes.
    #[arg(long, conflicts_with = "notes")]
    pub no_notes: bool,
    /// Write its main table as CSV here (summary: the spans, else the
    /// sections; heights: the structures). Galloping, spans, departure, structure loads, usage, material, wire-data: the
    /// report's other tables beside it, as `F-<table>.csv`.
    #[arg(long)]
    pub csv: Option<PathBuf>,
    /// Write its points and lines as KML here (WGS84, from the line's
    /// coordinate system).
    #[arg(long)]
    pub kml: Option<PathBuf>,
    /// Write its points and lines as zipped shapefiles here (the line's
    /// coordinates).
    #[arg(long)]
    pub shapefile: Option<PathBuf>,
    /// Threads (sections side by side; default: half the computer's).
    #[arg(long)]
    pub threads: Option<usize>,
}

/// Prints the sections `failed` whose wires are not in the report because
/// they did not solve in `case`, each with why.
fn say_not_solved(failed: &[(String, String)], case: &str) {
    for (id, why) in failed {
        println!(
            "{}: section {id} not solved in {case}, its wires are not in the report: {why}",
            ohl_clearance::not_checked::MARK
        );
    }
}

/// Writes `bytes` to `path`, said.
fn write(path: &Option<PathBuf>, bytes: &[u8]) -> Result<(), String> {
    if let Some(p) = path {
        std::fs::write(p, bytes).map_err(|e| format!("{}: {e}", p.display()))?;
        println!("wrote {}", p.display());
    }
    Ok(())
}

/// Writes what `write` writes, a piece at a time, to `path`, said.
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
    println!("wrote {}", path.display());
    Ok(())
}

/// The files next to `file` ending in `.ext`, sorted.
fn next_to(file: &Path, ext: &str) -> Vec<PathBuf> {
    let dir = ohl_core::files::dir_of(file);
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|r| {
            r.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ext))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// The ground: survey points, a surface named, or the project's own
/// ([`crate::ground::stored`]; one it took by itself said); none.
fn ground(a: &ReportArgs) -> Result<Option<(ohl_terrain::Terrain, String)>, String> {
    if let Some(p) = &a.terrain {
        let t = ohl_terrain::Terrain::load(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let name = p
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        return Ok(Some((t, format!("survey file {name}"))));
    }
    let project = a.model.file.extension().and_then(|e| e.to_str()) == Some("ohl");
    if !project {
        if a.surface.is_some() {
            return Err("--surface: a project file holds the surfaces".into());
        }
        return Ok(None);
    }
    let session = crate::project::open_read_only(&a.model.file)?;
    let ground = crate::ground::stored_ground(&session, a.surface.as_deref())?;
    let Some((terrain, mut from)) = ground else {
        return Ok(None);
    };
    // Files of an import gone on without: said with the ground.
    let stored = crate::ground::stored(&session, a.surface.as_deref())?;
    if stored.as_ref().is_some_and(|g| g.by_itself()) {
        println!("ground: {from}");
    }
    let on: Vec<&str> = stored.iter().map(|g| g.name.as_str()).collect();
    for words in crate::zones_run::missing_points(&a.model.file, &session, &on)? {
        from.push_str(" — ");
        from.push_str(&ohl_pointcloud::importing::as_note(&words));
    }
    Ok(Some((terrain, from)))
}

/// What a report on the ground says where none is chosen ([`ground`]).
fn no_ground(a: &ReportArgs) -> Result<Option<String>, String> {
    if !ohl_core::files::is_project_file(&a.model.file) {
        return Ok(None);
    }
    let session = crate::project::open_read_only(&a.model.file)?;
    Ok(crate::ground::none_chosen(&session, false))
}

/// The options that only some reports take: whether each is given, and the
/// reports that take it.
fn taken_by(a: &ReportArgs) -> Vec<(&'static str, bool, &'static [Kind])> {
    use Kind::{
        Alignments, Clearances, Criteria, Departure, Galloping, Heights, Internal, Material, Spans,
        StructureLoads, Summary, ThermalLimit, Usage, WireData, Wires,
    };
    // (Those that solve wires.)
    const SOLVED: &[Kind] = &[
        Summary,
        Heights,
        Clearances,
        Wires,
        Internal,
        Galloping,
        ThermalLimit,
        Spans,
        Departure,
        StructureLoads,
        Usage,
    ];
    const THERMAL: &[Kind] = &[ThermalLimit];
    let sections: &[Kind] = &[
        Summary,
        Spans,
        Departure,
        StructureLoads,
        Material,
        WireData,
    ];
    vec![
        (
            "--weather",
            a.weather.is_some(),
            &[
                Summary,
                Criteria,
                Heights,
                Clearances,
                Wires,
                Internal,
                Galloping,
                ThermalLimit,
                Spans,
                Departure,
                StructureLoads,
                Usage,
            ],
        ),
        ("--case", a.case.is_some(), SOLVED),
        (
            "--structures-as",
            a.model.structures_as.is_some(),
            &[
                Summary,
                Criteria,
                Heights,
                Wires,
                Internal,
                Galloping,
                Spans,
                Departure,
                StructureLoads,
                Usage,
            ],
        ),
        (
            "--structure-reference ignore",
            !a.model.structure_reference,
            SOLVED,
        ),
        ("--other-line", !a.other_line.is_empty(), &[Wires]),
        ("--condition", !a.condition.is_empty(), &[Spans, Departure]),
        ("--alignment", !a.alignment.is_empty(), &[Alignments]),
        (
            "--local",
            a.local,
            &[
                Summary,
                Clearances,
                Wires,
                Internal,
                Galloping,
                Spans,
                Departure,
                StructureLoads,
                Usage,
            ],
        ),
        ("--params", a.params.is_some(), &[Galloping]),
        ("--ambient", a.ambient.is_some(), THERMAL),
        ("--method", a.method.is_some(), THERMAL),
        ("--min-temp", a.min_temp.is_some(), THERMAL),
        ("--max-temp", a.max_temp.is_some(), THERMAL),
        ("--parts", a.parts.is_some(), &[Material]),
        ("--page-each", a.page_each, &[StructureLoads, Material]),
        ("--measure", a.measure.is_some(), &[Clearances]),
        (
            "--cloud",
            a.cloud.is_some(),
            &[Clearances, Wires, ThermalLimit],
        ),
        ("--no-cloud", a.no_cloud, &[Clearances, Wires, ThermalLimit]),
        ("--section", !a.section.is_empty(), sections),
        (
            "--circuit",
            !a.circuit.is_empty(),
            &[
                Summary,
                Clearances,
                Spans,
                Departure,
                StructureLoads,
                Material,
                WireData,
            ],
        ),
        (
            "--terrain",
            a.terrain.is_some(),
            &[Summary, Heights, Clearances, Wires, ThermalLimit],
        ),
        (
            "--surface",
            a.surface.is_some(),
            &[Summary, Heights, Clearances],
        ),
        ("--lidar-ground", a.lidar_ground, &[Clearances]),
        ("--no-sagging", a.no_sagging, &[Summary]),
        ("--no-wire-lengths", a.no_wire_lengths, &[Summary]),
        ("--height-limit", a.height_limit.is_some(), &[Heights]),
        (
            "--rules",
            !a.rules.is_empty(),
            &[
                Criteria,
                Heights,
                Clearances,
                Wires,
                Internal,
                ThermalLimit,
                Departure,
                Usage,
            ],
        ),
        (
            "--load-cases",
            a.load_cases.is_some(),
            &[Criteria, StructureLoads, Usage],
        ),
        (
            "--threads",
            a.threads.is_some(),
            &[Summary, Heights, Spans, Departure],
        ),
    ]
}

/// Refuses an option given that none of the reports asked takes (until
/// 2026-12-26 it was left out unsaid); one that only some of them take is
/// said for the others.
fn refuse_unused(a: &ReportArgs) -> Result<(), String> {
    let mut asked = vec![a.kind];
    for k in &a.also {
        if !asked.contains(k) {
            asked.push(*k);
        }
    }
    let names = |of: &[Kind]| of.iter().map(|k| k.name()).collect::<Vec<_>>().join(", ");
    for (option, given, by) in taken_by(a) {
        if !given {
            continue;
        }
        let without: Vec<Kind> = (asked.iter().copied())
            .filter(|k| !by.contains(k))
            .collect();
        if without.len() == asked.len() {
            return Err(format!(
                "{}: {option} is not taken (the reports that take it: {})",
                names(&asked),
                names(by)
            ));
        }
        if !without.is_empty() {
            println!("note: {option} is not taken by: {}", names(&without));
        }
    }
    Ok(())
}

/// The one rule file of a report that checks one.
fn one_rule_file(a: &ReportArgs) -> Result<&PathBuf, String> {
    match a.rules.as_slice() {
        [one] => Ok(one),
        _ => Err(format!(
            "{}: --rules: the one rule file checked",
            a.kind.name()
        )),
    }
}

/// `ohl report`.
pub fn run(a: &ReportArgs) -> Result<(), String> {
    refuse_unused(a)?;
    let mut all = vec![one(a)?];
    for &kind in &a.also {
        let mut b = a.clone();
        b.kind = kind;
        b.no_notes = true;
        b.notes = None;
        all.push(one(&b).map_err(|e| format!("{}: {e}", kind.name()))?);
    }
    leave_out(&a.without, &mut all)?;
    let first = all.remove(0);
    if all.is_empty() {
        return written(a, first);
    }
    // One document of several: each report made as it is alone.
    let (title, date, notes) = (first.title, first.document.date.clone(), first.notes);
    let all = std::iter::once(first.document)
        .chain(all.into_iter().map(|r| r.document))
        .collect();
    let document = ohl_reports::Document::several(&title, &date, all);
    println!("result of all: {}", document.judgement().words());
    write(&a.html, document.html_with_notes(&notes).as_bytes())
}

/// Leaves the columns `names` (--without) out of the reports made: each has
/// to be one of theirs.
fn leave_out(names: &[String], all: &mut [One]) -> Result<(), String> {
    let set: std::collections::BTreeSet<String> = names.iter().cloned().collect();
    if set.is_empty() {
        return Ok(());
    }
    let mut known: Vec<&str> = Vec::new();
    for r in all.iter() {
        for n in r.document.columns() {
            if !known.contains(&n) {
                known.push(n);
            }
        }
    }
    if let Some(n) = set.iter().find(|n| !known.contains(&n.as_str())) {
        return Err(format!(
            "--without \"{n}\": no such column (the first of a table always stays); there are: {}",
            known.join("; ")
        ));
    }
    for r in all {
        r.document.leave_out(&set);
        if let Some(t) = &mut r.table {
            *t = t.without(&set);
        }
        for (_, t) in &mut r.others {
            *t = t.without(&set);
        }
    }
    Ok(())
}

/// A report made, not yet written.
struct One {
    title: String,
    crs: String,
    document: ohl_reports::Document,
    layers: Option<gis::Layers>,
    /// Its main table.
    table: Option<ohl_reports::Table>,
    /// Its other tables, by name.
    others: Vec<(String, ohl_reports::Sheet)>,
    /// The project's notes for its first page.
    notes: String,
}

/// Makes the report asked.
fn one(a: &ReportArgs) -> Result<One, String> {
    let mut l = load_with_structures(&a.model)?;
    // (The clearance check reads its weather cases itself, as `ohl
    // zones`: for a project also one of its own by name.)
    let cases = match a.weather.as_ref().filter(|_| a.kind != Kind::Clearances) {
        Some(w) => {
            let set = ohl_weather::WeatherCases::load(w)?;
            crate::reference_run::give_weather(&mut l.line, &set.cases);
            set.cases
        }
        None => Vec::new(),
    };
    let (line, library) = (&l.line, &l.library);
    let fallback = a
        .model
        .file
        .file_name()
        .map_or("line".into(), |n| n.to_string_lossy().into_owned());
    let title = ohl_reports::title_of(line, &fallback);
    let date = ohl_drawing::today();
    let notes = notes(a, l.libraries())?;
    let started = std::time::Instant::now();
    if matches!(
        a.kind,
        Kind::Galloping
            | Kind::ThermalLimit
            | Kind::Spans
            | Kind::Departure
            | Kind::StructureLoads
            | Kind::Usage
            | Kind::Alignments
            | Kind::Material
            | Kind::WireData
    ) {
        let crs = line.crs.clone();
        let made = made(a, l, &cases, &title, &date)?;
        println!("{}: {}", a.kind.name(), made.verdict);
        for n in &made.not_safe {
            println!("note: {n}");
        }
        println!("made in {:.1?}", started.elapsed());
        println!("result: {}", made.document.judgement().words());
        return Ok(One {
            title,
            crs,
            table: Some(made.table),
            others: (made.others.into_iter())
                .map(|(name, t)| (name.replace(' ', "-"), t))
                .collect(),
            document: made.document,
            layers: made.layers,
            notes,
        });
    }
    let (document, layers, csv) = match a.kind {
        Kind::Galloping
        | Kind::ThermalLimit
        | Kind::Spans
        | Kind::Departure
        | Kind::StructureLoads
        | Kind::Usage
        | Kind::Alignments
        | Kind::Material
        | Kind::WireData => {
            unreachable!("made above")
        }
        Kind::Clearances => {
            let c = crate::zones_run::run_full(&zones_args(a)?)?;
            let classes: Vec<(u8, String)> = c
                .scheme
                .classes
                .iter()
                .map(|d| (d.code, d.name.clone()))
                .collect();
            let source = format!("ohl zones --rules {}", a.rules[0].display());
            let inp = ohl_reports::clearances::Inputs {
                line: &c.line,
                result: &c.result,
                measure: c.measure,
                classes: &classes,
                source: &source,
            };
            let rows = ohl_reports::clearances::rows(&inp);
            println!(
                "clearances: {}; cross-sections made in {:.1?}",
                ohl_reports::clearances::verdict(&inp),
                c.result.cutting
            );
            (
                ohl_reports::clearances::document(&inp, &title, &date),
                Some(gis::clearance_layers(&rows).into()),
                Some(ohl_reports::clearances::table(&rows)),
            )
        }
        Kind::Wires => {
            let rules = one_rule_file(a)?;
            let chosen: Vec<ohl_weather::WeatherCase> = match &a.case {
                Some(name) => cases
                    .iter()
                    .filter(|c| ohl_weather::name_matches(name, &c.name))
                    .cloned()
                    .collect(),
                None => cases.clone(),
            };
            if chosen.is_empty() {
                return Err("--weather (and --case): no weather case to check".into());
            }
            let given = crate::project::GivenLibraries {
                cables: a.model.library.as_deref(),
                structures: a.model.structures.as_deref(),
                insulators: a.model.insulators.as_deref(),
                sections: None,
            };
            let libs = crate::project::Libraries::resolve(&a.model.file, given)?;
            let mut p = crate::clearance_run::prepare(
                line,
                &crate::clearance_run::Options {
                    terrain: a.terrain.as_deref(),
                    lidar: None,
                    pointcloud: a.cloud.as_deref().filter(|_| !a.no_cloud),
                    lidar_classes: None,
                    ground_role: "ground",
                    corridor: 60.0,
                    corridor_option: None,
                    max_edge: 50.0,
                    thin: None,
                    rules: Some(rules),
                    clearance: None,
                    cases: &chosen,
                    wires: &ohl_clearance::WiresChecked::of(line, &Default::default(), None),
                    other_lines: &a.other_line,
                    structures: &libs.structures,
                    insulators: &libs.insulators,
                    given,
                    project: (a.model.file.extension().and_then(|e| e.to_str()) == Some("ohl"))
                        .then_some(a.model.file.as_path()),
                    scope: None,
                    whole_ground: false,
                    held_ground: None,
                    held: ohl_io::rule_points::STRETCH,
                    time_limit: None,
                },
            )?;
            p.see_cases(&cases);
            let (checked, _, mut local) = p.take_local(line, library, &chosen, a.local);
            let line = &checked;
            local.extend(ohl_clearance::solve_notes::of(
                line,
                Some(library),
                [],
                ohl_clearance::solve_notes::Check {
                    every_set: true,
                    ..ohl_clearance::solve_notes::Check::below(
                        &ohl_clearance::calculation::of_rules(p.rules()),
                    )
                },
            ));
            let mut c = crate::clearance_run::check_cases(line, library, &chosen, &mut p)?;
            for n in &local {
                println!("note: {n}");
            }
            c.notes.splice(0..0, local);
            let source = format!("ohl line --rules {}", rules.display());
            let classes: Vec<(u8, String)> = p
                .scheme()
                .classes
                .iter()
                .map(|d| (d.code, d.name.clone()))
                .collect();
            let inp = ohl_reports::wire_clearances::Inputs {
                line,
                findings: &c.findings,
                rules: &c.rules,
                notes: &c.notes,
                not_all_checked: &c.not_checked.notes(),
                classes: &classes,
                cases: &c.cases,
                source: &source,
            };
            let rows = ohl_reports::wire_clearances::rows(&inp);
            println!(
                "wire clearances: {}; cross-sections made in {:.1?}",
                ohl_reports::wire_clearances::verdict(&inp),
                c.cutting
            );
            for n in c.not_checked.notes() {
                println!("  {n}");
            }
            (
                ohl_reports::wire_clearances::document(&inp, &title, &date),
                Some(gis::wire_clearance_layers(&rows).into()),
                Some(ohl_reports::wire_clearances::table(&rows)),
            )
        }
        Kind::Internal => {
            let rules = one_rule_file(a)?;
            let weather = a
                .weather
                .clone()
                .ok_or("--weather: the weather cases of the internal rules")?;
            let c = crate::internal_run::check(&crate::internal_run::InternalArgs {
                model: a.model.clone(),
                cases: crate::analysis_run::CaseArgs {
                    weather,
                    case: a.case.clone().into_iter().collect(),
                    tag: Vec::new(),
                    local: a.local,
                },
                rules: rules.clone(),
                sections: None,
                csv: None,
                time_limit: 600,
            })?;
            let source = format!("ohl internal --rules {}", rules.display());
            let inp = ohl_reports::internal::Inputs {
                line: &c.line,
                report: &c.report,
                rules: &c.rules,
                views: &c.views,
                source: &source,
            };
            let drawings = ohl_reports::internal::drawings(&inp);
            println!(
                "internal clearances: {}",
                ohl_reports::internal::verdict(&inp)
            );
            (
                ohl_reports::internal::document(&inp, &title, &date),
                Some(gis::internal_layers(&inp).into()),
                Some(ohl_reports::internal::table(&inp, &drawings)),
            )
        }
        Kind::Criteria => {
            let rules = if a.rules.is_empty() {
                next_to(&a.model.file, "ohlr")
            } else {
                a.rules.clone()
            };
            let files: Vec<CriteriaFile> = rules
                .into_iter()
                .map(|path| CriteriaFile {
                    label: "Rule file".into(),
                    path,
                })
                .collect();
            let load_cases = a.load_cases.clone().or_else(|| {
                let v = next_to(&a.model.file, "ohllc");
                (v.len() == 1).then(|| v[0].clone())
            });
            let source = a
                .weather
                .as_ref()
                .map_or("no weather case file given".into(), |w| {
                    w.display().to_string()
                });
            let inputs = ohl_reports::criteria::Inputs {
                line,
                weather: &cases,
                weather_source: &source,
                rule_files: &files,
                load_cases: load_cases.as_deref(),
            };
            let d = ohl_reports::criteria::document(&inputs, &title, &date);
            println!(
                "criteria: {} weather cases, {} rule files, load cases {}",
                cases.len(),
                files.len(),
                load_cases
                    .as_ref()
                    .map_or("none".into(), |p| p.display().to_string())
            );
            for n in ohl_reports::criteria::not_safe(&inputs) {
                println!("note: {n}");
            }
            (d, None, None)
        }
        Kind::Heights => {
            let g = ground(a)?;
            let g = g.as_ref().map(|(t, w)| Ground {
                terrain: t,
                words: w,
            });
            // The limit: --height-limit, else the rule files' [aviation]
            // (the lowest), else none.
            let (limit, source) = match a.height_limit {
                Some(l) => (Some(l), "given with --height-limit".to_owned()),
                None => {
                    let files = aviation_files(a)?;
                    match ohl_reports::heights::aviation_limit(&files) {
                        Some((l, words)) => (Some(l), words),
                        None => (None, String::new()),
                    }
                }
            };
            let mut h = ohl_reports::heights::heights(line, None, g, limit, &source);
            let reading = ohl_loads::route_types::reading_types(line);
            ohl_reports::heights::add_types(&mut h, &reading, &l.types);
            if g.is_none() {
                h.equipment_notes.extend(no_ground(a)?);
            }
            for n in &h.equipment_notes {
                println!("note: {n}");
            }
            // The wires in the case where they hang highest (or --case).
            let wire_case = match &a.case {
                Some(name) => Some(
                    cases
                        .iter()
                        .find(|c| &c.name == name)
                        .ok_or_else(|| format!("--case {name}: not in --weather"))?,
                ),
                None => ohl_reports::heights::highest_wire_case(&cases).map(|k| &cases[k]),
            };
            match (wire_case, g) {
                (Some(c), Some(g)) => {
                    let t = std::time::Instant::now();
                    let (shapes, failed) = crate::solved::sections(line, library, c);
                    ohl_reports::heights::add_wires(
                        &mut h,
                        line,
                        CaseShapes {
                            case: c,
                            shapes: &shapes,
                            failed: &failed,
                        },
                        None,
                        g,
                        a.threads.unwrap_or_else(ohl_construction::default_threads),
                    );
                    println!(
                        "wires in {}: {} spans in {:.1?}",
                        c.name,
                        h.wires.len(),
                        t.elapsed()
                    );
                    say_not_solved(&h.wires_not_solved, &c.name);
                    for n in &h.solve_notes {
                        println!("note: {n}");
                    }
                }
                _ => println!(
                    "the wires' heights need --weather (a case without wind and ice) and the \
                     ground: not in the report"
                ),
            }
            match h.limit {
                Some(limit) => println!(
                    "{} structures, {} above {limit} m ({}); {} spans' wires, {} above",
                    h.rows.len(),
                    h.above(),
                    h.limit_source,
                    h.wires.len(),
                    h.wires_above()
                ),
                None => println!(
                    "{} structures; no --height-limit and no [aviation] limit in the rule \
                     files: not checked",
                    h.rows.len()
                ),
            }
            let csv = ohl_reports::heights::table(&h);
            (
                ohl_reports::heights::document(&h, &title, &date),
                Some(gis::heights_layers(&h).into()),
                Some(csv),
            )
        }
        Kind::Summary => {
            let g = ground(a)?;
            let ids = chosen(a, line)?;
            let case = match (&a.case, cases.first()) {
                (Some(name), _) => Some(
                    cases
                        .iter()
                        .find(|c| &c.name == name)
                        .ok_or_else(|| format!("--case {name}: not in --weather"))?,
                ),
                (None, first) => first,
            };
            let (taken, local) = crate::local::conditions(
                line.clone(),
                ohl_line::local::Purpose::Strength,
                case.map_or(&[], std::slice::from_ref),
                a.local,
                crate::local::TO_TAKE_FLAG,
            );
            let line = &taken;
            let (shapes, failed) = match case {
                Some(c) => {
                    let t = std::time::Instant::now();
                    let (s, failed) = crate::solved::sections(line, library, c);
                    println!(
                        "solved {} of {} sections in {} in {:.1?}",
                        s.len(),
                        line.sections.len(),
                        c.name,
                        t.elapsed()
                    );
                    (s, failed)
                }
                None => {
                    println!("no --weather: the spans' points are not in the summary");
                    Default::default()
                }
            };
            let threads = a
                .threads
                .unwrap_or_else(ohl_construction::default_threads)
                .max(1);
            let mut s = ohl_reports::summary::summary(
                &ohl_reports::summary::Inputs {
                    line,
                    library,
                    sections: &ids,
                    case: case.map(|c| CaseShapes {
                        case: c,
                        shapes: &shapes,
                        failed: &failed,
                    }),
                    ground: g.as_ref().map(|(t, w)| Ground {
                        terrain: t,
                        words: w,
                    }),
                },
                SummaryOptions {
                    sagging: !a.no_sagging,
                    wire_lengths: !a.no_wire_lengths,
                },
                &Run {
                    threads,
                    ..Run::default()
                },
            );
            if let Some(c) = case {
                say_not_solved(&s.not_solved, &c.name);
            }
            s.solve_notes.splice(0..0, local);
            if g.is_none() {
                s.solve_notes.extend(no_ground(a)?);
            }
            let warned = ohl_reports::summary::not_safe(&s);
            let quiet = s.solve_notes.iter().filter(|n| !warned.contains(n));
            // (The sections not solved, its first note, are said above.)
            let said = usize::from(!s.not_solved.is_empty());
            for n in warned.iter().skip(said).chain(quiet) {
                println!("note: {n}");
            }
            println!(
                "summary: {} structures, {} sections, {} spans in the case",
                s.structures.len(),
                s.sections.len(),
                s.spans.len()
            );
            for (what, value) in &s.statistics {
                println!("  {what}: {value}");
            }
            let csv = if case.is_some() {
                ohl_reports::summary::spans_table(&s)
            } else {
                ohl_reports::summary::sections_table(&s)
            };
            (
                ohl_reports::summary::document(&s, &title, &date),
                Some(gis::summary_layers(&s).into()),
                Some(csv),
            )
        }
    };
    println!("made in {:.1?}", started.elapsed());
    // (As the box over the window's results, in words.)
    println!("result: {}", document.judgement().words());
    Ok(One {
        crs: line.crs.clone(),
        title,
        document,
        layers,
        table: csv,
        others: Vec::new(),
        notes,
    })
}

/// The project's notes for the first page: --notes, else the project's
/// own, else those beside the line file. Those kept that do not read are
/// said, the page made without them.
fn notes(a: &ReportArgs, libs: &crate::project::Libraries) -> Result<String, String> {
    use ohl_reports::project_notes::{FILE, KIND, beside, read};
    if a.no_notes || a.html.is_none() {
        return Ok(String::new());
    }
    if let Some(p) = &a.notes {
        if !p.is_file() {
            return Err(format!("--notes {}: no such file", p.display()));
        }
        return read(p);
    }
    let kept = if a.model.file.extension().is_some_and(|e| e == "ohl") {
        libs.kind_folder(KIND).map(|d| d.join(FILE))
    } else {
        Some(beside(&a.model.file))
    };
    Ok(kept
        .map_or(Ok(String::new()), |p| read(&p))
        .unwrap_or_else(|e| {
            eprintln!("warning: the page is without notes: {e}");
            String::new()
        }))
}

/// Writes the files asked of a report.
fn written(a: &ReportArgs, r: One) -> Result<(), String> {
    write(&a.html, r.document.html_with_notes(&r.notes).as_bytes())?;
    if let Some(t) = &r.table {
        write(&a.csv, t.csv().as_bytes())?;
    } else if a.csv.is_some() {
        return Err("--csv: the criteria report has no table to write alone (--html)".into());
    }
    if let Some(path) = &a.csv {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        for (name, t) in &r.others {
            let beside = path.with_file_name(format!("{stem}-{name}.csv"));
            write_with(&beside, |out| t.csv_to(out))?;
        }
    }
    match &r.layers {
        Some(layers) => {
            if let Some(path) = &a.kml {
                let what = format!("{} — {}", r.document.what, r.document.date);
                gis::write_kml(path, &layers.written(), &r.crs, &r.title, &what)?;
                println!("wrote {}", path.display());
            }
            if let Some(path) = &a.shapefile {
                gis::write_shapefiles(path, &layers.written(), &r.crs)?;
                println!("wrote {}", path.display());
            }
        }
        None if a.kml.is_some() || a.shapefile.is_some() => {
            return Err(format!(
                "--kml, --shapefile: the {} report has no points or lines",
                a.kind.name()
            ));
        }
        None => {}
    }
    Ok(())
}

/// The weather cases taken: those of --case, else every one.
fn taken(
    a: &ReportArgs,
    cases: &[ohl_weather::WeatherCase],
) -> Result<Vec<ohl_weather::WeatherCase>, String> {
    let out: Vec<_> = cases
        .iter()
        .filter(|c| {
            a.case
                .as_ref()
                .is_none_or(|n| ohl_weather::name_matches(n, &c.name))
        })
        .cloned()
        .collect();
    if out.is_empty() {
        return Err("--weather (and --case): no weather case to take".into());
    }
    Ok(out)
}

/// The reports of the wind and weight spans, the departure angles, the
/// structure loads, the usage, the alignment points, the material and the wire data.
fn made(
    a: &ReportArgs,
    l: crate::analysis_run::Loaded,
    cases: &[ohl_weather::WeatherCase],
    title: &str,
    date: &str,
) -> Result<ohl_reports::Report, String> {
    if a.kind == Kind::Alignments {
        let ids = if a.alignment.is_empty() {
            None
        } else {
            let mut ids = std::collections::BTreeSet::new();
            for n in &a.alignment {
                let x = l
                    .line
                    .alignments
                    .iter()
                    .find(|x| x.id == *n || x.name == *n);
                ids.insert(x.ok_or_else(|| format!("no alignment {n}"))?.id.clone());
            }
            Some(ids)
        };
        let p = ohl_reports::alignment_points::alignment_points(&l.line, ids.as_ref());
        return Ok(ohl_reports::alignment_points::report(&p, title, date));
    }
    if a.kind == Kind::Galloping {
        return galloping(a, &l, cases, title, date);
    }
    if a.kind == Kind::ThermalLimit {
        return thermal_limit(a, title, date);
    }
    if a.kind == Kind::Usage {
        return usage(a, l, title, date);
    }
    if a.kind == Kind::StructureLoads {
        return structure_loads(a, l, title, date);
    }
    if a.kind == Kind::Material {
        return material(a, &l, title, date);
    }
    if a.kind == Kind::WireData {
        let sections = if a.section.is_empty() && a.circuit.is_empty() {
            None
        } else {
            Some(chosen(a, &l.line)?.into_iter().collect())
        };
        let files = ohl_reports::wire_data::files(&l.libraries().cables);
        let inp = ohl_reports::wire_data::Inputs {
            line: &l.line,
            library: &l.library,
            files: &files,
            sections: sections.as_ref(),
        };
        let w = ohl_reports::wire_data::wire_data(&inp);
        return Ok(ohl_reports::wire_data::report(&inp, &w, title, date));
    }
    let sections: Option<std::collections::BTreeSet<String>> = (!a.section.is_empty()
        || !a.circuit.is_empty())
    .then(|| chosen(a, &l.line))
    .transpose()?
    .map(|v| v.into_iter().collect());
    let chosen = taken(a, cases)?;
    let threads = a
        .threads
        .unwrap_or_else(ohl_construction::default_threads)
        .max(1);
    let run = Run {
        threads,
        ..Run::default()
    };
    let purpose = if a.kind == Kind::Spans {
        ohl_line::local::Purpose::Strength
    } else {
        ohl_line::local::Purpose::Clearance
    };
    let whole = l.line.clone();
    let (line, notes) = crate::local::conditions(
        l.line,
        purpose,
        &chosen,
        a.local,
        crate::local::TO_TAKE_FLAG,
    );
    if a.kind == Kind::Spans {
        let names: Vec<String> = chosen.iter().map(|c| c.name.clone()).collect();
        let conditions = if a.condition.is_empty() {
            vec![ohl_loads::WireCondition::Initial]
        } else {
            a.condition.clone()
        };
        let w = ohl_reports::span_report::wind_weight(
            &ohl_reports::span_report::Inputs {
                line: &line,
                whole: &whole,
                library: &l.library,
                weather: cases,
                cases: &names,
                conditions: &conditions,
                sections: sections.as_ref(),
                notes: &notes,
            },
            &run,
        );
        return Ok(ohl_reports::span_report::report(&w, title, date));
    }
    let calculations: Vec<ohl_clearance::calculation::Calc> = if a.condition.is_empty() {
        vec![None]
    } else {
        a.condition.iter().map(|c| Some(by_fe(*c))).collect()
    };
    let d = ohl_reports::departure::departure(
        &ohl_reports::departure::Inputs {
            line: &line,
            whole: &whole,
            library: &l.library,
            cases: &chosen,
            calculations: &calculations,
            sections: sections.as_ref(),
            notes: &notes,
        },
        &run,
    );
    let mut limits = ohl_reports::departure::Limits::default();
    for (name, set) in rule_sets(a)? {
        limits.add(&name, &set.departure_limits);
    }
    Ok(ohl_reports::departure::report(
        &whole, &d, &limits, title, date,
    ))
}

/// The galloping report: the check run here, as `ohl clearance galloping`.
fn galloping(
    a: &ReportArgs,
    l: &crate::analysis_run::Loaded,
    cases: &[ohl_weather::WeatherCase],
    title: &str,
    date: &str,
) -> Result<ohl_reports::Report, String> {
    if !a.section.is_empty() || !a.circuit.is_empty() {
        return Err("galloping: --section and --circuit are not taken (the whole line)".into());
    }
    let path = match &a.params {
        Some(p) => p.clone(),
        None => match next_to(&a.model.file, "ohlg").as_slice() {
            [one] => one.clone(),
            _ => return Err("--params: the galloping parameters (.ohlg)".into()),
        },
    };
    println!("galloping parameters: {}", path.display());
    let params = ohl_clearance::galloping::GallopingParams::load(&path)?;
    let chosen = taken(a, cases)?;
    let (line, notes) = crate::local::conditions(
        l.line.clone(),
        ohl_line::local::Purpose::Strength,
        &chosen,
        a.local,
        crate::local::TO_TAKE_FLAG,
    );
    let mut said = notes;
    said.extend(ohl_clearance::solve_notes::of(
        &line,
        Some(&l.library),
        [],
        ohl_clearance::solve_notes::Check::own(ohl_clearance::solve_notes::Own::Galloping),
    ));
    let checked = crate::analysis_run::galloping_cases(&params, &chosen)?
        .into_iter()
        .map(|c| {
            crate::analysis_run::galloping_case(&line, &l.library, &params, c, said.clone())
                .map(|c| c.0)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let inp = ohl_reports::galloping::Inputs {
        line: &line,
        cases: &checked,
        source: "ohl clearance galloping",
        stale: None,
    };
    Ok(ohl_reports::galloping::report(&inp, title, date))
}

/// The report of the temperatures limited by the clearances: the search of
/// `ohl thermal clearance-limit` with the same files.
fn thermal_limit(a: &ReportArgs, title: &str, date: &str) -> Result<ohl_reports::Report, String> {
    if !a.section.is_empty() || !a.circuit.is_empty() {
        return Err("thermal-limit: --section and --circuit are not taken (the whole line)".into());
    }
    if a.local || a.model.structures_as.is_some() {
        return Err("thermal-limit: --local and --structures-as are not taken".into());
    }
    let rules = one_rule_file(a)?;
    let found = crate::thermal_run::search(
        &crate::thermal_run::LimitArgs {
            targets: crate::thermal_run::TargetArgs {
                file: a.model.file.clone(),
                library: a.model.library.clone(),
                structures: a.model.structures.clone(),
                insulators: a.model.insulators.clone(),
                weather: a.weather.clone(),
                case: a.case.clone(),
                ambient: a.ambient.clone(),
                ambient_case: a.ambient_case.clone(),
                method: a.method.clone().unwrap_or_else(|| "ieee738".into()),
                rules: Some(rules.clone()),
                clearance: None,
                terrain: a.terrain.clone(),
                lidar: None,
                pointcloud: a.cloud.clone().filter(|_| !a.no_cloud),
                lidar_classes: None,
                ground_role: "ground".into(),
                corridor: 60.0,
                max_edge: 50.0,
                thin: None,
                held_points: ohl_io::rule_points::STRETCH,
                // (The report shows it.)
                held_ground: usize::MAX,
                routes: Vec::new(),
                alignments: Vec::new(),
                csv: None,
            },
            min_temp: a.min_temp.unwrap_or(0.0),
            max_temp: a.max_temp.unwrap_or(150.0),
            step: 10.0,
            tolerance: 0.5,
        },
        true,
    )?;
    println!("limits searched in {:.1?}", found.took);
    let source = format!("ohl thermal clearance-limit --rules {}", rules.display());
    let inp = ohl_reports::thermal_limit::Inputs {
        line: &found.line,
        library: &found.library,
        limits: &found.limits,
        drawn: &found.drawn,
        options: &found.options,
        base: &found.base.name,
        method: found.method,
        ambient: &found.ambient,
        notes: &[],
        source: &source,
        stale: None,
    };
    Ok(ohl_reports::thermal_limit::report(&inp, title, date))
}

/// The structures holding the sections of --section and --circuit (none:
/// every structure).
fn structures(
    a: &ReportArgs,
    line: &ohl_line::Line,
) -> Result<Option<std::collections::BTreeSet<String>>, String> {
    if a.section.is_empty() && a.circuit.is_empty() {
        return Ok(None);
    }
    let ids = chosen(a, line)?;
    Ok(Some(
        line.sections
            .iter()
            .filter(|s| ids.contains(&s.id))
            .flat_map(|s| s.points.iter().map(|p| p.structure.clone()))
            .collect(),
    ))
}

/// The structure loads of a run and what it says.
struct LoadsRun {
    /// The loads and the usage per load case, or why the run did not finish.
    result: Result<crate::LoadsUsage, String>,
    /// What it says of the routes' parameters.
    notes: Vec<String>,
}

/// The structure loads in the load cases of --load-cases (else of the one
/// file next to the line), as `ohl line --load-cases` computes them, with
/// --local the structures' local conditions taken; none: no such file.
fn loads_run(
    a: &ReportArgs,
    l: &crate::analysis_run::Loaded,
    weather: &Path,
) -> Result<Option<LoadsRun>, String> {
    let load_cases = a.load_cases.clone().or_else(|| {
        let v = next_to(&a.model.file, "ohllc");
        (v.len() == 1).then(|| v[0].clone())
    });
    let Some(p) = load_cases else {
        return Ok(None);
    };
    println!("load cases: {}", p.display());
    let cases = ohl_loads::with_local(ohl_loads::LoadCases::load(&p)?.cases, a.local);
    let all = ohl_weather::WeatherCases::load(weather)?.cases;
    let sections = l.section_library()?;
    let flexible = l.line.solver.structures.level().flexible();
    Ok(Some(LoadsRun {
        result: crate::loads_with_usage(&l.line, &l.library, &l.types, &sections, &all, &cases),
        notes: ohl_loads::parameter_sets::loads_note(&l.line, flexible)
            .into_iter()
            .collect(),
    }))
}

/// Where the structure loads of a report made here come from.
const LOADS_SOURCE: &str = "the structure loads (ohl line --load-cases)";

/// The structure loads report: the loads computed here.
fn structure_loads(
    a: &ReportArgs,
    mut l: crate::analysis_run::Loaded,
    title: &str,
    date: &str,
) -> Result<ohl_reports::Report, String> {
    use ohl_reports::structure_loads::{Inputs, Loads};
    use ohl_reports::usage::Last;
    let weather = a
        .weather
        .clone()
        .ok_or("--weather: the weather cases of the load cases")?;
    let args = crate::analysis_run::CaseArgs {
        weather,
        case: Vec::new(),
        tag: Vec::new(),
        local: a.local,
    };
    // (Its sections' own weather cases, as the other checks take them.)
    crate::analysis_run::cases(&args, &mut l.line)?;
    let run = loads_run(a, &l, &args.weather)?
        .ok_or("--load-cases: no load case file (and not one .ohllc file next to the line)")?;
    let (mut loads, mut usage) = run.result?;
    if let Some(name) = &a.case {
        let takes = |c: &ohl_loads::CaseLoads| {
            [c.case.name.as_str(), c.case.set_name()]
                .iter()
                .any(|n| ohl_weather::name_matches(name, n))
        };
        loads.retain(takes);
        usage.retain(|u| loads.iter().any(|c| c.case.name == u.case));
        if loads.is_empty() {
            return Err(format!("--case \"{name}\": no such load case"));
        }
    }
    let structures = structures(a, &l.line)?;
    let inp = Inputs {
        line: &l.line,
        loads: Last::Run {
            result: Loads {
                cases: &loads,
                usage: &usage,
                failed: &[],
                notes: &run.notes,
            },
            stale: None,
        },
        structures: structures.as_ref(),
        source: LOADS_SOURCE,
        run_here: true,
        page_each: a.page_each,
    };
    Ok(ohl_reports::structure_loads::report(&inp, title, date))
}

/// The material per structure: the bill of `ohl parts`.
fn material(
    a: &ReportArgs,
    l: &crate::analysis_run::Loaded,
    title: &str,
    date: &str,
) -> Result<ohl_reports::Report, String> {
    let (library, _) = crate::parts_run::library(&a.model.file, a.parts.as_deref(), l.libraries())?;
    let structures = structures(a, &l.line)?;
    let bill = ohl_bom::parts::parts_bill(&l.line, &library);
    let inp = ohl_reports::material::Inputs {
        line: &l.line,
        bill: &bill,
        structures: structures.as_ref(),
        library: &library.files.join(", "),
        missing: &library.missing_references(),
        page_each: a.page_each,
    };
    let m = ohl_reports::material::material(&inp);
    Ok(ohl_reports::material::report(&inp, &m, title, date))
}

/// The calculation of a condition of the wires by finite elements.
fn by_fe(c: ohl_loads::WireCondition) -> ohl_line::condition::Calculation {
    ohl_line::condition::Calculation::of(c.condition(), ohl_line::condition::Method::Fe)
}

/// The one rule file of --rules (else next to the line) with rules of a
/// kind (`has`); none without.
fn rules_with(
    a: &ReportArgs,
    what: &str,
    has: impl Fn(&ohl_clearance::RuleSet) -> bool,
) -> Result<Option<ohl_clearance::RuleSet>, String> {
    let files = if a.rules.is_empty() {
        next_to(&a.model.file, "ohlr")
    } else {
        a.rules.clone()
    };
    let mut found: Vec<(PathBuf, ohl_clearance::RuleSet)> = Vec::new();
    for f in files {
        let set = ohl_clearance::RuleSet::load(&f)?;
        if has(&set) {
            found.push((f, set));
        }
    }
    if found.len() > 1 {
        let names: Vec<String> = found.iter().map(|f| f.0.display().to_string()).collect();
        return Err(format!(
            "usage: several files with {what} ({}): name the one to take with --rules",
            names.join(", ")
        ));
    }
    Ok(found.pop().map(|(f, set)| {
        println!("{what}: {}", f.display());
        set
    }))
}

/// The usage report: its checks run here, one after the other.
fn usage(
    a: &ReportArgs,
    mut l: crate::analysis_run::Loaded,
    title: &str,
    date: &str,
) -> Result<ohl_reports::Report, String> {
    use ohl_reports::usage::{Inputs, Last, Structures};
    if !a.section.is_empty() || !a.circuit.is_empty() {
        return Err("usage: --section and --circuit are not taken (the whole line)".into());
    }
    let weather = a
        .weather
        .clone()
        .ok_or("--weather: the weather cases of the checks")?;
    let args = crate::analysis_run::CaseArgs {
        weather,
        case: a.case.iter().cloned().collect(),
        tag: Vec::new(),
        local: a.local,
    };
    let chosen = crate::analysis_run::cases(&args, &mut l.line)?;
    let line = l.line.clone();
    // Each check on the line with the local conditions it takes.
    let local = |set: &ohl_clearance::RuleSet| {
        crate::local::conditions(
            line.clone(),
            ohl_line::local::Purpose::Strength,
            &chosen,
            crate::local::asked(a.local, set),
            crate::local::TO_TAKE,
        )
    };
    let tension_set = rules_with(a, "tension rules", |s| !s.tension_rules.is_empty())?;
    let string_set = rules_with(a, "string rules", |s| !s.string_rules.is_empty())?;
    let tension = match &tension_set {
        Some(set) => {
            let (taken, notes) = local(set);
            l.line = taken;
            Some(
                crate::tensions_run::checked(&l, set, &chosen, &args).map(|(mut r, _)| {
                    r.notes.splice(0..0, notes);
                    r
                }),
            )
        }
        None => None,
    };
    let strings = match &string_set {
        Some(set) => {
            let (taken, notes) = local(set);
            l.line = taken;
            Some(crate::strings_run::checked(&l, set, &chosen, &args, notes).map(|(r, _)| r))
        }
        None => None,
    };
    l.line = line;
    let (loads, mut loads_notes) = match loads_run(a, &l, &args.weather)? {
        Some(r) => (Some(r.result), r.notes),
        None => (None, Vec::new()),
    };
    if let Some(Ok((results, _))) = &loads {
        for r in results {
            ohl_clearance::solve_notes::add(&mut loads_notes, r.notes.iter().cloned());
        }
    }
    let inp = Inputs {
        line: &l.line,
        wires: match (&tension, &tension_set) {
            (Some(Ok(r)), Some(set)) => Last::Run {
                result: (r, set.tension_rules.as_slice()),
                stale: None,
            },
            (Some(Err(e)), _) => Last::Failed(e.clone()),
            _ => Last::None,
        },
        strings: match (&strings, &string_set) {
            (Some(Ok(r)), Some(set)) => Last::Run {
                result: (r, set.string_rules.as_slice()),
                stale: None,
            },
            (Some(Err(e)), _) => Last::Failed(e.clone()),
            _ => Last::None,
        },
        structures: match &loads {
            Some(Ok((_, usage))) => Last::Run {
                result: Structures {
                    usage,
                    failed: &[],
                    notes: &loads_notes,
                },
                stale: None,
            },
            Some(Err(e)) => Last::Failed(e.clone()),
            None => Last::None,
        },
        sources: [
            "ohl tensions (a rule file with [[tension_rule]])",
            "ohl strings (a rule file with [[string_rule]])",
            LOADS_SOURCE,
        ],
        run_here: true,
    };
    let u = ohl_reports::usage::usage(&inp);
    Ok(ohl_reports::usage::report(&inp, &u, title, date))
}

/// The rule files of `--rules` (else every `.ohlr` next to the line), each
/// with its file name.
fn rule_sets(a: &ReportArgs) -> Result<Vec<(String, ohl_clearance::RuleSet)>, String> {
    let files = if a.rules.is_empty() {
        next_to(&a.model.file, "ohlr")
    } else {
        a.rules.clone()
    };
    files
        .into_iter()
        .map(|f| {
            let name = f
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            Ok((name, ohl_clearance::RuleSet::load(&f)?))
        })
        .collect()
}

/// The `[aviation]` tables of the rule files ([`rule_sets`]), by file name.
fn aviation_files(a: &ReportArgs) -> Result<Vec<(String, ohl_clearance::rules::Aviation)>, String> {
    Ok(rule_sets(a)?
        .into_iter()
        .filter_map(|(name, set)| Some((name, set.aviation?)))
        .collect())
}

/// `ohl zones`' arguments of a clearance report.
fn zones_args(a: &ReportArgs) -> Result<crate::zones_run::ZonesArgs, String> {
    let [rules] = a.rules.as_slice() else {
        return Err("clearances: give the one rule file checked (--rules R.ohlr)".into());
    };
    if !a.section.is_empty() {
        return Err(
            "clearances: --section is not taken (the check takes circuits: --circuit)".into(),
        );
    }
    Ok(crate::zones_run::ZonesArgs {
        file: a.model.file.clone(),
        rules: rules.clone(),
        measure: a.measure.clone(),
        weather: a.weather.clone(),
        case: a.case.iter().cloned().collect(),
        cloud: a.cloud.clone(),
        no_cloud: a.no_cloud,
        terrain: a.terrain.clone(),
        surface: a.surface.clone(),
        lidar_ground: a.lidar_ground,
        lidar_classes: None,
        library: a.model.library.clone(),
        structures: a.model.structures.clone(),
        insulators: a.model.insulators.clone(),
        search_distance: None,
        circuits: a.circuit.clone(),
        routes: Vec::new(),
        local: a.local,
        alignments: Vec::new(),
        method: None,
        swing_arc: false,
        band_margin: None,
        jumper_band_margin: None,
        band_spacing: None,
        band_levels: None,
        wind_step: None,
        wind_sides: None,
        csv: None,
        time_limit: None,
    })
}

/// The sections asked, in the line's order.
fn chosen(a: &ReportArgs, line: &ohl_line::Line) -> Result<Vec<String>, String> {
    for id in &a.section {
        if !line.sections.iter().any(|s| &s.id == id) {
            return Err(format!("no section {id}"));
        }
    }
    let all = a.section.is_empty() && a.circuit.is_empty();
    let ids: Vec<String> = line
        .sections
        .iter()
        .filter(|s| all || a.section.contains(&s.id) || a.circuit.contains(&s.circuit_name))
        .map(|s| s.id.clone())
        .collect();
    if ids.is_empty() {
        return Err("no section taken (--section, --circuit)".into());
    }
    Ok(ids)
}
