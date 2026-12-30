// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Table editing: structures, sections, strings, jumpers, electrical
//! systems, alignment points and weather cases, one row per object.
//!
//! Every value shown can be typed in, except counts derived from other
//! rows; **+ Add row** adds objects, 🗑 marks a row for deletion. Changes
//! stay pending (yellow) until **Apply**, which makes one session command
//! for all of them (one undo) through the same code as the editor windows
//! — the weather cases are written to the model's case file instead.
//! Deletions taking other objects with it are listed and confirmed first.
//! Results (a section's tension and largest sag) are typed as targets:
//! the section's condition is found that gives them. Rows can be filtered
//! and sorted; ⤴ selects a row's object and brings the views to it.
//! Colour cells are drawn in their colour and open the colour tool
//! ([`crate::color_tool`]), which writes the colour chosen as a typed edit.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use ohl_line::{SectionPoint, Stringing, Structure};
use ohl_session::{Command, Kind};

use crate::editors::{SectionForm, StringForm, StructureForm};
use crate::model::Model;
use crate::selection::Selection;

#[cfg(test)]
mod cache_tests;
mod changes;
mod clip;
mod columns;
pub(crate) mod kept_values;
mod library_tables;
mod page;
mod points_circuits;
mod rows;
mod span_objects;
use changes::*;
pub(crate) use columns::*;
pub(crate) use library_tables::*;
pub(crate) use page::*;
use points_circuits::*;
use rows::string_sets;
#[cfg(test)]
pub(crate) use rows::{dead_end_sets, is_dead_end};
use span_objects::*;

/// A largest sag typed in the Sections table (the tests).
#[cfg(test)]
pub(crate) fn reach_sag(
    form: &mut SectionForm,
    model: &Model,
    weather: &ohl_weather::WeatherCase,
    sag: f64,
) -> Result<(), String> {
    reach_target(form, model, weather, Measure::Sag, sag, "S")
}

/// A table's own pages of the manual ([`TableKind::guide`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableGuide {
    /// Its user guide page and the section it opens at (e.g.
    /// `user-guide/tables`, `the-structures-table`).
    pub guide: (&'static str, &'static str),
    /// Its theory page and section; none: the table holds nothing a
    /// calculation takes beyond what its user guide section links to.
    pub theory: Option<(&'static str, &'static str)>,
}

/// A table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TableKind {
    /// Structures.
    Structures,
    /// Sections.
    Sections,
    /// Strings (attachment points).
    Strings,
    /// The string library: the insulator assemblies strings are labelled
    /// with, how many strings use each.
    Insulators,
    /// The volumes on the strings: one row per shape of each insulator
    /// assembly (roadmap O6).
    StringShapes,
    /// Jumpers.
    Jumpers,
    /// Electrical systems.
    Systems,
    /// Conductor paths, from the connections (key `circuits`, the name of
    /// before 2026-10-21).
    ConductorPaths,
    /// Circuits: the named groups of conductor paths
    /// ([`ohl_line::circuits`]).
    Circuits,
    /// Alignments: each on one route, in their order.
    Alignments,
    /// Alignment points: one row per point and alignment it is on (its
    /// place there), and one for a point on no alignment.
    AlignmentPoints,
    /// Routes: paths of the line, made of alignments.
    Routes,
    /// Weather cases (of the model's weather case file).
    WeatherCases,
    /// Interphase spacers (added with Add string between span points).
    Spacers,
    /// Span points, point loads and spread loads (added with the span
    /// tool).
    SpanObjects,
    /// The point and spread load types (the shipped templates, the
    /// project's own).
    LoadTypes,
}

/// How a column is typed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Always.
    Yes,
    /// In new rows only (what an object belongs to).
    New,
    /// Never: derived from other rows (a count).
    Derived,
}

/// A column: name, width (points), how it is edited, help.
pub type Column = (&'static str, f32, Edit, &'static str);

use Edit::{Derived, New, Yes};

/// A column a plugin adds to a table (`[[column]]` of its manifest), or
/// one of a plugin not in use whose values are on the objects (shown,
/// kept, not used).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginColumn {
    /// The table ([`TableKind::plugin_table`]).
    pub table: String,
    /// Key of its values on the objects: `plugin.column`.
    pub key: String,
    /// Header.
    pub title: String,
    /// What it holds.
    pub help: String,
    /// The values it is chosen from; none: typed.
    pub values: Vec<String>,
    /// Shown where not set.
    pub default: Option<String>,
    /// The plugin (name and version when in use).
    pub plugin: String,
    /// Its plugin is in use.
    pub in_use: bool,
}

