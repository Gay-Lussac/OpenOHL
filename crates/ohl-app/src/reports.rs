// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plans & sheets › Reports… (roadmap O34): the line summary, the
//! criteria report, the structure heights (part 1) and the clearance
//! report (part 2: the last vertical or radial clearance check's findings
//! with a cross-section at each), the wire clearance and the internal
//! clearance reports (part 3: the last runs of Checks › Wire clearances
//! and Checks › Internal clearances, a cross-section or a view at each),
//! the wind and weight spans, the departure angles with the blowout, the
//! usage of the last runs and the alignment points ([`solved`]), the
//! material per structure and the wire data ([`listed`])
//! ([`ohl_reports`]) as one printable page,
//! their tables, and their points and lines as KML and shapefiles. Built as the check windows (Setup and Results, Run in
//! the footer with what it computes and about how long, a progress bar
//! and Stop while it runs). The line is not changed.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui;
use ohl_clearance::zone::{Measure, ZoneCheckResult};
use ohl_document::{Document, Flag, Reading, Sheet, Table};
use ohl_reports::criteria::CriteriaFile;
use ohl_reports::gis::Layers;
use ohl_reports::summary::{CaseShapes, SummaryOptions};
use ohl_reports::{Ground, Run};

use crate::check_help as help;
use crate::check_ui::{self, Cell, Col};
use crate::job::Job;
use crate::model::Model;
use crate::result_rows::ReadRows;
use crate::run_on::{Reads, RunOn};

mod columns;
mod danger_trees;
mod listed;
pub mod notes;
mod several;
mod solved;
pub use danger_trees::VegetationRun;
use solved::LOADS_MENU;
pub use solved::{LimitsRun, LoadsRun, Solves, UsageRuns};

/// Its page of the user guide.
pub const GUIDE: &str = "user-guide/reports";

/// The sections of [`GUIDE`] its **user guide ↗** buttons open (each a
/// heading of the page: tested).
pub mod anchors {
    /// *1 Report*.
    pub const REPORT: &str = "1-report";
    /// *2 What it covers*.
    pub const SCOPE: &str = "2-what-it-covers";
    /// *3 Options*.
    pub const OPTIONS: &str = "3-options";
    /// *4 The project's notes*.
    pub const NOTES: &str = "4-the-projects-notes";
    /// The Results tab.
    pub const RESULTS: &str = "the-report";
}

/// Where the table of the load cases by a design code is.
const DESIGN_CODE_MENU: &str =
    "Project › Structures › Load cases of every structure by a design code";

/// The window's id (its tabs, its lists).
const WINDOW: &str = "reports";

/// About how long one section of the line summary takes on one thread,
/// s: always (its spans read, the statistics), its sagging data, its wire
/// length (measured on the synthetic country, 12 000 pylons, 50 936
/// sections, 2026-12-12: 0.2, 2.0 and 1.9 ms, rounded up;
/// docs/development/performance.md): the estimate before the first run.
pub const SECONDS_PER_SECTION: [f64; 3] = [0.0003, 0.0021, 0.002];

/// About how long the weather case of the points takes to solve per
/// section when it is not solved yet, s (measured as above: 15.8 s for
/// the country on every thread).
pub const SECONDS_PER_SOLVE: f64 = 0.0004;

/// About how long the wind and weight spans or the departure angles take per
/// section, weather case and condition, s (measured as above; the angles
/// with the wind from both sides).
pub const SECONDS_PER_SECTION_CASE: f64 = 0.001;

/// Which report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// The line summary.
    #[default]
    Summary,
    /// The criteria report.
    Criteria,
    /// The structure heights.
    Heights,
    /// The clearance report.
    Clearances,
    /// The wire clearance report.
    Wires,
    /// The internal clearance report.
    Internal,
    /// The galloping report.
    Galloping,
    /// The temperatures limited by the clearances.
    ThermalLimit,
    /// The vegetation and danger trees.
    DangerTrees,
    /// The load cases by a design code at every structure.
    DesignCode,
    /// The wind and weight spans.
    Spans,
    /// The departure angles and the blowout.
    Departure,
    /// The loads on the structures.
    StructureLoads,
    /// The usage of the wires, strings and structures.
    Usage,
    /// The alignment points.
    Alignments,
    /// The material per structure.
    Material,
    /// The wire data.
    WireData,
}

impl Kind {
    /// Every report, in the window's order.
    pub const ALL: [Kind; 17] = [
        Kind::Summary,
        Kind::Criteria,
        Kind::Heights,
        Kind::Clearances,
        Kind::Wires,
        Kind::Internal,
        Kind::Galloping,
        Kind::ThermalLimit,
        Kind::DangerTrees,
        Kind::DesignCode,
        Kind::Spans,
        Kind::Departure,
        Kind::StructureLoads,
        Kind::Usage,
        Kind::Alignments,
        Kind::Material,
        Kind::WireData,
    ];

    /// Made from a check window's last run (not from the line as it is).
    pub fn takes_a_check(self) -> bool {
        matches!(
            self,
            Kind::Clearances
                | Kind::Wires
                | Kind::Internal
                | Kind::Galloping
                | Kind::ThermalLimit
                | Kind::DangerTrees
                | Kind::DesignCode
                | Kind::StructureLoads
                | Kind::Usage
        )
    }

    /// What it is made from besides what the window is set to: the summary
    /// and the heights are measured to the ground (2026-12-24: a new
    /// ground left them current). Those made from a check follow the check
    /// ([`ReportsWindow::asked`]).
    pub(crate) fn uses(self) -> crate::revision::Uses {
        match self {
            Kind::Summary | Kind::Heights => crate::revision::Uses::LINE_GROUND,
            _ => crate::revision::Uses::LINE,
        }
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Summary => "Line summary",
            Kind::Criteria => "Criteria report",
            Kind::Heights => "Structure heights",
            Kind::Clearances => "Clearance report",
            Kind::Wires => "Wire clearance report",
            Kind::Internal => "Internal clearance report",
            Kind::Galloping => "Galloping report",
            Kind::ThermalLimit => "Temperature limited by the clearances",
            Kind::DangerTrees => "Vegetation and danger trees",
            Kind::DesignCode => ohl_structure_link::line_report::REPORT,
            Kind::Spans => "Wind and weight spans",
            Kind::Departure => "Departure angles and blowout",
            Kind::StructureLoads => "Structure loads",
            Kind::Usage => "Usage",
            Kind::Alignments => "Alignment points",
            Kind::Material => "Material per structure",
            Kind::WireData => "Wire data",
        }
    }

    /// The name of its files, without what kind of file.
    pub fn stem(self) -> &'static str {
        match self {
            Kind::Summary => "line-summary",
            Kind::Criteria => "criteria",
            Kind::Heights => "structure-heights",
            Kind::Clearances => "clearances",
            Kind::Wires => "wire-clearances",
            Kind::Internal => "internal-clearances",
            Kind::Galloping => "galloping",
            Kind::ThermalLimit => "thermal-limit",
            Kind::DangerTrees => "danger-trees",
            Kind::DesignCode => "design-code-load-cases",
            Kind::Spans => "wind-weight-spans",
            Kind::Departure => "departure-angles",
            Kind::StructureLoads => "structure-loads",
            Kind::Usage => "usage",
            Kind::Alignments => "alignment-points",
            Kind::Material => "material",
            Kind::WireData => "wire-data",
        }
    }

    /// What it holds, in words.
    pub fn words(self) -> &'static str {
        match self {
            Kind::Summary => {
                "Statistics, circuits, structures; every span's attachment, mid and low points \
                 in one weather case with the ground under them; the sections with their \
                 stringing, ruling span, sagging data and wire lengths"
            }
            Kind::Criteria => {
                "The weather cases, the final conditions, the sections' states, the rule files \
                 (each also as written), the load cases and the settings"
            }
            Kind::Heights => {
                "Each structure's highest point and its height above the ground, and each \
                 span's wire at its highest above the ground, flagged above the limit given \
                 (aviation marking)"
            }
            Kind::Clearances => {
                "The findings of the last vertical or radial clearance check (Checks › Ground \
                 clearances) with a cross-section drawn at each: the wires there in the \
                 finding's wind, the target, the ground, the required zone"
            }
            Kind::Wires => {
                "The findings of the last wire clearance check (Checks › Wire clearances: \
                 between the wires, to other lines, the ground and points) with a cross-section \
                 drawn at each: both wires of a pair in their case and wind, the wires there, \
                 the ground, the required zone"
            }
            Kind::Internal => {
                "The parts measured by the last internal clearance check (Checks › Internal \
                 clearances) with a view to scale at the worst: the structure's members round \
                 the part, the wires and strings in the row's case, the required distance"
            }
            Kind::Galloping => {
                "Every pair of wires compared by the last run of Checks › Galloping ellipses, by \
                 every method it was run with, those closer than required first, with a \
                 cross-section drawn at each: both wires at rest and their ellipses"
            }
            Kind::ThermalLimit => {
                "Per section the highest temperature of its wires that keeps every ground and \
                 point rule, from the last search of Checks › Thermal rating › Clearance, the \
                 clearance that fails just above it with a cross-section, and the current that \
                 heats the wire to it in each ambient case"
            }
            Kind::DangerTrees => {
                "The findings of the last run of Checks › Vegetation in work sites, with a \
                 cross-section drawn at the worst point of each: the point growing in or the \
                 tree falling, the wire, the ground; and always the questionable trees, whose \
                 fall could not be checked"
            }
            Kind::DesignCode => {
                "The table of Project › Structures › Load cases of every structure by a design \
                 code as it is: what is not checked first, each structure's kind with its \
                 reason, its load cases, its usage and the load case governing"
            }
            Kind::Spans => {
                "At each wire point of each structure, in each weather case and condition of the \
                 wires ticked: the wind span and the weight span of the back span, of the ahead \
                 span and the whole, with what no span carries; and per structure the largest \
                 and the least"
            }
            Kind::Departure => {
                "At each wire point, for the wire leaving back and ahead: its angle below the \
                 horizontal, its angle in plan to the structure's axis, and the angle turned, \
                 with the wind from both sides; and how far each span is blown out to the right \
                 and to the left of the alignment"
            }
            Kind::StructureLoads => {
                "The loads on every structure in every load case of the last run of Checks › \
                 Structure loads, at each attachment point and on its own body, factored and not, \
                 with a drawing of the forces; per structure the largest; where the routes' \
                 parameters differ, the set or combination of sets each is under"
            }
            Kind::Usage => {
                "How much of what is allowed the wires, the strings and the structures use, the \
                 governing row of each, from the last runs of Checks › Wire tensions, Strings and \
                 Structure loads: nothing is computed again; what was not run or is out of date \
                 is said first"
            }
            Kind::Alignments => {
                "Each alignment's points: station, coordinates, the angle turned there, the \
                 bearing and the length to the next point, the structure standing on it"
            }
            Kind::Material => {
                "The bill of parts (Bill of materials: parts) as a page: each structure's parts \
                 with where they come from, and all of them added up; what the parts library \
                 does not hold is said first; no prices"
            }
            Kind::WireData => {
                "Every field of the wire types the sections and their jumpers use, with where \
                 the data come from, the values derived from them, and the stress-strain \
                 polynomials with their curves"
            }
        }
    }
}