/// One row: the object's key, what selecting it selects, the cells.
pub struct Row {
    /// Key of the object.
    pub key: String,
    /// The object, for the views.
    pub select: Selection,
    /// Cell texts.
    pub cells: Vec<String>,
    /// Cells showing a default (not stored on the object; drawn dimmed,
    /// left unset on Apply unless typed in); missing: none.
    pub defaulted: Vec<bool>,
}

fn f(v: f64, decimals: usize) -> String {
    let t = format!("{v:.decimals$}");
    // No "-0.000".
    if t.starts_with('-') && t[1..].chars().all(|c| c == '0' || c == '.') {
        t[1..].to_owned()
    } else {
        t
    }
}

fn point(p: &SectionPoint) -> String {
    format!("{} {}", p.structure, p.set)
}

/// A jumper end as the table writes it: "T3 2", or "tap S1 P4" (a span
/// point) / "tap J2 K" (a jumper's point).
fn end_text(e: &ohl_line::JumperEnd) -> String {
    match e {
        ohl_line::JumperEnd::Wire(p) => point(p),
        ohl_line::JumperEnd::Tap { .. } => e.to_string(),
    }
}

/// "T3 2" → a wire point; "tap S1 P4" → a tap on span point P4 of
/// section S1, "tap J2 K" on point K of jumper J2.
fn parse_end(text: &str, line: &ohl_line::Line) -> Result<ohl_line::JumperEnd, String> {
    let Some(rest) = text.trim().strip_prefix("tap ") else {
        return parse_point(text).map(ohl_line::JumperEnd::Wire);
    };
    let (host, label) = rest.trim().split_once(' ').ok_or_else(|| {
        format!("\"{text}\": write tap, a section or jumper, a point, e.g. tap S1 P4")
    })?;
    let (host, point) = (host.trim().to_owned(), label.trim().to_owned());
    if line.sections.iter().any(|s| s.id == host) {
        Ok(ohl_line::JumperEnd::tap(ohl_line::Tap::Span(
            ohl_line::SpanPointRef {
                section: host,
                point,
            },
        )))
    } else if line.jumpers.iter().any(|j| j.id == host) {
        Ok(ohl_line::JumperEnd::tap(ohl_line::Tap::Jumper {
            jumper: host,
            point,
        }))
    } else {
        Err(format!("\"{text}\": no section or jumper {host}"))
    }
}

/// "T3 2" → a section point (files written before: "T3 2:1", the set
/// [`ohl_line::assembly::set_from_v1`]).
fn parse_point(text: &str) -> Result<SectionPoint, String> {
    let t = text.trim();
    let (s, sp) = t
        .rsplit_once(' ')
        .ok_or_else(|| format!("\"{t}\": write structure and set, e.g. T3 2"))?;
    let set = match parse_set_phase(sp) {
        Ok((set, phase)) => ohl_line::assembly::set_from_v1(set, phase),
        Err(_) => sp
            .trim()
            .parse()
            .map_err(|_| format!("\"{t}\": write structure and set, e.g. T3 2"))?,
    };
    Ok(SectionPoint::new(s.trim(), set))
}

fn parse_set_phase(text: &str) -> Result<(u32, u32), String> {
    text.trim()
        .split_once(':')
        .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)))
        .ok_or_else(|| format!("\"{text}\": write set:phase, e.g. 2:1"))
}

fn num(text: &str, what: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .map_err(|_| format!("{what}: \"{text}\" is not a number"))
}

fn opt_num(text: &str, what: &str) -> Result<Option<f64>, String> {
    if text.trim().is_empty() {
        Ok(None)
    } else {
        num(text, what).map(Some)
    }
}

fn opt(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// The same put for another id.
fn retarget(command: Command, new_id: &str) -> Command {
    match command {
        Command::Put {
            kind,
            mut value,
            ord,
            ..
        } => {
            value["id"] = serde_json::Value::String(new_id.to_owned());
            Command::Put {
                kind,
                id: new_id.to_owned(),
                value,
                ord,
            }
        }
        other => other,
    }
}

/// The text of each column: the row's, or as typed.
struct Cells<'a> {
    row: &'a [String],
    typed: Option<&'a BTreeMap<usize, String>>,
    /// Cells showing a default: read as empty unless typed in.
    defaulted: &'a [bool],
}