/// *1 Report*'s (?).
const REPORT_HELP: (&str, &str) = (
    "Which report: the line summary, the criteria report, the structure heights or the \
     clearance report.",
    "Each is one printable page (open it in a web browser to print it or save it as PDF), \
     with what every value is, which state and weather case it is in, and what is NOT ON \
     THE SAFE SIDE. The line summary and the heights also go to KML (Google Earth, GIS; \
     WGS84) and to shapefiles (the line's coordinates); the criteria have no points. The \
     clearance report is made from the last run of the Vertical or Radial clearances window \
     (Checks › Ground clearances), the wire clearance report from the last run of Checks › \
     Wire clearances, the internal clearance report from the last run of Checks › Internal \
     clearances: their findings as they are, and a cross-section or a view at each. The galloping \
     report is made from the last run of Checks › Galloping ellipses, the temperature limited by \
     the clearances from the last search of Checks › Thermal rating › Clearance, the vegetation and danger trees from \
     the last run of Checks › Vegetation. The structure \
     loads are those of the last run of Checks › Structure loads, with a drawing of the forces. The \
     usage report is made from the last runs of Checks › Wire tensions, Strings and Structure \
     loads. The \
     wind and weight spans and the departure angles are solved here, in every weather case \
     ticked. The material per structure is made from the parts library (Libraries › Parts), the \
     wire data from the wire library (Libraries › Wires).",
);

/// *2 What it covers*' (?).
const SCOPE_HELP: (&str, &str) = (
    "The circuits, routes and sections of the summary and the heights (none ticked: the \
     whole line), and the weather case of the spans' points.",
    "The summary takes the sections ticked and the structures holding them; the heights the \
     structures holding the sections ticked (none ticked: every structure). The spans' \
     attachment, mid and low points are those of the weather case chosen, each section in \
     its own state (initial, after creep, after load, max sag): take the case of the largest \
     sag for the lowest points. The wind and weight spans and the departure angles take several \
     weather cases (every one when nothing is unticked), the alignment points the alignments and \
     routes ticked, the material the structures holding the sections ticked, the wire data the wire types of \
     the sections ticked. The criteria report is always the whole line's.",
);

/// *3 Options*' (?).
const OPTIONS_HELP: (&str, &str) = (
    "What else the summary holds, and the height limit of the heights.",
    "Sagging data: per section the section window's Sagging panel at its stringing \
     temperature (about 2 ms per section). Wire lengths: per section the cut lengths of the \
     bill of materials (about 2 ms per section). Height limit: the height above the ground \
     above which a structure is flagged, m — from the aviation rules that apply to the line; \
     empty: not checked (said in the report). No number is assumed. Wires: the conditions the \
     wind and weight spans and the departure angles are solved in, each one more solve of the \
     line per weather case.",
);

/// *4 The project's notes*' (?).
const NOTES_HELP: (&str, &str) = (
    "A text of your own on the first page of every report of this line: the client, the basis \
     of the design, what a reader has to know.",
    "Kept in the project, one text per branch, with the right to change its libraries; no \
     calculation reads it. An empty line starts a new paragraph, a line starting with \"- \" is an \
     item of a list. Changed on two branches, it is a conflict to settle when they are merged.",
);

/// A clearance check's last run: its result, and what changed since it
/// ran (none: nothing).
pub type LastCheck<'a> = (&'a Result<ZoneCheckResult, String>, Option<&'a str>);

/// The clearance checks' last results the clearance reports can take
/// (Checks › Ground clearances, Wire clearances, Internal clearances).
#[derive(Default, Clone, Copy)]
pub struct Checks<'a> {
    /// The Vertical clearances window's last run.
    pub vertical: Option<LastCheck<'a>>,
    /// The Radial clearances window's last run.
    pub radial: Option<LastCheck<'a>>,
    /// The Clearances window's last run (wire clearances).
    pub wires: Option<(
        &'a Result<crate::clearance::Report, String>,
        Option<&'a str>,
    )>,
    /// The Internal clearances window's last run.
    pub internal: Option<(
        &'a Result<crate::internal_clearances::Report, String>,
        Option<&'a str>,
    )>,
    /// The Galloping ellipses window's last run.
    pub galloping: Option<(
        &'a Result<crate::galloping::Report, String>,
        Option<&'a str>,
    )>,
    /// The Thermal rating window's last search of the limits.
    pub limits: Option<(LimitsRun<'a>, Option<&'a str>)>,
    /// The Vegetation window's last run.
    pub vegetation: Option<(VegetationRun<'a>, Option<&'a str>)>,
    /// The table of the load cases by a design code.
    pub design_code: Option<ohl_structure_link::line_report::LineReport<'a>>,
    /// The runs the usage report is made from.
    pub usage: UsageRuns<'a>,
    /// Which run of each they are.
    pub runs: Runs,
}

/// Counts the runs of the checks a report can be made from: another
/// count, another run than the report's.
#[derive(Debug, Default, Clone, Copy)]
pub struct Runs {
    /// The Vertical clearances window's.
    pub vertical: u64,
    /// The Radial clearances window's.
    pub radial: u64,
    /// The Clearances window's.
    pub wires: u64,
    /// The Internal clearances window's.
    pub internal: u64,
    /// The Galloping ellipses window's.
    pub galloping: u64,
    /// The Thermal rating window's searches of the limits.
    pub limits: u64,
    /// The Vegetation window's ([`VegetationRun::count`]).
    pub vegetation: u64,
    /// The table of the load cases by a design code: read, and changed.
    pub design_code: (u64, u64),
    /// The Wire tensions, the Strings and the Structure loads windows'.
    pub usage: [u64; 3],
}

impl<'a> Checks<'a> {
    /// The radial one, else the vertical one.
    pub fn of(&self, radial: bool) -> Option<LastCheck<'a>> {
        if radial { self.radial } else { self.vertical }
    }
}

/// About how long one cross-section of the clearance report takes with
/// its page, s (measured on the synthetic country, 2026-12-12,
/// docs/development/performance.md; the check makes its cuts as it runs).
pub const SECONDS_PER_DRAWING: f64 = 0.0005;

/// What a run made.
pub struct Made {
    /// Which report.
    pub kind: Kind,
    /// The document.
    pub document: Document,
    /// Its main table (summary: the spans, else the sections; heights:
    /// the structures; criteria: the weather cases).
    pub table: Table,
    /// Its other tables, each with its name.
    pub others: Vec<(&'static str, Sheet)>,
    /// Its points and lines (none: the criteria).
    pub layers: Option<Layers>,
    /// The line's coordinate system.
    pub crs: String,
    /// What it holds, in one line (how it is judged: [`Made::judged`]).
    pub verdict: String,
    /// What is not on the safe side.
    pub not_safe: Vec<String>,
    /// How its values are defined.
    pub notes: Vec<String>,
}

impl Made {
    /// How its headline is judged: as the page says it.
    pub fn judged(&self) -> ohl_document::Judgement {
        self.document.judgement()
    }

    /// A report of `kind` on a line in coordinate system `crs`.
    fn of(kind: Kind, crs: &str, r: ohl_reports::Report) -> Self {
        Self {
            kind,
            document: r.document,
            table: r.table,
            others: r.others,
            layers: r.layers,
            crs: crs.to_owned(),
            verdict: r.verdict,
            not_safe: r.not_safe,
            notes: r.notes,
        }
    }

    /// With what it covers (`notes` of the run, [`crate::run_on::RunOn::notes`]),
    /// where that is not the whole line: first in the document and among
    /// the notes. The criteria are the line's whatever is worked on.
    fn covering(mut self, notes: Vec<String>) -> Self {
        if self.kind != Kind::Criteria
            && let Some(said) = crate::run_on::covered(&notes)
        {
            self.document
                .blocks
                .insert(0, ohl_document::Block::List(vec![said.to_owned()]));
            self.notes.retain(|n| n != said);
            self.notes.insert(0, said.to_owned());
        }
        // (The routes whose own library entries are missing.)
        for n in notes.into_iter().filter(|n| ohl_document::is_warning(n)) {
            if !self.not_safe.contains(&n) {
                let list = ohl_document::Block::List(vec![n.clone()]);
                self.document.blocks.insert(0, list);
                self.not_safe.push(n);
            }
        }
        self
    }
}

/// The Reports window.
#[derive(Default)]
pub struct ReportsWindow {
    /// Shown.
    pub open: bool,
    /// The report.
    pub kind: Kind,
    /// The circuits, routes and sections.
    pub scope: check_ui::Scope,
    /// The weather case of the points (an index in the model's cases).
    pub case: usize,
    /// The case set by the user (else the one shown when opened).
    case_set: bool,
    /// What the reports solved in several weather cases are asked.
    pub solves: Solves,
    /// The summary's options.
    pub options: SummaryOptions,
    /// The height limit, m, as typed (empty: none).
    pub limit: String,
    /// The clearance report of the radial check (else the vertical).
    pub radial: bool,
    /// The heights without the wires.
    pub no_wires: bool,
    /// The structure loads and the material with each structure on a printed
    /// page of its own.
    pub page_each: bool,
    /// The weather case of the wires (an index in the model's cases; none:
    /// the coldest without wind and ice).
    pub wire_case: Option<usize>,
    pub(crate) job: Job<Made>,
    /// Sections done in the run under way.
    done: Arc<AtomicUsize>,
    /// Sections in the run under way.
    total: usize,
    rows: check_ui::Stamp<(u64, usize, BTreeSet<String>)>,
    /// The table shown in the results (0: the main one, k: its k-th
    /// other).
    shown: usize,
    /// What a guide button or a file did.
    status: Option<(String, bool)>,
    /// Opened by another window for its report: made at once.
    pub start_when_shown: bool,
    /// *4 The project's notes*.
    pub notes: notes::NotesEdit,
    /// The document of several reports being put together.
    several: several::Several,
    /// The columns left out, by report (none: not read yet).
    left_out: Option<columns::LeftOut>,
}

/// The rule files of the project (those that exist): the clearance rules,
/// and the rule files of the checks' windows.
pub fn rule_files(model: &Model) -> Vec<CriteriaFile> {
    let mut out = Vec::new();
    if let Some(p) = &model.sources.rules {
        out.push(CriteriaFile {
            label: "Clearance rules".into(),
            path: p.clone(),
        });
    }
    for (label, name) in [
        ("Tension rules", "tension-rules.ohlr"),
        ("String rules", "string-rules.ohlr"),
        ("Internal clearance rules", "internal-rules.ohlr"),
        ("Lightning rules", "lightning-rules.ohlr"),
        ("Ice-shedding rules", "ice-shedding-rules.ohlr"),
    ] {
        let path = check_ui::project_rule_file(model, name);
        if path.exists() {
            out.push(CriteriaFile {
                label: label.into(),
                path,
            });
        }
    }
    out
}

/// The project's rule files ([`rule_files`]) read, by file name; and those
/// that do not read, each with why: a limit one of them gives is not known.
fn rule_sets(model: &Model) -> (Vec<(String, ohl_clearance::RuleSet)>, Vec<String>) {
    let (mut found, mut not_read) = (Vec::new(), Vec::new());
    for f in rule_files(model) {
        let name = f
            .path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        match ohl_clearance::RuleSet::load(&f.path) {
            Ok(set) => found.push((name, set)),
            Err(e) => not_read.push(format!("{} ({name}): {e}", f.label)),
        }
    }
    (found, not_read)
}

/// The `[aviation]` tables of the project's rule files, by file name; and
/// the files that do not read.
pub fn aviation_files(
    model: &Model,
) -> (Vec<(String, ohl_clearance::rules::Aviation)>, Vec<String>) {
    let (sets, not_read) = rule_sets(model);
    let found = sets
        .into_iter()
        .filter_map(|(name, set)| Some((name, set.aviation?)))
        .collect();
    (found, not_read)
}

/// The limits of the departure angles of the project's rule files.
fn departure_limits(model: &Model) -> ohl_reports::departure::Limits {
    let (sets, not_read) = rule_sets(model);
    let mut limits = ohl_reports::departure::Limits {
        not_read,
        ..Default::default()
    };
    for (name, set) in &sets {
        limits.add(name, &set.departure_limits);
    }
    limits
}

/// When the rule files of the project were written. Asked every frame: they
/// are not read for it.
fn rule_files_written(model: &Model) -> Vec<Option<std::time::SystemTime>> {
    let written = |f: CriteriaFile| std::fs::metadata(f.path).ok()?.modified().ok();
    rule_files(model).into_iter().map(written).collect()
}

/// The ground of the checks, with where it comes from.
pub(crate) fn ground_words(model: &Model) -> String {
    if let Some(unread) = crate::check_ground::unread(model) {
        return unread;
    }
    let mut words = match &model.check_surface {
        Some(n) => format!("surface {n} (the checks' surface)"),
        None if !model.ground_source.is_empty() => model.ground_source.clone(),
        None => crate::check_ground::of_checks(model).words,
    };
    let chosen = crate::check_ground::warning(model);
    let missing = crate::check_ground::missing_notes(model, [None], false);
    for note in chosen.into_iter().chain(missing) {
        words.push_str(" — ");
        words.push_str(&note);
    }
    words
}

/// The height limit as typed: none (empty), or a height, m.
pub fn parse_limit(text: &str) -> Result<Option<f64>, String> {
    let t = text.trim().trim_end_matches('m').trim();
    if t.is_empty() {
        return Ok(None);
    }
    match t.replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() && v > 0.0 => Ok(Some(v)),
        _ => Err(format!(
            "height limit \"{text}\": a height above 0, in m (or empty)"
        )),
    }
}

impl ReportsWindow {
    /// The document of several reports as it is written now.
    pub fn document(&self, model: &Model, checks: &Checks<'_>) -> Document {
        self.several.document(model, checks)
    }

    /// Opens the window; the weather case of the points first the one
    /// shown.
    pub fn show(&mut self, model: &Model, shown_case: usize) {
        self.open = true;
        if !self.case_set {
            self.case = shown_case.min(model.cases.len().saturating_sub(1));
        }
    }

    /// The sections taken, in the line's order (or why none).
    pub fn sections(&self, model: &Model) -> Result<Vec<String>, String> {
        let line = &model.line;
        let ids = self.scope.sections_on(model);
        let out: Vec<String> = line
            .sections
            .iter()
            .filter(|s| ids.contains(&s.id))
            .map(|s| s.id.clone())
            .collect();
        if out.is_empty() && (self.kind == Kind::Summary || self.kind.solves() || self.kind.lists())
        {
            return Err("no section taken (2 What it covers)".into());
        }
        Ok(out)
    }

    /// The weather case of the wires' heights: the one chosen, else the
    /// coldest without wind and ice, else none.
    pub fn wire_case(&self, model: &Model) -> Option<usize> {
        self.wire_case
            .filter(|k| *k < model.cases.len())
            .or_else(|| {
                let cases: Vec<ohl_weather::WeatherCase> =
                    model.cases.iter().map(|c| c.case.clone()).collect();
                ohl_reports::heights::highest_wire_case(&cases)
            })
    }

    /// Why it cannot run (none: it can).
    fn why_not(&self, model: &Model, checks: &Checks<'_>) -> Option<String> {
        if let Err(e) = parse_limit(&self.limit)
            && self.kind == Kind::Heights
        {
            return Some(e);
        }
        let last = |run: Option<Result<(), &String>>, what: &str, menu: &str| match run {
            None => Some(format!("no {what} check run yet ({menu})")),
            Some(Err(e)) => Some(format!("the last {what} check did not run: {e}")),
            Some(Ok(())) => None,
        };
        if self.kind == Kind::Wires {
            return last(
                checks.wires.map(|(r, _)| r.as_ref().map(|_| ())),
                "wire clearance",
                "Checks › Wire clearances",
            );
        }
        if self.kind == Kind::Galloping {
            return last(
                checks.galloping.map(|(r, _)| r.as_ref().map(|_| ())),
                "galloping",
                crate::galloping::MENU,
            );
        }
        if self.kind == Kind::ThermalLimit {
            return last(
                checks.limits.map(|(r, _)| r.limits.as_ref().map(|_| ())),
                "temperature limit",
                crate::thermal::MENU,
            );
        }
        if self.kind == Kind::DangerTrees {
            if let Some((VegetationRun { report: Ok(r), .. }, _)) = checks.vegetation
                && !r.placed
            {
                return Some(crate::vegetation_sites::NO_PLACES.into());
            }
            return last(
                checks
                    .vegetation
                    .map(|(r, _)| r.report.as_ref().map(|_| ())),
                "vegetation",
                danger_trees::MENU,
            );
        }
        if self.kind == Kind::Usage {
            return checks.usage.none().then(|| {
                "none of its checks run yet (Checks › Wire tensions, Strings, Structure loads)"
                    .to_owned()
            });
        }
        if self.kind == Kind::StructureLoads {
            return match checks.usage.structures {
                None => Some(format!("no structure loads run yet ({LOADS_MENU})")),
                Some((LoadsRun { usage: Err(e), .. }, _)) => Some(format!(
                    "the last run of the structure loads did not finish: {e}"
                )),
                Some(_) => None,
            };
        }
        if self.kind == Kind::Alignments {
            return (model.line.alignments.is_empty())
                .then(|| "the line has no alignment (Routes & alignments)".to_owned());
        }
        if self.kind.solves()
            && let Some(why) = self.why_no_solves(model, self.kind)
        {
            return Some(why);
        }
        if self.kind == Kind::DesignCode {
            return (checks.design_code.is_none())
                .then(|| format!("the table is not read yet ({DESIGN_CODE_MENU})"));
        }
        if self.kind == Kind::Internal {
            return last(
                checks.internal.map(|(r, _)| r.as_ref().map(|_| ())),
                "internal clearance",
                "Checks › Internal clearances",
            );
        }
        if self.kind == Kind::Clearances {
            let window = check_window(self.radial);
            return match checks.of(self.radial) {
                None => Some(format!(
                    "no {window} check run yet (Checks › Ground clearances)"
                )),
                Some((Err(e), _)) => Some(format!("the last {window} check did not run: {e}")),
                Some((Ok(_), _)) => None,
            };
        }
        self.sections(model).err()
    }

    /// What a report of `kind` is asked, besides the model
    /// ([`crate::revision::Asked`]): of the setup only what that report
    /// takes. The kind chosen is none of it: the report made stays shown,
    /// under its own name, until another is made.
    fn asked(&self, model: &Model, kind: Kind, checks: &Checks<'_>) -> crate::revision::Asked {
        let names = |k: Option<usize>| crate::revision::case_names(model, k);
        let a = crate::revision::Asked::nothing();
        // Made from a check: another run of it, or that it got out of date
        // itself (the points, its rules, its settings).
        let check = |run: (u64, u64), stale: bool| {
            crate::revision::Asked::nothing().the("the check it is made from", &(run, stale))
        };
        match kind {
            Kind::Summary => a
                .the("the scope", &self.scope)
                .the("the options", &self.options)
                .the("the weather case", &names(Some(self.case))),
            Kind::Heights => a
                .the("the scope", &self.scope)
                .the("the height limit", &parse_limit(&self.limit))
                .the("the rule files", &self.limit_files_written(model))
                .the(
                    "the wires' weather case",
                    &(!self.no_wires).then(|| names(self.wire_case(model))),
                ),
            Kind::Criteria => a,
            Kind::Clearances => {
                let run = if self.radial {
                    checks.runs.radial
                } else {
                    checks.runs.vertical
                };
                let last = checks.of(self.radial);
                check((run, 0), last.is_some_and(|c| c.1.is_some()))
                    .the("the clearance check chosen", &self.radial)
            }
            Kind::Wires => check(
                (checks.runs.wires, 0),
                checks.wires.is_some_and(|c| c.1.is_some()),
            ),
            Kind::Internal => check(
                (checks.runs.internal, 0),
                checks.internal.is_some_and(|c| c.1.is_some()),
            ),
            Kind::Galloping => check(
                (checks.runs.galloping, 0),
                checks.galloping.is_some_and(|c| c.1.is_some()),
            ),
            Kind::ThermalLimit => check(
                (checks.runs.limits, 0),
                checks.limits.is_some_and(|c| c.1.is_some()),
            )
            .the(
                "the method or the ambient cases of the thermal rating",
                &checks.limits.map(|(r, _)| (r.method, r.ambient)),
            ),
            Kind::DangerTrees => check(
                (checks.runs.vegetation, 0),
                checks.vegetation.is_some_and(|c| c.1.is_some()),
            )
            .the(
                "the grouping distance of the work sites",
                &checks.vegetation.map(|(r, _)| r.distance),
            ),
            Kind::DesignCode => check(
                checks.runs.design_code,
                checks.design_code.is_some_and(|t| t.outdated.is_some()),
            ),
            Kind::StructureLoads => check((checks.runs.usage[2], 0), checks.usage.stale()[2])
                .the("the options", &self.page_each),
            Kind::Usage => a.the(
                "the checks it is made from",
                &(checks.runs.usage, checks.usage.stale()),
            ),
            Kind::Alignments => a.the("the scope", &self.alignments_taken(model)),
            Kind::Material => a
                .the("the scope", &self.scope)
                .the("the options", &self.page_each)
                .the(
                    "the parts library",
                    &listed::library_written(model, crate::library::LibraryKind::Parts),
                ),
            Kind::WireData => a.the("the scope", &self.scope).the(
                "the wire library",
                &listed::library_written(model, crate::library::LibraryKind::Cables),
            ),
            Kind::Spans | Kind::Departure => a
                .the("the scope", &self.scope)
                .the(
                    "the weather cases",
                    &names_of(model, &self.cases_taken(model)),
                )
                .the("the conditions of the wires", &self.solves.conditions)
                .the(
                    "the sections' own calculation",
                    &(kind == Kind::Departure && self.solves.own),
                )
                .the(
                    "a rule file (limits of the departure angles)",
                    &(kind == Kind::Departure).then(|| rule_files_written(model)),
                )
                .the("the tick Use local conditions", &self.solves.local),
        }
    }

    /// When the rule files the height limit is looked for in were written
    /// (none: one is typed). Asked every frame: they are not read for it.
    fn limit_files_written(&self, model: &Model) -> Option<Vec<Option<std::time::SystemTime>>> {
        (parse_limit(&self.limit) == Ok(None)).then(|| rule_files_written(model))
    }

    /// What the report shown was made from that changed since, or was
    /// asked otherwise than the window is set now, in words (`None`:
    /// nothing, or no report).
    pub fn out_of_date(&self, model: &Model, checks: &Checks<'_>) -> Option<String> {
        let Some(Ok(made)) = &self.job.result else {
            return None;
        };
        self.job.out_of_date(model, made.kind.uses(), || {
            self.asked(model, made.kind, checks)
        })
    }