impl Cells<'_> {
    fn get(&self, c: usize) -> String {
        if let Some(t) = self.typed.and_then(|e| e.get(&c)) {
            return t.clone();
        }
        if self.defaulted.get(c).copied().unwrap_or(false) {
            return String::new();
        }
        self.row[c].clone()
    }

    fn changed(&self, c: usize) -> bool {
        self.typed.is_some_and(|e| e.contains_key(&c))
    }
}

/// What a table's changes do.
#[derive(Default)]
pub struct Changes {
    /// Session commands (one log entry).
    pub commands: Vec<(String, Command)>,
    /// A file to write (weather cases): path, text.
    pub file: Option<(PathBuf, String)>,
    /// Insulator library files to write (path, text) or delete (path,
    /// None), before the commands.
    pub library: Vec<(PathBuf, Option<String>)>,
    /// A library file of the project to write (kind, name, text).
    pub project_library: Option<(String, String, String)>,
    /// The sections whose display settings (display cases, display
    /// temperature: saved with the line, decided 2026-12-06) the commands
    /// change: shown as each section's own afterwards.
    pub display: Vec<String>,
    /// What deletions take with them, to confirm.
    pub takes: Vec<String>,
    /// The targets typed in the Sections table (H, max sag): after Apply
    /// the value the line's solve reaches is said when it differs
    /// ([`targets_reached`]).
    pub targets: Vec<TargetTyped>,
    /// What to say after Apply besides what was done (a weather case renamed
    /// out of a pattern that took it, [`crate::merge_cases::pattern_notes`]).
    pub notes: Vec<String>,
}

/// A target typed in the Sections table: reached for the section alone
/// (help review 2026-12-06, question 22).
#[derive(Debug, Clone, PartialEq)]
pub struct TargetTyped {
    /// The section.
    pub section: String,
    /// The largest sag, m (else the first span's horizontal tension, kN).
    pub sag: bool,
    /// The value typed.
    pub target: f64,
    /// The weather case it was reached in (index).
    pub case: usize,
}

/// What the line's solve reached for each target typed (`targets`), in
/// words, where it differs from the target by more than the table's
/// rounding (H 0.01 kN, a sag 1 mm): the section is solved with the
/// sections it shares strings or spacers with and with flexible
/// structures, the target reached for it alone ([theory](docs/theory/sagtension.md#a-target-typed-in-the-sections-table)).
pub fn targets_reached(model: &mut Model, targets: &[TargetTyped]) -> Vec<String> {
    let mut out = Vec::new();
    for t in targets {
        // (For the routes worked on, when the section is one of theirs;
        // on a large line, solved with the edit already.)
        if model.solved(t.case).is_some_and(|c| c.holds(&t.section)) {
        } else if model.not_worked(&t.section, t.case) {
            model.ensure_solved(t.case);
        } else {
            model.ensure_drawn(t.case);
        }
        let Some(shape) = model
            .solved(t.case)
            .and_then(|s| s.shapes.iter().find(|x| x.section == t.section))
        else {
            continue;
        };
        let (reached, decimals, unit, what) = if t.sag {
            (
                shape.spans.iter().map(|s| s.sag).fold(0.0, f64::max),
                3,
                "m",
                "max sag",
            )
        } else {
            (
                shape
                    .spans
                    .first()
                    .map_or(0.0, |s| s.horizontal_tension / 1000.0),
                2,
                "kN",
                "H",
            )
        };
        if f(reached, decimals) != f(t.target, decimals) {
            out.push(format!(
                "section {}: {what} {} {unit} in the line's solve (target {} {unit}, reached for \
                 the section alone: it is solved with what it shares; type the target again to \
                 come closer)",
                t.section,
                f(reached, decimals),
                f(t.target, decimals)
            ));
        }
    }
    out
}

/// What a table's rows are looked up in to know whether they belong to
/// the routes worked on ([`TableKind::rows_counted`]): made once for all
/// the rows, not searched through the whole line for each (O17 phase W's
/// question 27). Each map keeps the first object of an id, as a search
/// finds it.
struct OnRoute<'a> {
    /// Conductor paths by key: whether one of their sections is on the
    /// routes.
    paths: std::collections::HashMap<String, bool>,
    /// Spacers by id.
    spacers: std::collections::HashMap<&'a str, &'a ohl_line::Spacer>,
    /// The alignment points of the alignments of the routes worked on.
    points: std::collections::HashSet<&'a str>,
    /// The circuits (conductor paths), for the rows searched as before
    /// ([`crate::kept::searched`]).
    circuits: &'a [ohl_line::electrical::Circuit],
}