    /// Runs the report of the model as it is now, in the background.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context, checks: &Checks<'_>) {
        if self.job.must_wait(model) {
            return;
        }
        if self.why_not(model, checks).is_some() {
            return;
        }
        match self.kind {
            Kind::Clearances => return self.start_clearances(model, ctx, checks),
            Kind::Wires => return self.start_wires(model, ctx, checks),
            Kind::Internal => return self.start_internal(model, ctx, checks),
            Kind::Galloping => return self.start_galloping(model, ctx, checks),
            Kind::ThermalLimit => return self.start_limits(model, ctx, checks),
            Kind::DangerTrees => return self.start_danger_trees(model, ctx, checks),
            Kind::DesignCode => return self.start_design_code(model, ctx, checks),
            Kind::StructureLoads => return self.start_structure_loads(model, ctx, checks),
            Kind::Usage => return self.start_usage(model, ctx, checks),
            Kind::Alignments => return self.start_alignments(model, ctx, checks),
            Kind::Material => return self.start_material(model, ctx, checks),
            Kind::WireData => return self.start_wire_data(model, ctx, checks),
            Kind::Spans | Kind::Departure => return self.start_solves(model, ctx, checks),
            _ => {}
        }
        let kind = self.kind;
        let ids = self.sections(model).unwrap_or_default();
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let scope = self.scope.clone();
        let line = model.line.clone();
        let library = model.library.clone();
        let ground = model.ground_for_checks();
        let ground_words = ground_words(model);
        let title = ohl_reports::title_of(&line, "Line");
        let date = ohl_drawing::today();
        let options = self.options;
        // The limit: typed, else the rule files' [aviation] (the lowest).
        let (limit, limit_source, limits_not_read) = match parse_limit(&self.limit).ok().flatten() {
            Some(l) => (
                Some(l),
                "given in the Reports window".to_owned(),
                Vec::new(),
            ),
            None => {
                let (files, not_read) = aviation_files(model);
                match ohl_reports::heights::aviation_limit(&files) {
                    Some((l, words)) => (Some(l), words, not_read),
                    None => (None, String::new(), not_read),
                }
            }
        };
        // The wires' case (the heights): as solved now, else solved here.
        let wire_case = (kind == Kind::Heights && !self.no_wires)
            .then(|| self.wire_case(model))
            .flatten()
            .and_then(|k| model.cases.get(k))
            .cloned();
        // The structure types, for the equipment on them and their poles.
        let equipped = (model.types.as_ref())
            .filter(|_| kind == Kind::Heights && model.type_index.adds_to_heights())
            .map(|(types, _)| types.clone());
        // The case of the points: as solved now, else solved here.
        let case = model.cases.get(self.case).cloned();
        let weather: Vec<ohl_weather::WeatherCase> =
            model.cases.iter().map(|c| c.case.clone()).collect();
        let weather_source = model
            .sources
            .weather
            .as_ref()
            .map_or("the project's weather cases".into(), |p| {
                p.display().to_string()
            });
        let rules = rule_files(model);
        let load_cases = model.sources.load_cases.clone();
        let done = Arc::new(AtomicUsize::new(0));
        self.done = done.clone();
        self.total = ids.len();
        self.job.run_units = match kind {
            Kind::Summary => ids.len(),
            _ => 1,
        };
        let token = self.job.cancel_token();
        let asked = self.asked(model, self.kind, checks);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let g = ground.as_deref().map(|t| Ground {
                terrain: t,
                words: &ground_words,
            });
            // The scope's sections: solved alone, listed on the whole line.
            let on = RunOn::of(&copy, &scope, Reads::Own);
            drop(copy);
            let whole = on.checked().is_none();
            // The whole line's shapes, or the routes' worked on as drawn.
            // (With the sections that did not solve and why.)
            let solved = |c: &crate::model::Solved| {
                let shapes = (c.ready || on.solved(c).is_some())
                    .then(|| (c.shapes.clone(), c.unsolved.clone()));
                (c.case.clone(), shapes)
            };
            let wire_case = wire_case.map(|c| solved(&c));
            let case = case.map(|c| solved(&c));
            let crs = line.crs.clone();
            let made = match kind {
                Kind::Criteria => {
                    let inputs = ohl_reports::criteria::Inputs {
                        line: &line,
                        weather: &weather,
                        weather_source: &weather_source,
                        rule_files: &rules,
                        load_cases: load_cases.as_deref(),
                    };
                    let d = ohl_reports::criteria::document(&inputs, &title, &date);
                    let table = d.tables().next().cloned().unwrap_or_default();
                    Ok(Made {
                        kind,
                        verdict: ohl_reports::criteria::verdict(&inputs),
                        document: d,
                        table,
                        others: Vec::new(),
                        layers: None,
                        crs,
                        not_safe: ohl_reports::criteria::not_safe(&inputs),
                        notes: Vec::new(),
                    })
                }
                Kind::Heights => {
                    let mut h = ohl_reports::heights::heights(
                        &line,
                        (!whole)
                            .then_some(ids.as_slice())
                            .map(|ids| {
                                // The structures holding the sections.
                                let held: Vec<String> = line
                                    .sections
                                    .iter()
                                    .filter(|s| ids.contains(&s.id))
                                    .flat_map(|s| s.points.iter().map(|p| p.structure.clone()))
                                    .collect();
                                held
                            })
                            .as_deref(),
                        g,
                        limit,
                        &limit_source,
                    );
                    h.limits_not_read = limits_not_read;
                    if let Some(types) = &equipped {
                        let reading = ohl_loads::route_types::reading_types(&line);
                        ohl_reports::heights::add_types(&mut h, &reading, types);
                    }
                    if let (Some((c, solved)), Some(g)) = (wire_case, g) {
                        let (shapes, failed) = solved.unwrap_or_else(|| {
                            let s = on.exact_only(crate::model::Solved::new_memo(
                                on.line(&line),
                                &library,
                                c.clone(),
                            ));
                            (s.shapes, s.unsolved)
                        });
                        ohl_reports::heights::add_wires(
                            &mut h,
                            &line,
                            CaseShapes {
                                case: &c,
                                shapes: &shapes,
                                failed: &failed,
                            },
                            (!whole).then_some(ids.as_slice()),
                            g,
                            ohl_construction::default_threads(),
                        );
                    }
                    Ok(Made {
                        kind,
                        verdict: ohl_reports::heights::verdict(&h),
                        table: ohl_reports::heights::table(&h),
                        others: Vec::new(),
                        layers: Some(ohl_reports::gis::heights_layers(&h).into()),
                        not_safe: ohl_reports::heights::not_safe(&h),
                        notes: ohl_reports::heights::definitions(&h),
                        document: ohl_reports::heights::document(&h, &title, &date),
                        crs,
                    })
                }
                Kind::Clearances
                | Kind::Wires
                | Kind::Internal
                | Kind::Galloping
                | Kind::ThermalLimit
                | Kind::DangerTrees
                | Kind::DesignCode
                | Kind::Spans
                | Kind::Departure
                | Kind::StructureLoads
                | Kind::Usage
                | Kind::Alignments
                | Kind::Material
                | Kind::WireData => Err("made by its own start".into()),
                Kind::Summary => {
                    let solved = case.map(|(c, solved)| {
                        let (shapes, failed) = solved.unwrap_or_else(|| {
                            let s = on.exact_only(crate::model::Solved::new_memo(
                                on.line(&line),
                                &library,
                                c.clone(),
                            ));
                            (s.shapes, s.unsolved)
                        });
                        (c, shapes, failed)
                    });
                    let progress = |n: usize| done.store(n, Ordering::Relaxed);
                    let s = ohl_reports::summary::summary(
                        &ohl_reports::summary::Inputs {
                            line: &line,
                            library: &library,
                            sections: &ids,
                            case: solved.as_ref().map(|(case, shapes, failed)| CaseShapes {
                                case,
                                shapes,
                                failed,
                            }),
                            ground: g,
                        },
                        options,
                        &Run {
                            threads: ohl_construction::default_threads(),
                            cancel: Some(token),
                            progress: &progress,
                        },
                    );
                    let mut notes = ohl_reports::summary::definitions(&s);
                    notes.extend(
                        s.not_solved
                            .iter()
                            .map(|(id, why)| format!("{id}: not solved: {why}")),
                    );
                    for r in &s.sections {
                        if let Some(Err(e)) = &r.sagging {
                            notes.push(format!("{}: sagging data not made: {e}", r.id));
                        }
                        if let Some(Err(e)) = &r.length {
                            notes.push(format!("{}: wire length not made: {e}", r.id));
                        }
                    }
                    Ok(Made {
                        kind,
                        verdict: ohl_reports::summary::verdict(&s),
                        table: if s.case.is_some() {
                            ohl_reports::summary::spans_table(&s)
                        } else {
                            ohl_reports::summary::sections_table(&s)
                        },
                        others: Vec::new(),
                        layers: Some(ohl_reports::gis::summary_layers(&s).into()),
                        not_safe: ohl_reports::summary::not_safe(&s),
                        notes,
                        document: ohl_reports::summary::document(&s, &title, &date),
                        crs,
                    })
                }
            };
            made.map(|m| m.covering(on.notes()))
        });
    }

    /// The clearance report of the last check chosen, in the background
    /// (its findings as they are, its cross-sections drawn).
    fn start_clearances(&mut self, model: &Model, ctx: &egui::Context, checks: &Checks<'_>) {
        let Some((Ok(result), stale)) = checks.of(self.radial) else {
            return;
        };
        let result = result.clone();
        let stale = stale.map(str::to_owned);
        let measure = if self.radial {
            Measure::Radial
        } else {
            Measure::Vertical
        };
        let line = model.line.clone();
        let classes: Vec<(u8, String)> = model
            .scheme
            .classes
            .iter()
            .map(|c| (c.code, c.name.clone()))
            .collect();
        let title = ohl_reports::title_of(&line, "Line");
        let date = ohl_drawing::today();
        let source = format!(
            "Checks › Ground clearances › {}, its last run",
            check_window_title(self.radial)
        );
        self.done = Arc::new(AtomicUsize::new(0));
        self.total = result.cuts.len();
        self.job.run_units = result.cuts.len().max(1);
        let asked = self.asked(model, self.kind, checks);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let inp = ohl_reports::clearances::Inputs {
                line: &line,
                result: &result,
                measure,
                classes: &classes,
                source: &source,
            };
            let rows = ohl_reports::clearances::rows(&inp);
            let mut not_safe = ohl_reports::clearances::not_safe(&inp);
            let mut document = ohl_reports::clearances::document(&inp, &title, &date);
            said_stale(&mut not_safe, &mut document, stale.as_deref(), "Ground");
            let mut notes = ohl_reports::clearances::definitions(&inp);
            notes.extend(ohl_reports::clearances::notes(&inp));
            Ok(Made {
                kind: Kind::Clearances,
                verdict: ohl_reports::clearances::verdict(&inp),
                table: ohl_reports::clearances::table(&rows),
                others: Vec::new(),
                layers: Some(ohl_reports::gis::clearance_layers(&rows).into()),
                not_safe,
                notes,
                document,
                crs: line.crs.clone(),
            })
        });
    }

    /// The wire clearance report of the Clearances window's last run, in
    /// the background (its findings as they are, its cross-sections drawn).
    fn start_wires(&mut self, model: &Model, ctx: &egui::Context, checks: &Checks<'_>) {
        let Some((Ok(report), stale)) = checks.wires else {
            return;
        };
        let findings: Vec<ohl_reports::wire_clearances::Finding> =
            report.findings.iter().map(wire_finding).collect();
        let rules = report.rules.clone();
        let mut notes = report.neighbours.clone();
        notes.extend(report.notes.iter().cloned());
        let not_all = report.not_all_checked.clone();
        let cases = report.cases_words();
        let stale = stale.map(str::to_owned);
        let line = model.line.clone();
        let classes = class_names(model);
        let title = ohl_reports::title_of(&line, "Line");
        let date = ohl_drawing::today();
        let n = findings.iter().filter(|f| f.cut.is_some()).count();
        self.done = Arc::new(AtomicUsize::new(0));
        self.total = n;
        self.job.run_units = n.max(1);
        let asked = self.asked(model, self.kind, checks);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let inp = ohl_reports::wire_clearances::Inputs {
                line: &line,
                findings: &findings,
                rules: &rules,
                notes: &notes,
                not_all_checked: &not_all,
                classes: &classes,
                cases: &cases,
                source: "Checks › Wire clearances, its last run",
            };
            let rows = ohl_reports::wire_clearances::rows(&inp);
            let mut not_safe = ohl_reports::wire_clearances::not_safe(&inp);
            let mut document = ohl_reports::wire_clearances::document(&inp, &title, &date);
            said_stale(&mut not_safe, &mut document, stale.as_deref(), "Wire");
            let mut notes = ohl_reports::wire_clearances::definitions(&inp);
            notes.extend(ohl_reports::wire_clearances::notes(&inp));
            Ok(Made {
                kind: Kind::Wires,
                verdict: ohl_reports::wire_clearances::verdict(&inp),
                table: ohl_reports::wire_clearances::table(&rows),
                others: Vec::new(),
                layers: Some(ohl_reports::gis::wire_clearance_layers(&rows).into()),
                not_safe,
                notes,
                document,
                crs: line.crs.clone(),
            })
        });
    }

    /// The internal clearance report of the Internal clearances window's
    /// last run, in the background (its rows as they are, its views drawn).
    fn start_internal(&mut self, model: &Model, ctx: &egui::Context, checks: &Checks<'_>) {
        let Some((Ok(run), stale)) = checks.internal else {
            return;
        };
        let run = run.clone();
        let stale = stale.map(str::to_owned);
        let line = model.line.clone();
        let title = ohl_reports::title_of(&line, "Line");
        let date = ohl_drawing::today();
        self.done = Arc::new(AtomicUsize::new(0));
        self.total = run.views.len();
        self.job.run_units = run.views.len().max(1);
        let asked = self.asked(model, self.kind, checks);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let inp = ohl_reports::internal::Inputs {
                line: &line,
                report: &run.report,
                rules: &run.rules,
                views: &run.views,
                source: "Checks › Internal clearances, its last run",
            };
            let drawings = ohl_reports::internal::drawings(&inp);
            let mut not_safe = ohl_reports::internal::not_safe(&inp);
            let mut document = ohl_reports::internal::document(&inp, &title, &date);
            said_stale(&mut not_safe, &mut document, stale.as_deref(), "Internal");
            let mut notes = ohl_reports::internal::definitions(&inp);
            notes.extend(ohl_reports::internal::notes(&inp));
            Ok(Made {
                kind: Kind::Internal,
                verdict: ohl_reports::internal::verdict(&inp),
                table: ohl_reports::internal::table(&inp, &drawings),
                others: Vec::new(),
                layers: Some(ohl_reports::gis::internal_layers(&inp).into()),
                not_safe,
                notes,
                document,
                crs: line.crs.clone(),
            }
            .covering(run.report.notes.clone()))
        });
    }

    /// The report of the table of the load cases by a design code.
    ///
    /// Expected cost: milliseconds (its rows written out).
    fn start_design_code(&mut self, model: &Model, ctx: &egui::Context, checks: &Checks<'_>) {
        let Some(r) = checks.design_code else {
            return;
        };
        let made = Made {
            kind: Kind::DesignCode,
            document: r.document(
                &ohl_reports::title_of(&model.line, "Line"),
                &ohl_drawing::today(),
            ),
            table: r.table(),
            others: Vec::new(),
            layers: None,
            crs: model.line.crs.clone(),
            verdict: r.verdict(),
            not_safe: r.open(),
            notes: r.definitions(),
        };
        self.done = Arc::new(AtomicUsize::new(0));
        self.total = 1;
        self.job.run_units = 1;
        let asked = self.asked(model, self.kind, checks);
        self.job
            .start_at(ctx, model.revision(), asked, move || Ok(made));
    }

    /// The footer's words before Run: what a run computes and about how
    /// long (from the last run, else from the measured times).
    fn plan_words(&self, model: &Model, sections: usize, checks: &Checks<'_>) -> String {
        if matches!(self.kind, Kind::DesignCode | Kind::Usage) {
            return format!("{} — under a second (estimated)", self.kind.name());
        }
        if self.kind.solves() {
            let solves = self.solves_of(model, self.kind);
            let what = format!(
                "{}, each solved in {} (weather cases × conditions)",
                check_ui::count(sections, "section"),
                check_ui::count(solves, "case")
            );
            let units = (sections * solves).max(1);
            if self.job.estimate(units).is_some() {
                return check_ui::Plan::new(what, units).words(&self.job);
            }
            return format!(
                "{what} — {} (estimated)",
                check_ui::plan_duration(units as f64 * SECONDS_PER_SECTION_CASE)
            );
        }
        if self.kind == Kind::DangerTrees {
            // (A saved run holds no wires.)
            let kept = (checks.vegetation.as_ref())
                .is_some_and(|(r, _)| r.report.as_ref().is_ok_and(|r| r.wires.is_some()));
            if kept {
                return "A cross-section for each work site, on the wires of the check — \
                        under a second (estimated)"
                    .into();
            }
            let what = "The wires solved once more for the cross-sections (no points read)";
            if self.job.estimate(1).is_some() {
                return check_ui::Plan::new(what.to_owned(), 1).words(&self.job);
            }
            return format!("{what} — less than the check itself took");
        }
        if self.kind.takes_a_check() {
            let n = drawings(self.kind, self.radial, checks);
            let what = check_ui::count(
                n,
                if self.kind == Kind::StructureLoads {
                    "drawing"
                } else {
                    "cross-section"
                },
            );
            if self.job.estimate(n.max(1)).is_some() {
                return check_ui::Plan::new(what, n.max(1)).words(&self.job);
            }
            return format!(
                "{what} — {} (estimated)",
                check_ui::plan_duration(n as f64 * SECONDS_PER_DRAWING)
            );
        }
        if self.kind != Kind::Summary {
            return format!("{} — under a second (estimated)", self.kind.name());
        }
        let what = check_ui::count(sections, "section");
        let plan = check_ui::Plan::new(what.clone(), sections);
        if self.job.estimate(sections).is_some() {
            return plan.words(&self.job);
        }
        let threads = ohl_construction::default_threads() as f64;
        let per = SECONDS_PER_SECTION[0]
            + f64::from(u8::from(self.options.sagging)) * SECONDS_PER_SECTION[1]
            + f64::from(u8::from(self.options.wire_lengths)) * SECONDS_PER_SECTION[2];
        let solve = match model.cases.get(self.case) {
            Some(c) if !c.ready && model.working_on().is_some() => {
                sections as f64 * SECONDS_PER_SOLVE
            }
            Some(c) if !c.ready => model.line.sections.len() as f64 * SECONDS_PER_SOLVE,
            _ => 0.0,
        };
        format!(
            "{what} — {} (estimated)",
            check_ui::plan_duration(sections as f64 * per / threads + solve)
        )
    }

    /// The window, when open; `checks` the clearance checks' last
    /// results (the clearance report's).
    pub fn ui(&mut self, ctx: &egui::Context, model: &Model, checks: &Checks<'_>) {
        if !self.open {
            return;
        }
        self.job.poll();
        let mut open = true;
        let mut run = false;
        let why = self.why_not(model, checks);
        let sections = self.sections(model);
        let stale = self.out_of_date(model, checks);
        let mut guide: Option<&'static str> = None;
        help::window(
            ctx,
            crate::dockable::Panel::Reports,
            crate::dockable::Panel::Reports.name(),
            [980.0, 720.0],
            &mut open,
            |ui| {
                if let Some(what) = &stale {
                    run |= crate::revision::banner(ui, what, !self.job.running());
                }
                let made = match &self.job.result {
                    Some(Ok(m)) => Some(m.table.rows.len()),
                    _ => None,
                };
                let tab = check_ui::tabs(
                    ui,
                    WINDOW,
                    made,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, WINDOW, |ui| {
                        guide = guide.or(check_ui::section_help(
                            ui,
                            1,
                            "Report",
                            Some(anchors::REPORT),
                            Some(REPORT_HELP),
                        ));
                        ui.horizontal_wrapped(|ui| {
                            for k in Kind::ALL {
                                ui.radio_value(&mut self.kind, k, k.name())
                                    .on_hover_text(k.words());
                            }
                        });
                        ui.label(egui::RichText::new(self.kind.words()).small().weak());
                        ui.separator();
                        guide = guide.or(check_ui::section_help(
                            ui,
                            2,
                            "What it covers",
                            Some(anchors::SCOPE),
                            Some(SCOPE_HELP),
                        ));
                        if self.kind == Kind::Criteria {
                            ui.label(
                                egui::RichText::new("The criteria report is the whole line's.")
                                    .small()
                                    .weak(),
                            );
                        } else if self.kind.takes_a_check() {
                            self.checks_ui(ui, checks);
                        } else if self.kind.solves() {
                            self.cases_ui(ui, model);
                            if let Err(e) = &sections {
                                ui.colored_label(
                                    ui.visuals().warn_fg_color,
                                    egui::RichText::new(e).small(),
                                );
                            }
                        } else if self.kind == Kind::Alignments {
                            check_ui::ScopePicker::new(WINDOW, &model.line)
                                .route_of(model, check_ui::Others::Ticked)
                                .wires(&mut self.scope, false)
                                .ui(ui);
                            let n = self
                                .alignments_taken(model)
                                .map_or(model.line.alignments.len(), |a| a.len());
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} taken (by route and alignment; the circuits do not \
                                     matter)",
                                    check_ui::count(n, "alignment")
                                ))
                                .small()
                                .weak(),
                            );
                        } else {
                            let names: Vec<String> =
                                model.cases.iter().map(|c| c.case.name.clone()).collect();
                            let before = self.case;
                            let mut k = self.wire_case(model).unwrap_or(0);
                            let wire_before = k;
                            let picker = check_ui::ScopePicker::new(WINDOW, &model.line)
                                .route_of(model, check_ui::Others::Ticked)
                                .wires(&mut self.scope, true);
                            if self.kind == Kind::Summary && !names.is_empty() {
                                picker
                                    .cases(check_ui::Cases::One(&names, &mut self.case))
                                    .ui(ui);
                            } else if self.kind == Kind::Heights
                                && !self.no_wires
                                && !names.is_empty()
                            {
                                picker.cases(check_ui::Cases::One(&names, &mut k)).ui(ui);
                                if k != wire_before {
                                    self.wire_case = Some(k);
                                }
                            } else {
                                picker.ui(ui);
                            }
                            self.case_set |= self.case != before;
                            match &sections {
                                Ok(ids) => {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} taken",
                                            check_ui::count(ids.len(), "section")
                                        ))
                                        .small()
                                        .weak(),
                                    );
                                }
                                Err(e) => {
                                    ui.colored_label(
                                        ui.visuals().warn_fg_color,
                                        egui::RichText::new(e).small(),
                                    );
                                }
                            }
                        }
                        ui.separator();
                        guide = guide.or(check_ui::section_help(
                            ui,
                            3,
                            "Options",
                            Some(anchors::OPTIONS),
                            Some(OPTIONS_HELP),
                        ));
                        self.options_ui(ui);
                        ui.separator();
                        guide = guide.or(check_ui::section_help(
                            ui,
                            4,
                            "The project's notes",
                            Some(anchors::NOTES),
                            Some(NOTES_HELP),
                        ));
                        self.notes.ui(ui, model);
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, WINDOW, |ui| {
                        guide = guide.or(help::heading(ui, "The report", anchors::RESULTS));
                        self.results_ui(ui, model, checks);
                    }),
                }
                if let Some((s, bad)) = &self.status {
                    let color = if *bad {
                        ui.visuals().error_fg_color
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    ui.colored_label(color, egui::RichText::new(s).small());
                }
                help::footer(ui, WINDOW, |ui| {
                    let running = self.job.elapsed().map(|t| {
                        check_ui::Progress::of(t, self.done.load(Ordering::Relaxed), self.total)
                    });
                    // (A report of a check's run takes that run's scope.)
                    let covers = !self.kind.takes_a_check();
                    let info = match (&sections, self.kind) {
                        (_, k) if k.takes_a_check() => Some(self.plan_words(model, 0, checks)),
                        (Ok(ids), _) => Some(self.plan_words(model, ids.len(), checks)),
                        _ => None,
                    };
                    let f = check_ui::RunFooter {
                        running,
                        why_not: why.clone(),
                        hover: "Make the report from the line as it is now (sections side by \
                                side on half the computer's threads)",
                        scope: covers
                            .then(|| {
                                check_ui::others_beside_run(
                                    ui.ctx(),
                                    WINDOW,
                                    model,
                                    &self.scope,
                                    true,
                                )
                            })
                            .flatten(),
                        info,
                        stop: None,
                    };
                    let solves = self.kind.solves();
                    let action = check_ui::run_footer(ui, f, |ui| {
                        if solves {
                            self.local_ui(ui, model);
                        }
                    });
                    match action {
                        check_ui::Action::Run => run = true,
                        check_ui::Action::Stop => self.job.stop(),
                        check_ui::Action::None => {}
                    }
                });
            },
        );
        if let Some(anchor) = guide {
            self.status = match crate::help::open_section(GUIDE, anchor) {
                Ok(_) => None,
                Err(e) => Some((format!("The user guide did not open: {e}"), true)),
            };
        }
        run |= std::mem::take(&mut self.start_when_shown);
        if run && why.is_none() {
            self.start(model, ctx, checks);
        }
        self.open = open;
    }

    /// *2 What it covers* of the clearance report: which check's last
    /// run, and how it stands.
    fn checks_ui(&mut self, ui: &mut egui::Ui, checks: &Checks<'_>) {
        if self.kind != Kind::Clearances {
            let (words, bad) = last_run_words(self.kind, checks);
            let colour = if bad {
                help::note_colour(ui, &words)
            } else {
                ui.visuals().weak_text_color()
            };
            ui.colored_label(colour, egui::RichText::new(words).small());
            return;
        }
        ui.horizontal(|ui| {
            for radial in [false, true] {
                let name = check_window_title(radial);
                ui.radio_value(&mut self.radial, radial, name)
                    .on_hover_text(format!(
                        "The findings of the last run of Checks › Ground clearances › {name}…"
                    ));
            }
        });
        let (words, bad) = match checks.of(self.radial) {
            None => (
                format!(
                    "Not run yet: run Checks › Ground clearances › {}… first.",
                    check_window_title(self.radial)
                ),
                true,
            ),
            Some((Err(e), _)) => (format!("Its last run did not finish: {e}"), true),
            Some((Ok(r), stale)) => {
                let mut w = format!(
                    "Its last run: {} — {} to draw (the check's own rules, wind, circuits and \
                     routes, as its window shows them).",
                    if r.zone.findings.is_empty() {
                        "every span clear".to_owned()
                    } else {
                        format!(
                            "{} below a rule",
                            check_ui::count(r.zone.findings.len(), "span")
                        )
                    },
                    check_ui::count(r.cuts.len(), "cross-section")
                );
                if let Some(what) = stale {
                    w.push_str(&format!(
                        " Out of date: {what} changed since — run it again."
                    ));
                }
                (w, stale.is_some())
            }
        };
        let colour = if bad {
            ui.visuals().warn_fg_color
        } else {
            ui.visuals().weak_text_color()
        };
        ui.colored_label(colour, egui::RichText::new(words).small());
    }

    /// *3 Options*: the summary's parts, the height limit.
    fn options_ui(&mut self, ui: &mut egui::Ui) {
        match self.kind {
            Kind::Galloping => {
                ui.label(
                    egui::RichText::new(
                        "No options: the check's own settings (its window). Cross-sections: the \
                         worst 1000 pairs closer than required and the nearest of each method.",
                    )
                    .small()
                    .weak(),
                );
            }
            Kind::ThermalLimit => {
                ui.label(
                    egui::RichText::new(
                        "No options: the search's own settings, the method and the ambient cases \
                         of its window. Cross-sections: the 1000 lowest limits.",
                    )
                    .small()
                    .weak(),
                );
            }
            Kind::DangerTrees => {
                ui.label(
                    egui::RichText::new(
                        "No options: the check's own settings and the grouping distance of its \
                         window. Cross-sections: the worst point of each site, at most 1000.",
                    )
                    .small()
                    .weak(),
                );
            }
            Kind::Clearances | Kind::Wires => {
                ui.label(
                    egui::RichText::new(
                        "No options: the check's own settings (its window). Cross-sections: \
                         the worst 1000 findings below a rule and each rule's lowest.",
                    )
                    .small()
                    .weak(),
                );
            }
            Kind::DesignCode => {
                ui.label(
                    egui::RichText::new("No options: the table as its window has it.")
                        .small()
                        .weak(),
                );
            }
            Kind::Usage => {
                ui.label(
                    egui::RichText::new("No options: the checks' own settings (their windows).")
                        .small()
                        .weak(),
                );
            }
            Kind::Spans | Kind::Departure => self.conditions_ui(ui),
            Kind::Internal => {
                ui.label(
                    egui::RichText::new(
                        "No options: the check's own settings (its window). Views: the worst \
                         1000 parts below a rule and each rule's lowest.",
                    )
                    .small()
                    .weak(),
                );
            }
            Kind::Summary => {
                ui.checkbox(&mut self.options.sagging, "Sagging data")
                    .on_hover_text(
                        "Per section the section window's Sagging panel at its stringing \
                         temperature (about 2 ms per section)",
                    );
                ui.checkbox(&mut self.options.wire_lengths, "Wire lengths")
                    .on_hover_text(
                        "Per section the cut lengths of the bill of materials (about 2 ms per \
                         section)",
                    );
            }
            Kind::Heights => {
                let mut wires = !self.no_wires;
                ui.checkbox(&mut wires, "Wires' height above the ground")
                    .on_hover_text(
                        "Each span's wire at its highest above the ground under it, in the \
                         weather case chosen (2 What it covers; by default the coldest without \
                         wind and ice, where the wires hang highest), flagged above the limit \
                         too. About 0.03 ms per span on one thread, the sections side by side \
                         (measured: 0.7 s for 100 000 spans on 5 threads); the case is solved \
                         first when it is not solved yet.",
                    );
                self.no_wires = !wires;
                ui.horizontal(|ui| {
                    ohl_ui::tool_window::label(
                        ui,
                        "Height limit (m)",
                        "The height above the ground above which a structure or a wire is \
                         flagged (aviation marking), from the rules that apply to the line; \
                         empty: the lowest [aviation] limit of the project's rule files, if one \
                         gives it; else not checked",
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.limit)
                            .hint_text("none: not checked")
                            .desired_width(120.0),
                    );
                });
                if let Err(e) = parse_limit(&self.limit) {
                    ui.colored_label(ui.visuals().warn_fg_color, egui::RichText::new(e).small());
                }
            }
            Kind::Material | Kind::StructureLoads => self.page_each_ui(ui),
            Kind::Criteria | Kind::Alignments | Kind::WireData => {
                ui.label(egui::RichText::new("No options.").small().weak());
            }
        }
    }

    /// The Results tab: the verdict, what is not on the safe side, the
    /// notes, the files, the main table.
    fn results_ui(&mut self, ui: &mut egui::Ui, model: &Model, checks: &Checks<'_>) {
        self.several_ui(ui, model, checks);
        let not_added = self.why_not_added(model, checks);
        let mut add = false;
        let kind = match &self.job.result {
            Some(Ok(m)) => m.kind,
            _ => self.kind,
        };
        let mut left = self.left_out(ui.ctx(), kind);
        let mut chosen = false;
        let m = match &self.job.result {
            None => {
                ui.label(egui::RichText::new("No report yet: Run at the bottom.").weak());
                return;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e);
                return;
            }
            Some(Ok(m)) => m,
        };
        check_ui::judged(ui, m.judged(), &format!("{}: {}", m.kind.name(), m.verdict));
        // Not on the safe side: always written (check pages' §6).
        let others: Vec<String> = (m.notes.iter())
            .filter(|n| !m.not_safe.contains(n))
            .cloned()
            .collect();
        let all = [&m.not_safe[..], &others[..]].concat();
        check_ui::notes_in_sight(ui, WINDOW, &all);
        check_ui::warnings_in_sight(ui, &m.not_safe);
        check_ui::rest_fold(ui, WINDOW, &others);
        ui.horizontal(|ui| {
            if ui
                .button("Printable page (HTML)…")
                .on_hover_text(
                    "The whole report as one page: open it in a web browser to print it or \
                     save it as PDF",
                )
                .clicked()
            {
                let page = Page {
                    notes: self.notes.printed(model),
                    left_out: left.clone(),
                };
                self.status = save(m, Export::Html, &page);
            }
            let gis = m.layers.is_some();
            let none = "This report has no points or lines";
            if ui
                .add_enabled(gis, egui::Button::new("KML…"))
                .on_hover_text("Its points and lines for Google Earth and GIS (WGS84)")
                .on_disabled_hover_text(none)
                .clicked()
            {
                self.status = save(m, Export::Kml, &Page::default());
            }
            if ui
                .add_enabled(gis, egui::Button::new("Shapefiles…"))
                .on_hover_text("Its points and lines as zipped shapefiles (the line's coordinates)")
                .on_disabled_hover_text(none)
                .clicked()
            {
                self.status = save(m, Export::Shapefiles, &Page::default());
            }
            ui.separator();
            add = ui
                .add_enabled(
                    not_added.is_none(),
                    egui::Button::new("Add to the document"),
                )
                .on_hover_text(
                    "Several reports in one printable page with its contents: add each one as it \
                     is made; the document is over the results",
                )
                .on_disabled_hover_text(not_added.unwrap_or_default())
                .clicked();
        });
        ui.horizontal(|ui| chosen = columns::menu(ui, &m.document, &mut left));
        // (Another report's table, or none of that number: the main one.)
        if self.shown > m.others.len() {
            self.shown = 0;
        }
        if !m.others.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Table");
                ui.radio_value(&mut self.shown, 0, "main")
                    .on_hover_text("The report's main table");
                for (k, (name, t)) in m.others.iter().enumerate() {
                    ui.radio_value(&mut self.shown, k + 1, *name)
                        .on_hover_text(check_ui::count(t.len(), "row"));
                }
            });
        }
        let stamp = (self.rows).of((self.job.generation, self.shown, left.clone()));
        let rows = TableRows(match self.shown.checked_sub(1) {
            None => m.table.reading(&left),
            Some(k) => m.others[k].1.reading(&left),
        });
        let flag = (rows.0.flag_column).then(|| Col::text(ohl_document::FLAG_COLUMN));
        let cols: Vec<Col> = flag
            .into_iter()
            .chain(rows.0.columns.iter().map(|c| {
                if c.numeric {
                    Col::num(c.name.clone())
                } else {
                    Col::text(c.name.clone())
                }
            }))
            .collect();
        // Each table of each report its own: its columns' widths and what it
        // is sorted by are not another's.
        let id = format!("report-table-{}-{}", kind.stem(), self.shown);
        check_ui::ResultTable::new(&id, cols)
            .rows_read(&rows, stamp)
            .no_filter()
            .csv("report.csv")
            .ui(ui);
        if chosen {
            self.leave_out(ui.ctx(), kind, left);
        }
        if add {
            self.add_shown(model, checks);
        }
    }
}

/// The names of the weather cases `cases` of the model.
fn names_of(model: &Model, cases: &[usize]) -> Vec<String> {
    crate::revision::case_names(model, cases.iter().copied())
}

/// A file of the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Export {
    Html,
    Kml,
    Shapefiles,
}

/// How the printable page is written.
#[derive(Debug, Default)]
struct Page {
    /// The project's notes on its first page (empty: none).
    notes: String,
    /// The columns left out of its tables.
    left_out: BTreeSet<String>,
}

/// The name proposed for a file of the report; an error where it cannot
/// be written.
fn export_name(m: &Made, what: Export) -> Result<String, String> {
    let stem = m.kind.stem();
    if m.layers.is_none() && !matches!(what, Export::Html) {
        return Err("this report has no points or lines".into());
    }
    Ok(match what {
        Export::Html => format!("{stem}.html"),
        Export::Kml => {
            ohl_reports::gis::to_wgs84(&m.crs)?;
            format!("{stem}.kml")
        }
        Export::Shapefiles => format!("{stem}-shapefiles.zip"),
    })
}

/// Writes a file of the report to `path`; its points and lines one after
/// the other, not held (2026-12-28).
fn export_to(m: &Made, what: Export, page: &Page, path: &std::path::Path) -> Result<(), String> {
    let layers = || {
        (m.layers.as_ref())
            .map(Layers::written)
            .ok_or("this report has no points or lines")
    };
    match what {
        Export::Html => {
            let mut d = m.document.clone();
            d.leave_out(&page.left_out);
            std::fs::write(path, d.html_with_notes(&page.notes))
                .map_err(|e| format!("{}: {e}", path.display()))
        }
        Export::Kml => ohl_reports::gis::write_kml(
            path,
            &layers()?,
            &m.crs,
            &m.document.title,
            &format!("{} — {}", m.document.what, m.document.date),
        ),
        Export::Shapefiles => ohl_reports::gis::write_shapefiles(path, &layers()?, &m.crs),
    }
}