impl<'a> OnRoute<'a> {
    fn of(
        kind: TableKind,
        model: &'a Model,
        scope: &crate::model::Scope,
        circuits: Option<&'a [ohl_line::electrical::Circuit]>,
    ) -> Self {
        let line = &model.line;
        let mut on = Self {
            paths: Default::default(),
            spacers: Default::default(),
            points: Default::default(),
            circuits: circuits.unwrap_or_default(),
        };
        for c in circuits.unwrap_or_default() {
            on.paths
                .entry(circuit_key(c))
                .or_insert_with(|| c.sections.iter().any(|s| scope.sections.contains(s)));
        }
        if kind == TableKind::Spacers {
            for x in &line.spacers {
                on.spacers.entry(x.id.as_str()).or_insert(x);
            }
        }
        if kind == TableKind::AlignmentPoints {
            on.points = line
                .alignments
                .iter()
                .filter(|a| model.work_routes.contains(&a.route))
                .flat_map(|a| a.points.iter().map(String::as_str))
                .collect();
        }
        on
    }
}

impl TableKind {
    /// Every table (the Tables menu).
    pub const ALL: [TableKind; 16] = [
        TableKind::Structures,
        TableKind::Sections,
        TableKind::Strings,
        TableKind::Insulators,
        TableKind::StringShapes,
        TableKind::Jumpers,
        TableKind::Systems,
        TableKind::ConductorPaths,
        TableKind::Circuits,
        TableKind::Routes,
        TableKind::Alignments,
        TableKind::AlignmentPoints,
        TableKind::WeatherCases,
        TableKind::Spacers,
        TableKind::SpanObjects,
        TableKind::LoadTypes,
    ];

    /// The table's own pages of the manual (decided 2026-11-15: "make it as
    /// for the checks with an explanation page of what's done where"; every
    /// table, the help review's batch D6, decided 2026-12-06: "Unless it's
    /// very critical go ahead with recommendations"): its section of the
    /// page Tables (Weather cases: its own page) and its theory, opened by
    /// the **Title table: user guide ↗** and **theory ↗** buttons above the
    /// table.
    pub fn guide(self) -> TableGuide {
        let (guide, theory) = match self {
            TableKind::Structures => (
                ("user-guide/tables", "the-structures-table"),
                Some(("theory/wirefe", "local-ice-and-local-conditions")),
            ),
            TableKind::Sections => (
                ("user-guide/tables", "the-sections-table"),
                Some(("theory/sagtension", "tension-criteria")),
            ),
            TableKind::Strings => (
                ("user-guide/tables", "the-strings-table"),
                Some(("theory/string-checks", "what-is-checked")),
            ),
            TableKind::Insulators => (
                ("user-guide/tables", "the-insulator-assemblies-table"),
                Some(("theory/string-checks", "what-is-checked")),
            ),
            TableKind::StringShapes => (
                ("user-guide/tables", "the-string-shapes-table"),
                Some((
                    "theory/internal-clearances",
                    "placing-the-volumes-on-a-solved-string",
                )),
            ),
            TableKind::Jumpers => (
                ("user-guide/tables", "the-jumpers-table"),
                Some(("theory/jumpers", "clamped-jumper-an-elastic-rod")),
            ),
            TableKind::Systems => (
                ("user-guide/tables", "the-electrical-systems-table"),
                Some(("theory/electric-field", "the-voltage")),
            ),
            TableKind::ConductorPaths => (("user-guide/tables", "the-conductor-paths-table"), None),
            TableKind::Circuits => (("user-guide/tables", "the-circuits-table"), None),
            TableKind::Routes => (("user-guide/tables", "the-routes-table"), None),
            TableKind::Alignments => (
                ("user-guide/tables", "the-alignments-table"),
                Some(("theory/conventions", "coordinate-conventions")),
            ),
            TableKind::AlignmentPoints => (
                ("user-guide/tables", "the-alignment-points-table"),
                Some(("theory/conventions", "coordinate-conventions")),
            ),
            TableKind::WeatherCases => (
                (
                    "user-guide/weather-cases-window",
                    "the-weather-cases-window",
                ),
                Some(("theory/sagtension", "weather-cases-in-the-calculations")),
            ),
            TableKind::Spacers => (
                ("user-guide/tables", "the-spacers-table"),
                Some(("theory/line-objects", "tap-clamp-or-spacer-clamp")),
            ),
            TableKind::SpanObjects => (
                ("user-guide/tables", "the-span-points-and-loads-table"),
                Some(("theory/line-objects", "the-objects")),
            ),
            TableKind::LoadTypes => (
                ("user-guide/tables", "the-point-and-spread-load-types-table"),
                Some(("theory/line-objects", "the-objects")),
            ),
        };
        TableGuide { guide, theory }
    }