/// Saves a file of the report where the user says.
fn save(m: &Made, what: Export, page: &Page) -> Option<(String, bool)> {
    let name = match export_name(m, what) {
        Ok(n) => n,
        Err(e) => return Some((e, true)),
    };
    crate::job::save_file(&name, |path| export_to(m, what, page, path))
}

/// "vertical clearance", "radial clearance".
fn check_window(radial: bool) -> &'static str {
    if radial {
        "radial clearance"
    } else {
        "vertical clearance"
    }
}

/// "Vertical clearances", "Radial clearances".
fn check_window_title(radial: bool) -> &'static str {
    if radial {
        "Radial clearances"
    } else {
        "Vertical clearances"
    }
}

/// The check of `window` out of date (`stale`: what changed since) said
/// first among what is not checked, in the window and on the page directly
/// under the head line, which no longer holds.
fn said_stale(
    not_safe: &mut Vec<String>,
    document: &mut Document,
    stale: Option<&str>,
    window: &str,
) {
    use ohl_document::Block;
    let Some(changed) = stale else { return };
    let words = ohl_reports::out_of_date(
        "the clearances",
        &format!("Checks › {window} clearances"),
        changed,
    );
    not_safe.insert(0, words.clone());
    document.not_all_checked();
    let blocks = &mut document.blocks;
    let under = 1
        + (blocks.iter())
            .position(|b| matches!(b, Block::Verdict(..)))
            .unwrap_or(0);
    match blocks.get_mut(under) {
        Some(Block::List(l)) => l.insert(0, words),
        _ => blocks.insert(under.min(blocks.len()), Block::List(vec![words])),
    }
}