    /// The title its **user guide ↗** button names ("Structures table":
    /// **Structures table: user guide ↗**, [`crate::help::guide_button`]).
    pub fn guide_title(self) -> String {
        format!("{} table", self.title())
    }

    /// Title of its page.
    pub fn title(self) -> &'static str {
        match self {
            TableKind::Structures => "Structures",
            TableKind::Sections => "Sections",
            TableKind::Strings => "Strings",
            TableKind::Insulators => "Insulator assemblies",
            TableKind::StringShapes => "String shapes",
            TableKind::Jumpers => "Jumpers",
            TableKind::Systems => "Electrical systems",
            TableKind::ConductorPaths => "Conductor paths",
            TableKind::Circuits => "Circuits",
            TableKind::Alignments => "Alignments",
            TableKind::AlignmentPoints => "Alignment points",
            TableKind::Routes => "Routes",
            TableKind::WeatherCases => "Weather cases",
            TableKind::Spacers => "Spacers",
            TableKind::LoadTypes => "Point and spread load types",
            TableKind::SpanObjects => "Span points and loads",
        }
    }

    /// Key for saving.
    pub fn key(self) -> &'static str {
        match self {
            TableKind::Structures => "structures",
            TableKind::Sections => "sections",
            TableKind::Strings => "strings",
            TableKind::Insulators => "insulators",
            TableKind::StringShapes => "string_shapes",
            TableKind::Jumpers => "jumpers",
            TableKind::Systems => "systems",
            TableKind::ConductorPaths => "circuits",
            TableKind::Circuits => "circuit_list",
            TableKind::Alignments => "alignment_list",
            TableKind::AlignmentPoints => "alignments",
            TableKind::Routes => "routes",
            TableKind::WeatherCases => "weather",
            TableKind::Spacers => "spacers",
            TableKind::LoadTypes => "load_types",
            TableKind::SpanObjects => "span_objects",
        }
    }

    /// Its columns.
    pub fn columns(self) -> &'static [Column] {
        match self {
            TableKind::Structures => STRUCTURES,
            TableKind::Sections => SECTIONS,
            TableKind::Strings => STRINGS,
            TableKind::Insulators => INSULATORS,
            TableKind::StringShapes => STRING_SHAPES,
            TableKind::Jumpers => JUMPERS,
            TableKind::Systems => SYSTEMS,
            TableKind::ConductorPaths => CIRCUITS,
            TableKind::Circuits => CIRCUIT_LIST,
            TableKind::Alignments => ALIGNMENTS,
            TableKind::AlignmentPoints => POINTS,
            TableKind::Routes => ROUTES,
            TableKind::WeatherCases => WEATHER,
            TableKind::Spacers => SPACERS,
            TableKind::LoadTypes => LOAD_TYPES,
            TableKind::SpanObjects => SPAN_OBJECTS,
        }
    }

    /// The column called `name`, if it has one.
    pub fn column_of(self, name: &str) -> Option<usize> {
        self.columns().iter().position(|c| c.0 == name)
    }

    /// The column called `name`.
    pub fn column(self, name: &str) -> usize {
        self.columns()
            .iter()
            .position(|c| c.0 == name)
            .unwrap_or_else(|| panic!("no column {name} in {}", self.title()))
    }

    /// The rows of the model (weather case `case` shown).
    /// The "none" of its multiple choices, if it has one (display cases:
    /// the cases shown; a circuit's starts need one).
    fn none_choice(self, column: usize) -> Option<&'static str> {
        match (self, self.columns()[column].0) {
            (TableKind::ConductorPaths | TableKind::Circuits, _) => None,
            (TableKind::Structures, "routes") => Some("none (from the alignments)"),
            (_, "routes") => None,
            _ => Some("none (the cases shown)"),
        }
    }

    /// Its rows follow the model (the circuits, from the connections):
    /// none added or deleted here.
    pub fn fixed_rows(self) -> bool {
        self == TableKind::ConductorPaths
    }

    /// Rows can be added here (not those added with a tool in the views).
    pub fn adds_rows(self) -> bool {
        !self.fixed_rows() && !matches!(self, TableKind::Spacers | TableKind::SpanObjects)
    }

    /// What ⤴ on `row` selects: its object; on a conductor path every
    /// span of its sections and its jumpers, on a circuit those of all its
    /// paths (decided 2026-12-11); on a section every span of it, on a
    /// string every wire point it holds, on an alignment every point of it
    /// (completing the same decision, 2026-12-12). Worked out on the click,
    /// not with the rows; the row's own object when it is not found.
    pub fn row_targets(self, line: &ohl_line::Line, row: &Row) -> Vec<Selection> {
        let of_circuit = |name: &str| -> BTreeSet<&str> {
            line.sections
                .iter()
                .filter(|s| s.circuit_name == name)
                .map(|s| s.id.as_str())
                .collect()
        };
        ohl_line::lookups::indexed(line, None, || match self {
            TableKind::ConductorPaths => path_targets(line, |c| circuit_key(c) == row.key),
            TableKind::Circuits => {
                let ids = row
                    .cells
                    .get(1)
                    .filter(|n| !n.is_empty())
                    .map(|n| of_circuit(n))
                    .unwrap_or_default();
                path_targets(line, |c| {
                    c.sections.iter().any(|s| ids.contains(s.as_str()))
                })
            }
            TableKind::Sections => line
                .section_by_id(&row.key)
                .map(|s| crate::selection::spans_of(s).collect())
                .unwrap_or_else(|| vec![row.select.clone()]),
            TableKind::Strings => row
                .key
                .split_once('\t')
                .and_then(|(id, label)| {
                    let s = line.structure(id)?;
                    let sets = string_sets(s, s.string(label)?);
                    let out: Vec<Selection> = sets
                        .into_iter()
                        .map(|set| Selection::Attachment {
                            structure: s.id.clone(),
                            set,
                        })
                        .collect();
                    (!out.is_empty()).then_some(out)
                })
                .unwrap_or_else(|| vec![row.select.clone()]),
            TableKind::Alignments => line
                .alignments
                .iter()
                .find(|a| a.id == row.key)
                .filter(|a| !a.points.is_empty())
                .map(|a| {
                    a.points
                        .iter()
                        .map(|p| Selection::AlignmentPoint { id: p.clone() })
                        .collect()
                })
                .unwrap_or_else(|| vec![row.select.clone()]),
            _ => vec![row.select.clone()],
        })
    }

    pub fn rows(self, model: &Model, case: usize) -> Vec<Row> {
        self.rows_counted(model, case).0
    }

    /// The rows, and how many the routes worked on left out (View ›
    /// Working on; O17 phase W).
    ///
    /// Made with the line's lookups open (O17 phase W's question 27,
    /// decided 2026-12-10: [`ohl_line::lookups::indexed`], the line as
    /// stored too): an object found by its id, the section at a wire
    /// point or a jumper's section is looked up, not searched through the
    /// whole line for each row — the same objects, the first of an id as
    /// a search finds it, so the same rows in the same order.
    pub fn rows_counted(self, model: &Model, case: usize) -> (Vec<Row>, usize) {
        model.line_indexed(|| match model.stored_line() {
            Some(stored) => {
                ohl_line::lookups::indexed(stored, None, || self.rows_counted_in(model, case))
            }
            None => self.rows_counted_in(model, case),
        })
    }

    /// [`TableKind::rows_counted`] within the lookups.
    fn rows_counted_in(self, model: &Model, case: usize) -> (Vec<Row>, usize) {
        // The routes worked on (decided 2026-11-01): their rows only; a
        // structure on two routes listed in both. The largest tables'
        // rows of other routes are not made at all (O17 phase W), the
        // rows left out counted from their objects.
        let scope = model.scope();
        let mut rows = self.own_rows(model, case, scope.as_ref());
        let line = &model.line;
        let all = match (self, &scope) {
            (_, None) => rows.len(),
            (TableKind::Structures, _) => line.structures.len(),
            (TableKind::Strings, _) => line.structures.iter().map(|s| s.strings.len()).sum(),
            (TableKind::Sections, _) => line.sections.len(),
            (TableKind::Jumpers, _) => line.jumpers.len(),
            _ => rows.len(),
        };
        // The circuits (conductor paths) worked out once, not per row.
        let circuits =
            (self == TableKind::ConductorPaths).then(|| ohl_line::electrical::circuits(line));
        if let Some(scope) = &scope {
            let on = OnRoute::of(self, model, scope, circuits.as_deref());
            rows.retain(|r| self.on_route(model, scope, &on, r));
        }
        let left_out = all - rows.len();
        let columns = self.plugin_columns(model);
        if columns.is_empty() {
            return (rows, left_out);
        }
        let n = self.columns().len();
        let line = &model.line;
        for r in &mut rows {
            let objects = self.fields_of(line, circuits.as_deref(), &r.key);
            r.defaulted.resize(n, false);
            for c in &columns {
                // Not set: the default (a circuit's sections may differ).
                let fallback = c.default.as_deref().unwrap_or("");
                let mut v: Vec<&str> = objects
                    .iter()
                    .map(|f| f.get(&c.key).map_or(fallback, String::as_str))
                    .collect();
                v.sort_unstable();
                v.dedup();
                let unset = objects.iter().all(|f| !f.contains_key(&c.key));
                let (text, default) = match &v[..] {
                    [] => (fallback.to_owned(), c.default.is_some()),
                    [one] => ((*one).to_owned(), unset && c.default.is_some()),
                    many => (format!("mixed: {}", many.join(" / ")), false),
                };
                r.cells.push(text);
                r.defaulted.push(default);
            }
        }
        (rows, left_out)
    }

    /// Whether `row` belongs to the routes worked on (`scope`): what it
    /// selects, else (systems, circuits, conductor paths, alignments) the
    /// sections and alignments it stands for. The project's libraries,
    /// routes and weather cases are whole. `on`: what the table's rows are
    /// looked up in, made once for all its rows ([`OnRoute::of`]).
    fn on_route(self, model: &Model, scope: &crate::model::Scope, on: &OnRoute, row: &Row) -> bool {
        let line = &model.line;
        let section = |id: &str| scope.sections.contains(id);
        match self {
            TableKind::Insulators
            | TableKind::StringShapes
            | TableKind::Routes
            | TableKind::WeatherCases
            | TableKind::LoadTypes => return true,
            TableKind::Systems => {
                return line
                    .sections
                    .iter()
                    .any(|s| s.system.as_deref() == Some(row.key.as_str()) && section(&s.id));
            }
            TableKind::Circuits => {
                return line
                    .circuits
                    .iter()
                    .find(|c| c.id == row.key)
                    .is_some_and(|c| {
                        line.circuit_members(&c.name)
                            .iter()
                            .any(|m| m.sections.iter().any(|s| section(s)))
                    });
            }
            // (Searched as before, row by row, through the circuits worked
            // out once: per row they took minutes on a country of 300
            // pylons.)
            TableKind::ConductorPaths if crate::kept::searched() => {
                return on
                    .circuits
                    .iter()
                    .find(|c| points_circuits::circuit_key(c) == row.key)
                    .is_some_and(|c| c.sections.iter().any(|s| section(s)));
            }
            TableKind::ConductorPaths => {
                return on.paths.get(row.key.as_str()).copied().unwrap_or(false);
            }
            TableKind::Alignments => {
                return line
                    .alignments
                    .iter()
                    .find(|a| a.id == row.key)
                    .is_some_and(|a| model.work_routes.contains(&a.route));
            }
            _ => {}
        }
        match &row.select {
            Selection::Structure(id)
            | Selection::Attachment { structure: id, .. }
            | Selection::String { structure: id, .. }
            | Selection::Point { structure: id, .. } => scope.structures.contains(id),
            Selection::Span { section: id, .. }
            | Selection::SpanPoint { section: id, .. }
            | Selection::Spread { section: id, .. } => section(id),
            Selection::Jumper(id) | Selection::JumperPoint { jumper: id, .. } => {
                scope.jumpers.contains(id)
            }
            Selection::Spacer(id) if crate::kept::searched() => line
                .spacers
                .iter()
                .find(|x| &x.id == id)
                .is_some_and(|x| section(&x.a.section) || section(&x.b.section)),
            Selection::Spacer(id) => on
                .spacers
                .get(id.as_str())
                .is_some_and(|x| section(&x.a.section) || section(&x.b.section)),
            Selection::AlignmentPoint { id } if crate::kept::searched() => line
                .alignments
                .iter()
                .any(|a| model.work_routes.contains(&a.route) && a.points.iter().any(|p| p == id)),
            Selection::AlignmentPoint { id } => on.points.contains(id.as_str()),
            Selection::None | Selection::LidarPoint(_) | Selection::SurveyPoint(_) => true,
        }
    }

    /// The table's name for plugin columns ([`ohl_plugins::COLUMN_TABLES`]);
    /// none: it takes none.
    pub fn plugin_table(self) -> Option<&'static str> {
        Some(match self {
            TableKind::Structures => "structures",
            TableKind::Sections => "sections",
            TableKind::ConductorPaths => "circuits",
            TableKind::Systems => "systems",
            TableKind::Jumpers => "jumpers",
            TableKind::Alignments => "alignments",
            TableKind::Routes => "routes",
            _ => return None,
        })
    }

    /// Its plugin columns, after its own: those the plugins in use add,
    /// then the values found on its objects of plugins not in use (shown,
    /// unused).
    pub fn plugin_columns(self, model: &Model) -> Vec<PluginColumn> {
        let Some(table) = self.plugin_table() else {
            return Vec::new();
        };
        let mut out: Vec<PluginColumn> = model
            .plugin_columns
            .iter()
            .filter(|c| c.table == table)
            .cloned()
            .collect();
        let line = &model.line;
        let mut found = BTreeSet::new();
        let mut take = |f: &ohl_line::Fields| found.extend(f.keys().cloned());
        match self {
            TableKind::Structures => line.structures.iter().for_each(|s| take(&s.fields)),
            TableKind::Sections | TableKind::ConductorPaths => {
                line.sections.iter().for_each(|s| take(&s.fields));
            }
            TableKind::Systems => line.systems.iter().for_each(|s| take(&s.fields)),
            TableKind::Jumpers => line.jumpers.iter().for_each(|j| take(&j.fields)),
            TableKind::Alignments => line.alignments.iter().for_each(|a| take(&a.fields)),
            TableKind::Routes => line.routes.iter().for_each(|r| take(&r.fields)),
            _ => {}
        }
        for key in found {
            if model.plugin_columns.iter().any(|c| c.key == key) {
                // Its plugin shows it (in this table or another).
                continue;
            }
            let plugin = key.split_once('.').map_or(key.as_str(), |x| x.0).to_owned();
            out.push(PluginColumn {
                table: table.to_owned(),
                title: key.clone(),
                help: format!(
                    "added by plugin {plugin}, not in use here: the values are kept, not used"
                ),
                key,
                values: Vec::new(),
                default: None,
                plugin,
                in_use: false,
            });
        }
        out
    }

    /// The plugin values of the object(s) of row `key`: a circuit's are its
    /// sections'.
    fn fields_of<'a>(
        self,
        line: &'a ohl_line::Line,
        circuits: Option<&[ohl_line::electrical::Circuit]>,
        key: &str,
    ) -> Vec<&'a ohl_line::Fields> {
        let one = match self {
            TableKind::Structures => line.structure(key).map(|s| &s.fields),
            TableKind::Sections => line.section_by_id(key).map(|s| &s.fields),
            TableKind::Systems => line.systems.iter().find(|s| s.id == key).map(|s| &s.fields),
            TableKind::Jumpers => line.jumper_by_id(key).map(|j| &j.fields),
            TableKind::Alignments => line
                .alignments
                .iter()
                .find(|a| a.id == key)
                .map(|a| &a.fields),
            TableKind::Routes => line.routes.iter().find(|r| r.id == key).map(|r| &r.fields),
            TableKind::ConductorPaths => {
                let Some(c) = circuits
                    .unwrap_or_default()
                    .iter()
                    .find(|c| circuit_key(c) == key)
                else {
                    return Vec::new();
                };
                return c
                    .sections
                    .iter()
                    .filter_map(|id| line.section_by_id(id))
                    .map(|s| &s.fields)
                    .collect();
            }
            _ => None,
        };
        one.into_iter().collect()
    }
}