/// The LiDAR classes' names of the model: (class, name).
fn class_names(model: &Model) -> Vec<(u8, String)> {
    model
        .scheme
        .classes
        .iter()
        .map(|c| (c.code, c.name.clone()))
        .collect()
}

/// A finding of the Clearances window as the wire clearance report takes
/// it (as it is: nothing computed again).
pub fn wire_finding(f: &crate::clearance::Finding) -> ohl_reports::wire_clearances::Finding {
    use crate::selection::Selection;
    let wire = |s: &Selection| match s {
        Selection::Span { section, span } => (section.clone(), *span),
        Selection::Jumper(j) => (format!("jumper:{j}"), 0),
        other => (other.describe(), 0),
    };
    let shaped = |(section, span): (String, usize), other: bool| {
        (crate::clearance::in_shape(section, other), span)
    };
    ohl_reports::wire_clearances::Finding {
        rule: f.rule.clone(),
        measure: f.measure.to_owned(),
        // (A jumper's other shape said, as `ohl report wires` names it.)
        wire: shaped(wire(&f.wire), f.other_shape[0]),
        other: f.other.as_ref().map(|o| shaped(wire(o), f.other_shape[1])),
        case: f.case.clone(),
        distance: f.distance,
        required: f.required,
        at: f.at,
        target: f.target,
        class: f.class,
        count: Some(f.count),
        band: f.band,
        positions: f.positions,
        cut: f.cut.as_deref().cloned(),
    }
}

/// The cross-sections (views) a report from a check would draw.
fn drawings(kind: Kind, radial: bool, checks: &Checks<'_>) -> usize {
    match kind {
        Kind::Clearances => match checks.of(radial) {
            Some((Ok(r), _)) => r.cuts.len(),
            _ => 0,
        },
        Kind::Wires => match checks.wires {
            Some((Ok(r), _)) => r.findings.iter().filter(|f| f.cut.is_some()).count(),
            _ => 0,
        },
        Kind::Internal => match checks.internal {
            Some((Ok(r), _)) => r.views.len(),
            _ => 0,
        },
        Kind::Galloping => match checks.galloping {
            Some((Ok(r), _)) => r.rows.iter().filter(|p| p.cut.is_some()).count(),
            _ => 0,
        },
        Kind::ThermalLimit => checks
            .limits
            .map_or(0, |(r, _)| r.run.drawn.iter().flatten().count()),
        Kind::StructureLoads => (checks.usage.structures)
            .map_or(0, |(l, _)| ohl_reports::structure_loads::drawings(l.loads)),
        _ => 0,
    }
}

/// *2 What it covers* of the wire and internal clearance reports: the
/// last run, how it stands (and whether it is out of date).
fn last_run_words(kind: Kind, checks: &Checks<'_>) -> (String, bool) {
    if kind == Kind::Usage {
        return checks.usage.words();
    }
    if kind == Kind::StructureLoads {
        return match checks.usage.structures {
            None => (format!("Not run yet: run {LOADS_MENU}… first."), true),
            Some((LoadsRun { usage: Err(e), .. }, _)) => {
                (format!("Its last run did not finish: {e}"), true)
            }
            Some((l, stale)) => {
                let mut w = format!(
                    "The last run of {LOADS_MENU}: {} — {} to draw (the structures, load cases \
                     and settings of its window).",
                    check_ui::count(l.loads.len(), "load case"),
                    check_ui::count(drawings(kind, false, checks), "drawing")
                );
                if let Some(what) = stale {
                    w.push_str(&format!(
                        " Out of date: {what} changed since — run it again."
                    ));
                }
                (w, stale.is_some())
            }
        };
    }
    if kind == Kind::DesignCode {
        return match checks.design_code {
            None => (
                format!("Not read yet: open {DESIGN_CODE_MENU}… first."),
                true,
            ),
            Some(r) => (r.verdict(), !r.passes()),
        };
    }
    let (menu, run, stale) = match kind {
        Kind::Wires => (
            "Checks › Wire clearances",
            checks.wires.map(|(r, _)| {
                r.as_ref().map(|r| {
                    format!(
                        "{} — {} to draw",
                        if r.findings.is_empty() && !r.not_all_checked.is_empty() {
                            "NOT ALL CHECKED, none below a rule among what was".to_owned()
                        } else if r.findings.is_empty() && r.rules.is_empty() {
                            "nothing within reach of the rules".to_owned()
                        } else if r.findings.is_empty() {
                            "every wire keeps its rules".to_owned()
                        } else {
                            format!(
                                "{} below a rule",
                                check_ui::count(r.findings.len(), "clearance")
                            )
                        },
                        check_ui::count(drawings(kind, false, checks), "cross-section")
                    )
                })
            }),
            checks.wires.and_then(|(_, s)| s),
        ),
        Kind::Galloping => (
            crate::galloping::MENU,
            checks.galloping.map(|(r, _)| {
                r.as_ref().map(|r| {
                    format!(
                        "{} closer than required — {} to draw",
                        check_ui::count(r.below(), "pair"),
                        check_ui::count(drawings(kind, false, checks), "cross-section")
                    )
                })
            }),
            checks.galloping.and_then(|(_, s)| s),
        ),
        Kind::ThermalLimit => (
            crate::thermal::MENU,
            checks.limits.map(|(r, _)| {
                r.limits.as_ref().map(|l| {
                    format!(
                        "{} searched — {} to draw",
                        check_ui::count(l.len(), "section"),
                        check_ui::count(drawings(kind, false, checks), "cross-section")
                    )
                })
            }),
            checks.limits.and_then(|(_, s)| s),
        ),
        Kind::DangerTrees => (
            danger_trees::MENU,
            checks
                .vegetation
                .map(|(r, _)| r.report.as_ref().map(|x| r.words(x))),
            checks.vegetation.and_then(|(_, s)| s),
        ),
        _ => (
            "Checks › Internal clearances",
            checks.internal.map(|(r, _)| {
                r.as_ref().map(|r| {
                    let below = r.report.failures().count();
                    format!(
                        "{} — {} to draw",
                        if below == 0 && r.report.left_out() > 0 {
                            "NOT ALL CHECKED, no part below a rule among what was".to_owned()
                        } else if below == 0 && r.report.rows.is_empty() {
                            "no part with a rule".to_owned()
                        } else if below == 0 {
                            "every part keeps its distance".to_owned()
                        } else {
                            format!("{} below a rule", check_ui::count(below, "part"))
                        },
                        check_ui::count(r.views.len(), "view")
                    )
                })
            }),
            checks.internal.and_then(|(_, s)| s),
        ),
    };
    match run {
        None => (format!("Not run yet: run {menu}… first."), true),
        Some(Err(e)) => (format!("Its last run did not finish: {e}"), true),
        Some(Ok(w)) => {
            let mut w = format!(
                "The last run of {menu}: {w} (the check's own rules, cases, circuits and \
                 routes, as its window shows them)."
            );
            if let Some(what) = stale {
                w.push_str(&format!(
                    " Out of date: {what} changed since — run it again."
                ));
            }
            (w, stale.is_some())
        }
    }
}

/// The rows of a document's table (numbers kept as written), each with its
/// flag in words first where no column says it, made one at a time.
struct TableRows<'a>(Reading<'a>);

impl TableRows<'_> {
    /// The cell of a row holding `text` in column `c` of the table.
    fn of_table(&self, text: Cow<'_, str>, c: usize, flag: Flag) -> Cell {
        let cell = match text.parse::<f64>() {
            Ok(v) if self.0.columns[c].numeric => {
                Cell::num(Some(v), text.split_once('.').map_or(0, |(_, d)| d.len()))
            }
            _ => Cell::text(text),
        };
        cell.bad(flag == Flag::Beyond).open(flag.is_set())
    }

    /// A row's flag in words.
    fn of_flag(flag: Flag) -> Cell {
        Cell::text(flag.words())
            .bad(flag == Flag::Beyond)
            .open(flag.is_set())
    }
}

impl ReadRows for TableRows<'_> {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn row(&self, k: usize) -> check_ui::Row {
        let flag = self.0.flag(k);
        let said = self.0.flag_column.then(|| Self::of_flag(flag));
        let texts = self.0.cells(k).into_iter().enumerate();
        let cells = said
            .into_iter()
            .chain(texts.map(|(c, text)| self.of_table(text, c, flag)));
        check_ui::Row::new(cells.collect(), flag.is_set())
    }

    fn cell(&self, k: usize, column: usize) -> Option<Cell> {
        let flag = self.0.flag(k);
        if self.0.flag_column && column == 0 {
            return Some(Self::of_flag(flag));
        }
        let c = column - usize::from(self.0.flag_column);
        Some(self.of_table(self.0.cell(k, c)?, c, flag))
    }

    fn violation(&self, k: usize) -> bool {
        self.0.flag(k).is_set()
    }
}

/// Asserts that every table of the report is read as when its rows were all
/// made and held (before 2026-12-28): each cell's text, sorting key and
/// colour, whole and without a column; what *Only violations*, a search and
/// a sort by every column show; and *Export CSV…*.
#[cfg(test)]
pub fn assert_read_as_held(m: &Made) {
    use crate::result_rows::{Order, RowsOf, csv_to};
    fn held_rows(t: &Table) -> Vec<check_ui::Row> {
        let say = t.wants_flag_column();
        t.rows
            .iter()
            .map(|(cells, flag)| {
                let said = say.then(|| Cell::text(flag.words()));
                let shown = cells
                    .iter()
                    .zip(&t.columns)
                    .map(|(c, col)| match c.parse::<f64>() {
                        Ok(v) if col.numeric => {
                            Cell::num(Some(v), c.split_once('.').map_or(0, |(_, d)| d.len()))
                        }
                        _ => Cell::text(c),
                    });
                check_ui::Row::new(
                    said.into_iter()
                        .chain(shown)
                        .map(|c| c.bad(*flag == Flag::Beyond).open(flag.is_set()))
                        .collect(),
                    flag.is_set(),
                )
            })
            .collect()
    }
    let text = |rows: &RowsOf<'_>, order: &Order| {
        let mut out = Vec::new();
        csv_to(rows, order, &["a", "b"], &[], &mut out).unwrap();
        String::from_utf8(out).unwrap()
    };
    let main = Sheet::Held(m.table.clone());
    for sheet in std::iter::once(&main).chain(m.others.iter().map(|o| &o.1)) {
        // (All its text, as the table held it.)
        let whole = sheet.reading(&BTreeSet::new());
        let mut table = Table::new(whole.columns.iter().map(|c| (*c).clone()).collect());
        table.says = sheet.held().is_some_and(|t| t.says);
        for k in 0..whole.len() {
            let cells = (0..whole.columns.len()).filter_map(|c| whole.cell(k, c));
            table.row_flagged(cells.map(|c| c.into_owned()).collect(), whole.flag(k));
        }
        let second: BTreeSet<String> = (table.columns.get(1).iter())
            .map(|c| c.name.clone())
            .collect();
        for left in [BTreeSet::new(), second] {
            let held = held_rows(&table.without(&left));
            let read = TableRows(sheet.reading(&left));
            assert_eq!(read.count(), held.len());
            for (k, want) in held.iter().enumerate() {
                let own = read.row(k);
                assert_eq!(format!("{own:?}"), format!("{want:?}"));
            }
            let columns = held.first().map_or(0, |r| r.cells.len());
            let word = held.last().and_then(|r| r.cells.last());
            let word = word.map_or(String::new(), |c| c.text.to_lowercase());
            let (held, read) = (RowsOf::Held(held.into()), RowsOf::Read(&read));
            assert_eq!(held.violations(), read.violations());
            for only in [false, true] {
                for search in ["", "1", word.as_str()] {
                    let (a, b) = (held.kept(only, search), read.kept(only, search));
                    assert_eq!(a, b);
                    for (c, up) in (0..columns).flat_map(|c| [(c, true), (c, false)]) {
                        let (a, b) = (a.clone(), b.clone());
                        let (a, b) = (held.sorted(a, c, up), read.sorted(b, c, up));
                        assert_eq!(a, b, "column {c}");
                        assert_eq!(text(&held, &a), text(&read, &b));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
fn export_bytes(m: &Made, what: Export, page: &Page) -> Result<(String, Vec<u8>), String> {
    let name = export_name(m, what)?;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(&name);
    export_to(m, what, page, &path)?;
    Ok((name, std::fs::read(path).unwrap()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's guide buttons lead to headings of its page.
    #[test]
    fn its_anchors_are_headings_of_its_page() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/user-guide/reports.md"
        ))
        .unwrap();
        for a in [
            anchors::REPORT,
            anchors::SCOPE,
            anchors::OPTIONS,
            anchors::NOTES,
            anchors::RESULTS,
        ] {
            assert!(ohl_ui::tool_window::has_heading(&text, a), "{a}");
        }
    }

    #[test]
    fn the_height_limit_is_optional() {
        assert_eq!(parse_limit(""), Ok(None));
        assert_eq!(parse_limit(" 60 m"), Ok(Some(60.0)));
        assert_eq!(parse_limit("45,5"), Ok(Some(45.5)));
        assert!(parse_limit("-3").is_err() && parse_limit("high").is_err());
    }

    /// Each report from the window on the example: run, the rows, the
    /// files.
    #[test]
    fn the_window_makes_each_report() {
        let model = crate::bench::synthetic();
        let ctx = egui::Context::default();
        let mut w = ReportsWindow::default();
        w.show(&model, 0);
        for kind in [Kind::Summary, Kind::Criteria, Kind::Heights] {
            w.kind = kind;
            w.limit = "35".into();
            w.start(&model, &ctx, &Checks::default());
            while w.job.running() {
                std::thread::sleep(std::time::Duration::from_millis(10));
                w.job.poll();
            }
            let m = w.job.result.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(m.kind, kind);
            assert!(!m.table.rows.is_empty(), "{kind:?}");
            assert_read_as_held(m);
            let (name, html) = export_bytes(m, Export::Html, &Page::default()).unwrap();
            assert!(name.ends_with(".html") && !html.is_empty());
            match kind {
                Kind::Criteria => {
                    assert!(export_bytes(m, Export::Kml, &Page::default()).is_err());
                }
                _ => {
                    let (_, zip) = export_bytes(m, Export::Shapefiles, &Page::default()).unwrap();
                    assert!(!zip.is_empty());
                }
            }
            if kind == Kind::Summary {
                // The spans' low points: the case's as the model solved it.
                let solved = &model.cases[0];
                let first = &solved.shapes[0].spans[0];
                let low = format!("{:.2}", first.low_point[2]);
                assert_eq!(m.table.rows[0].0[15], low);
            }
        }
        // No section ticked: the summary cannot run; the heights can.
        w.kind = Kind::Summary;
        w.scope.circuits = Some(Vec::new());
        let none = Checks::default();
        assert!(w.why_not(&model, &none).is_some());
        w.kind = Kind::Heights;
        assert!(w.why_not(&model, &none).is_none());
        w.limit = "high".into();
        assert!(w.why_not(&model, &none).is_some());
        // The clearance report: none without a check run.
        w.kind = Kind::Clearances;
        assert!(
            w.why_not(&model, &none)
                .unwrap()
                .contains("no vertical clearance check")
        );
    }

    /// The clearance report from the Vertical clearances window's last
    /// run: its findings as they are (the same spans, distances and
    /// required values), a cross-section at each, its files; an out of
    /// date check said NOT CHECKED.
    #[test]
    fn the_clearance_report_takes_the_checks_last_run() {
        use ohl_clearance::rules::Requirement;
        let mut model = crate::bench::synthetic();
        let ctx = egui::Context::default();
        let mut check = crate::clearance_zones::ZoneWindow::new(Measure::Vertical);
        check.show(&model);
        let mut rule = crate::clearance_zones::first_rule();
        rule.distance = Requirement::Fixed(30.0);
        check.rules = vec![rule];
        check.start(&mut model, &ctx);
        check.wait(std::time::Duration::from_secs(60), |_| {});
        let result = check.report.as_ref().unwrap().as_ref().unwrap();
        assert!(!result.zone.findings.is_empty());
        let mut w = ReportsWindow {
            kind: Kind::Clearances,
            ..Default::default()
        };
        w.show(&model, 0);
        for stale in [None, Some("the line")] {
            let checks = Checks {
                vertical: check.report.as_ref().map(|r| (r, stale)),
                radial: None,
                ..Default::default()
            };
            assert!(w.why_not(&model, &checks).is_none());
            w.start(&model, &ctx, &checks);
            while w.job.running() {
                std::thread::sleep(std::time::Duration::from_millis(10));
                w.job.poll();
            }
            let m = w.job.result.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(m.kind, Kind::Clearances);
            assert_eq!(m.table.rows.len(), result.zone.findings.len());
            for ((cells, flag), f) in m.table.rows.iter().zip(&result.zone.findings) {
                assert!(flag.is_set());
                assert_eq!(cells[10], format!("{:.2}", f.distance));
                assert_eq!(cells[11], format!("{:.2}", f.required));
            }
            let (name, html) = export_bytes(m, Export::Html, &Page::default()).unwrap();
            assert_eq!(name, "clearances.html");
            let html = String::from_utf8(html).unwrap();
            assert_eq!(html.matches("<svg ").count(), result.cuts.len());
            assert_eq!(
                m.not_safe.iter().any(|n| n.contains("is out of date")),
                stale.is_some()
            );
            assert_eq!(m.not_safe[0].contains("is out of date"), stale.is_some());
            assert!(export_bytes(m, Export::Shapefiles, &Page::default()).is_ok());
        }
        // The radial check not run: said.
        w.radial = true;
        let checks = Checks {
            vertical: check.report.as_ref().map(|r| (r, None)),
            radial: None,
            ..Default::default()
        };
        assert!(
            w.why_not(&model, &checks)
                .unwrap()
                .contains("no radial clearance check")
        );
    }
}
