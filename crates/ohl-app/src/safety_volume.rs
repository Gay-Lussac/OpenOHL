// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › Safety volumes: the space within a distance of the wires in
//! every position of the weather cases ticked (blowouts, wind steps,
//! swing arc), one closed mesh per wire, per circuit or per system
//! ([`ohl_clearance::safety_volume`]), for work near the line; the wires
//! chosen from the line's circuits or from its electrical systems. The
//! distance is a requirement by voltage (none is built in: the user's, or
//! a rule of a design-code plugin's preset). The settings are grouped and
//! explained as in the clearance windows ([`crate::check_help`]): wire
//! positions, distance, what is included, mesh, export, each with a link
//! to its user-guide section ([`GUIDE`]). Run on a background thread;
//! drawn translucent in the 3D view (each in its circuit's colour) and
//! its outline in the plan while the window is open; out of date (dimmed,
//! **Run again**) once the line or its weather cases change; saved in
//! Checks › Performed checks ([`CHECK_ID`]) with its meshes, and exported
//! as georeferenced DXF (+ `.prj`), IFC4 and KML/KMZ
//! ([`ohl_io::safety_volume`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use eframe::egui;
use ohl_clearance::rules::{Requirement, WindSides, WindSteps};
use ohl_clearance::safety_volume::{
    DEFAULT_TOLERANCE, Grouping, Mesh, MeshStats, NO_SYSTEM, SafetyParams, SafetyVolume,
    SafetyVolumes, WindMode,
};
use ohl_io::safety_volume::{Description, Format};
use ohl_session::packing::{Reader, Writer};
use ohl_session::reports::{self, CheckReport, ReportStatus};
use serde_json::{Value, json};

use crate::check_help as help;
use crate::check_ui;
use crate::job::Job;
use crate::model::Model;
use crate::object_list::{self, Division, Entry, Rows};
use crate::run_on::{Reads, RunOn};

/// The window's own page of the user guide (decided 2026-11-12: every
/// check window built like the vertical clearances, "and the safety
/// volumes"): each **user guide ↗** opens it at its section.
pub const GUIDE: &str = "user-guide/safety-volumes";

/// The id of a saved run in the library of performed checks.
pub const CHECK_ID: &str = "ohl.safety-volume";
/// Its title.
pub const CHECK_TITLE: &str = "Safety volumes";
/// The version of its saved parameters and results.
pub const SAVED_VERSION: u32 = 1;
/// A run with more triangles than this is saved without its meshes (run
/// again to see them).
pub const MAX_SAVED_TRIANGLES: usize = 2_000_000;

/// What a safety volume is computed from: the line (with its weather
/// cases).
const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// Its **Use local conditions**: the wind taken, the check's name for
/// the run times, what the wind is for.
const LOCAL: (ohl_line::local::Purpose, &str, &str) = (
    ohl_line::local::Purpose::Clearance,
    "safety-volume",
    "the wires' swing building the volumes",
);

/// The window's settings: what a run uses, saved with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The distance from the conductors' surface (none built in: 0 m
    /// until entered).
    pub distance: Requirement,
    /// Added to the distance, m.
    pub margin: f64,
    /// How far the mesh may lie outside the envelope, m.
    pub tolerance: f64,
    /// The wind.
    pub wind: WindMode,
    /// Its steps (step and sides) when stepped.
    pub steps: WindSteps,
    /// Per wire, per circuit or per system.
    pub grouping: Grouping,
    /// The wires chosen from the system, circuit or span list.
    pub scope: Scope,
    /// The circuits ticked, by name (`None`: all).
    pub circuits: Option<Vec<String>>,
    /// The systems ticked, by id (`None`: all).
    pub systems: Option<Vec<String>>,
    /// The spans ticked, `SECTION:N` (N from 1; `None`: all).
    pub spans: Option<Vec<String>>,
    /// How the wires are solved (decided 2026-11-01: e.g. max sag; none:
    /// each section's own).
    pub calculation: ohl_clearance::calculation::Calc,
}

/// Where the wires are chosen from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    /// The line's electrical systems.
    Systems,
    /// The line's circuits.
    #[default]
    Circuits,
    /// The sections' spans.
    Spans,
}

impl Scope {
    /// Every scope, as the toggle shows them.
    pub const ALL: [Scope; 3] = [Self::Systems, Self::Circuits, Self::Spans];

    /// `systems`, `circuits` or `spans`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Systems => "systems",
            Self::Circuits => "circuits",
            Self::Spans => "spans",
        }
    }

    /// As the toggle names it.
    pub fn title(self) -> &'static str {
        match self {
            Self::Systems => "Systems",
            Self::Circuits => "Circuits",
            Self::Spans => "Spans",
        }
    }

    /// Reads [`Scope::as_str`].
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|x| x.as_str() == text)
            .ok_or_else(|| format!("scope \"{text}\": systems, circuits or spans"))
    }
}

/// The swing bands' levels a saved run was made with: its
/// `band_spacing` (Pa, since 2026-11-16), else its `band_levels` (a count
/// a side, 2026-11-16: [`ohl_clearance::positions::BandLevels::from_count`]);
/// a run saved before 2026-11-16 took the band of still air and the
/// blowouts alone (none).
pub fn band_levels(v: &Value) -> ohl_clearance::positions::BandLevels {
    use ohl_clearance::positions::{BandLevels, MAX_BAND_LEVELS};
    let count = v
        .get("band_levels")
        .and_then(Value::as_u64)
        .map(|n| (n as usize).min(MAX_BAND_LEVELS));
    match v.get("band_spacing").and_then(Value::as_f64) {
        Some(spacing) => BandLevels { spacing, count },
        None => count.map_or(BandLevels::NONE, BandLevels::from_count),
    }
}

/// The rows of the scope's list ([`scope_items`]), those with a section on
/// a route worked on first; what is ticked on the others is run too.
pub fn scope_rows(ctx: &egui::Context, model: &Model, scope: Scope) -> std::sync::Arc<Rows> {
    let id = egui::Id::new(("safety-volume-rows", scope.as_str()));
    object_list::kept_for(ctx, id, model, &(), || {
        let line = &model.line;
        let on = model.routes_of();
        let map = ohl_clearance::safety_volume::system_map(line);
        // The routes of each key's sections.
        let mut of: BTreeMap<String, BTreeSet<&String>> = BTreeMap::new();
        for s in &line.sections {
            let key = match scope {
                Scope::Systems => map.get(&s.id).map_or(NO_SYSTEM, |m| m.id.as_str()),
                Scope::Circuits => s.circuit_name.as_str(),
                Scope::Spans => s.id.as_str(),
            };
            of.entry(key.to_owned())
                .or_default()
                .extend(on.sections.get(&s.id).into_iter().flatten());
        }
        let entries = scope_items(line, scope)
            .into_iter()
            .map(|x| {
                let key = match scope {
                    Scope::Spans => x.key.rsplit_once(':').map_or("", |k| k.0),
                    _ => x.key.as_str(),
                };
                let routes = of
                    .get(key)
                    .map(|r| r.iter().map(|r| (*r).clone()).collect());
                Entry::new(&x.key, &x.label, routes.as_ref())
            })
            .collect();
        model.divided(entries, Division::Routes)
    })
}

/// The rows of the scope's list on `line`: (key, label). Systems: name
/// and voltage; circuits: name, system and voltage; spans: section, span
/// number, the two structures and the length in plan.
pub fn scope_items(line: &ohl_line::Line, scope: Scope) -> Vec<crate::tick_list::Item> {
    use crate::tick_list::Item;
    let system_name = |x: &ohl_line::electrical::System| {
        if x.name.is_empty() {
            x.id.clone()
        } else {
            x.name.clone()
        }
    };
    match scope {
        Scope::Systems => {
            let mut out: Vec<Item> = line
                .systems
                .iter()
                .map(|x| Item::new(&x.id, format!("{} — {} kV", system_name(x), x.voltage_kv)))
                .collect();
            // The wires without a system (2026-10-21): earthed wires and
            // sections without one, ticked like a system.
            let map = ohl_clearance::safety_volume::system_map(line);
            let n = line
                .sections
                .iter()
                .filter(|x| !map.contains_key(&x.id))
                .count();
            out.push(Item::new(
                NO_SYSTEM,
                match n {
                    0 => format!("{NO_SYSTEM} — earthed wires (none on this line)"),
                    1 => format!("{NO_SYSTEM} — earthed wires, 1 section"),
                    n => format!("{NO_SYSTEM} — earthed wires, {n} sections"),
                },
            ));
            out
        }
        Scope::Circuits => {
            let map = ohl_clearance::safety_volume::system_map(line);
            let mut names: Vec<&str> = line
                .sections
                .iter()
                .map(|x| x.circuit_name.as_str())
                .filter(|n| !n.is_empty())
                .collect();
            names.sort_unstable();
            names.dedup();
            names
                .into_iter()
                .map(|n| {
                    let system = line
                        .sections
                        .iter()
                        .filter(|x| x.circuit_name == n)
                        .find_map(|x| map.get(&x.id))
                        .and_then(|m| line.systems.iter().find(|x| x.id == m.id));
                    Item::new(
                        n,
                        match system {
                            Some(x) => {
                                format!("{n} — {}, {} kV", system_name(x), x.voltage_kv)
                            }
                            None => format!("{n} — earthed"),
                        },
                    )
                })
                .collect()
        }
        Scope::Spans => {
            let at = |id: &str| line.structure(id).map(|x| [x.position[0], x.position[1]]);
            let mut out = Vec::new();
            for x in &line.sections {
                for (k, w) in x.points.windows(2).enumerate() {
                    let length = match (at(&w[0].structure), at(&w[1].structure)) {
                        (Some(a), Some(b)) => {
                            format!(", {:.1} m", (b[0] - a[0]).hypot(b[1] - a[1]))
                        }
                        _ => String::new(),
                    };
                    out.push(Item::new(
                        format!("{}:{}", x.id, k + 1),
                        format!(
                            "{} span {}: {}–{}{length}",
                            x.id,
                            k + 1,
                            w[0].structure,
                            w[1].structure
                        ),
                    ));
                }
            }
            out
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        let p = SafetyParams::default();
        Self {
            distance: p.distance,
            margin: p.margin,
            tolerance: DEFAULT_TOLERANCE,
            // The swing arc, band margin 0.15 m, as the clearance windows
            // start (decided 2026-11-12, for those: "set the swing arc as
            // default with 15 cm"): it only adds positions, so a volume
            // never smaller. A saved run or setup keeps its own wind.
            wind: WindMode::Arc,
            steps: WindSteps::default(),
            grouping: Grouping::Wire,
            scope: Scope::Circuits,
            circuits: None,
            systems: None,
            spans: None,
            calculation: None,
        }
    }
}

impl Settings {
    /// The parameters of a run (only the list of the scope chosen
    /// counts).
    pub fn params(&self) -> SafetyParams {
        let (mut circuits, mut systems, mut spans) = (Vec::new(), Vec::new(), Vec::new());
        match self.scope {
            Scope::Circuits => circuits = self.circuits.clone().unwrap_or_default(),
            Scope::Systems => systems = self.systems.clone().unwrap_or_default(),
            Scope::Spans => {
                spans = self
                    .spans
                    .iter()
                    .flatten()
                    .filter_map(|t| ohl_clearance::safety_volume::parse_span(t).ok())
                    .collect()
            }
        }
        SafetyParams {
            distance: self.distance.clone(),
            margin: self.margin,
            tolerance: self.tolerance,
            grouping: self.grouping,
            circuits,
            systems,
            spans,
            ..SafetyParams::default()
        }
    }

    /// What is ticked in the list of the scope chosen (none: nothing
    /// changed there).
    pub fn chosen(&self) -> Option<&Vec<String>> {
        match self.scope {
            Scope::Circuits => self.circuits.as_ref(),
            Scope::Systems => self.systems.as_ref(),
            Scope::Spans => self.spans.as_ref(),
        }
    }

    /// The sections of what is ticked, as the other checks' scope (nothing
    /// ticked: the routes worked on, or with `whole_line` every one).
    pub fn sections(&self, line: &ohl_line::Line, whole_line: bool) -> check_ui::Scope {
        let sections = self.chosen().map(|chosen| {
            let keys: BTreeSet<&str> = chosen
                .iter()
                .map(|k| match self.scope {
                    Scope::Spans => k.rsplit_once(':').map_or("", |x| x.0),
                    _ => k.as_str(),
                })
                .collect();
            let systems = (self.scope == Scope::Systems)
                .then(|| ohl_clearance::safety_volume::system_map(line));
            line.sections
                .iter()
                .filter(|s| {
                    keys.contains(match (self.scope, &systems) {
                        (Scope::Spans, _) => s.id.as_str(),
                        (_, Some(map)) => map.get(&s.id).map_or(NO_SYSTEM, |m| m.id.as_str()),
                        _ => s.circuit_name.as_str(),
                    })
                })
                .map(|s| s.id.clone())
                .collect()
        });
        check_ui::Scope {
            sections,
            whole_line,
            ..Default::default()
        }
    }

    /// What keeps a run from starting: nothing ticked in the list chosen.
    pub fn scope_problem(&self) -> Option<String> {
        match self.scope {
            Scope::Circuits if self.circuits.as_ref().is_some_and(Vec::is_empty) => {
                Some("tick a circuit (What is included)".into())
            }
            Scope::Systems if self.systems.as_ref().is_some_and(Vec::is_empty) => {
                Some("tick a system (What is included)".into())
            }
            Scope::Spans if self.spans.as_ref().is_some_and(Vec::is_empty) => {
                Some("tick a span (What is included)".into())
            }
            _ => None,
        }
    }

    /// As saved (JSON), with the weather cases' names.
    pub fn to_json(&self, cases: &[String]) -> Value {
        json!({
            "cases": cases,
            "distance": self.distance.to_toml(),
            "margin": self.margin,
            "tolerance": self.tolerance,
            "wind": self.wind.as_str(),
            "band_margin": self.steps.band_margin,
            "jumper_band_margin": self.steps.jumper_band_margin,
            "band_spacing": self.steps.band_levels.spacing,
            "band_levels": self.steps.band_levels.count,
            "wind_step": self.steps.step,
            "wind_sides": self.steps.sides.as_str(),
            "per": self.grouping.as_str(),
            "scope": self.scope.as_str(),
            "circuits": self.circuits.clone().unwrap_or_default(),
            "systems": self.systems.clone().unwrap_or_default(),
            "spans": self.spans.clone().unwrap_or_default(),
            "calculation": self.calculation.map(|c| c.name()),
        })
    }

    /// Read back from [`Settings::to_json`]: the settings and the cases.
    pub fn from_json(v: &Value) -> Result<(Self, Vec<String>), String> {
        let d = Self::default();
        let num = |k: &str, or: f64| v.get(k).and_then(Value::as_f64).unwrap_or(or);
        let text = |k: &str| v.get(k).and_then(Value::as_str);
        let list = |k: &str| -> Vec<String> {
            v.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|c| c.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        let distance = match text("distance") {
            Some(t) => Requirement::parse(t).map_err(|e| format!("distance: {e}"))?,
            None => d.distance.clone(),
        };
        Ok((
            Self {
                distance,
                margin: num("margin", d.margin),
                tolerance: num("tolerance", d.tolerance),
                wind: text("wind").map_or(Ok(d.wind), WindMode::parse)?,
                steps: WindSteps {
                    stepped: false,
                    arc: false,
                    step: num("wind_step", d.steps.step),
                    sides: text("wind_sides")
                        .and_then(|s| WindSides::parse(s).ok())
                        .unwrap_or(WindSides::Both),
                    // Runs saved before 2026-10-21: the margin then fixed.
                    band_margin: num("band_margin", d.steps.band_margin),
                    // Runs saved before the jumpers' own margin
                    // (2026-10-21): their bands took the spans' margin.
                    jumper_band_margin: num(
                        "jumper_band_margin",
                        num("band_margin", d.steps.band_margin),
                    ),
                    // Runs saved before 2026-11-16: the band of still air
                    // and the blowouts alone; on 2026-11-16 a count.
                    band_levels: band_levels(v),
                },
                grouping: text("per").map_or(Ok(d.grouping), Grouping::parse)?,
                // Runs saved before 2026-10-21: by circuit.
                scope: text("scope").map_or(Ok(Scope::Circuits), Scope::parse)?,
                circuits: Some(list("circuits")).filter(|l| !l.is_empty()),
                systems: Some(list("systems")).filter(|l| !l.is_empty()),
                spans: Some(list("spans")).filter(|l| !l.is_empty()),
                // Runs saved before 2026-11-01: each section's own.
                calculation: text("calculation").and_then(ohl_line::condition::Calculation::parse),
            },
            list("cases"),
        ))
    }

    /// The wind in words, with the band's margin when the arc is taken.
    pub fn wind_text(&self) -> String {
        ohl_clearance::safety_volume::wind_text(self.wind, self.steps.margins())
    }

    /// The distance and margin in words.
    pub fn distance_text(&self) -> String {
        if self.margin > 0.0 {
            format!("{} + {:.2} m", self.distance, self.margin)
        } else {
            self.distance.to_string()
        }
    }
}

/// What a run gave (or a saved run holds).
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The volumes (without meshes when saved without them).
    pub volumes: Arc<SafetyVolumes>,
    /// Each volume's colour (its circuit's).
    pub colors: Vec<[u8; 3]>,
    /// The settings of the run.
    pub settings: Settings,
    /// The saved report it was read from, if any.
    pub saved: Option<String>,
    /// Whether it holds the meshes (a saved run may not).
    pub meshes: bool,
}

/// What a list nothing is ticked in covers: the routes worked on, or with
/// `whole_line` (or every route worked on) every row.
fn untouched(model: &Model, whole_line: bool) -> crate::tick_list::Untouched {
    if model.working_on().is_some() && !whole_line {
        crate::tick_list::Untouched::Worked
    } else {
        crate::tick_list::Untouched::Every
    }
}

/// The colour of each volume: its first section's (the circuit's wire
/// colour, [`ohl_line::Line::section_color`]).
fn colors(model: &Model, v: &SafetyVolumes) -> Vec<[u8; 3]> {
    v.volumes
        .iter()
        .map(|s| {
            s.sections
                .first()
                .and_then(|id| model.line.sections.iter().find(|x| &x.id == id))
                .map_or([230, 120, 40], |x| {
                    crate::scene::rgb(&model.line.section_color(x))
                })
        })
        .collect()
}

/// What the views draw of a report.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlay {
    /// The volumes (none: nothing drawn).
    pub volumes: Option<Arc<SafetyVolumes>>,
    /// Their colours.
    pub colors: Vec<[u8; 3]>,
    /// Each volume's outline seen from above (plan).
    pub outlines: Arc<Vec<Vec<[[f64; 3]; 2]>>>,
    /// The report is out of date: drawn dimmed.
    pub stale: bool,
}

impl Overlay {
    fn of(r: &Report) -> Self {
        Self {
            outlines: Arc::new(
                r.volumes
                    .volumes
                    .iter()
                    .map(|v| v.mesh.silhouette())
                    .collect(),
            ),
            volumes: Some(Arc::clone(&r.volumes)),
            colors: r.colors.clone(),
            stale: false,
        }
    }
}

/// What the window asks of the application.
#[derive(Default)]
pub struct Out {
    /// A command to apply (a run saved), with what it does.
    pub apply: Option<(String, ohl_session::Command)>,
    /// A message for the status bar (an error when true).
    pub status: Option<(String, bool)>,
    /// A section of the user guide to open (its anchor in [`GUIDE`]).
    pub guide: Option<&'static str>,
    /// A volume's row clicked: its first span selected, the 3D view
    /// turned to it (the check pages' guidelines: every row leads to what
    /// it is about).
    pub select: Option<crate::selection::Selection>,
    pub look: Option<crate::field_results::FieldRequest>,
}

/// The id of the window's body, tabs and footer.
const WINDOW: &str = "safety-volume-window";

/// The project setting holding the window's setup (per project line:
/// `app.safety_volumes.<line>`; decided 2026-10-27).
pub const SETTING: &str = "app.safety_volumes";

/// A part of the window's settings, in the order of the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// What is included (2 Scope).
    Included,
    /// The distance (3 Rules).
    Distance,
    /// The wire positions (4 Wind).
    Positions,
    /// How the wires are solved (5 Model).
    Calculation,
    /// The mesh's tolerance (5 Model).
    Mesh,
}

/// Every section the window's **user guide ↗** buttons open: headings of
/// [`GUIDE`] (a test reads the page).
#[cfg(test)]
pub const ANCHORS: [&str; 7] = [
    "what-it-answers",
    "what-is-included",
    "distance",
    "wire-positions",
    "mesh",
    "export",
    "the-results",
];

/// A group's heading: its title, its explanation in a **(?)** (`help`:
/// short line, longer text) and **Title: user guide ↗** opening
/// [`GUIDE`] at `anchor` (returned when clicked).
fn heading_help(
    ui: &mut egui::Ui,
    title: &str,
    anchor: &'static str,
    help: (&str, &str),
) -> Option<&'static str> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.strong(title);
        help::question_both(ui, help.0, help.1);
        if ui
            .small_button(format!("{title}: user guide ↗"))
            .on_hover_text(format!("Help › User guide: {title} (and its theory)"))
            .clicked()
        {
            out = Some(anchor);
        }
    });
    out
}

/// *1 What it checks*, in its (?).
const WHAT_HELP: (&str, &str) = (
    "The space within the distance of the wires in every position of the cases ticked, for work \
     near the line: one closed volume per wire, circuit or system, shown in the 3D view and the \
     plan, exported as DXF, IFC or KML.",
    "No safety distance is built in: type yours (or take a design-code plugin's preset) in \
     3 Rules. Nothing is compared: the volumes are the result.",
);

/// *2 Scope*, in its (?).
const SCOPE_HELP: (&str, &str) = (
    "The weather cases solved, and the wires taken.",
    "Each case ticked is solved by the line's solver; more cases: more solves, a longer run, \
     larger volumes where they differ. Under What is included: the systems, circuits or spans \
     whose wires are taken, and how they are grouped into volumes.",
);

/// *What is included*, in its (?).
const INCLUDED_HELP: (&str, &str) = (
    "The wires of the systems, circuits or spans ticked; how they are grouped into closed \
     volumes (each wire keeps the distance of its own voltage). Jumpers included, structures not.",
    "All with nothing searched: every wire of the line, also of what is added later. By system, \
     the row (no system) is the earthed wires and any section without a system (at 0 kV), ticked \
     like a system. By span: every wire on the spans ticked, and a jumper when the spans at both \
     its ends are ticked. Per wire: a circuit's phase through all its sections. Per circuit: its \
     phases in one mesh. Per system: every circuit of the system in one mesh, and the wires \
     without a system (earthed wires) together in one named (no system). A volume of several \
     wires is the union of theirs. The jumpers at their solved positions in every case and wind \
     position, so the volume is continuous at the structures; with the swing arc, each jumper \
     also on a swing band of its own about the line through its two end clamps, widened by the \
     jumper band margin. The structures and their strings are not part of the volumes. Fewer \
     wires: a shorter run.",
);

/// *Distance*, in its (?).
const DISTANCE_HELP: (&str, &str) = (
    "The distance from the conductors' surface, and a margin added to it for every wire.",
    "One distance, a table by voltage or a base plus an amount per kV: each wire takes the \
     distance of its own system's nominal voltage (earthed wires: 0 kV), measured from its \
     surface (each subconductor of a bundle, iced in a case with ice). A preset's rule fills it \
     (its radial distance, else its vertical one). The margin covers what the distance does \
     not: the survey's accuracy, tools or loads swinging near the line. Larger: a larger volume, \
     a little longer to mesh.",
);

/// *Wire positions*, in its (?).
const POSITIONS_HELP: (&str, &str) = (
    "Each case ticked: still air as it is, a windy case blown to the left and to the right at \
     its full pressure; the swing arc (on by default) or the wind steps add the positions \
     between.",
    "The wires are solved in each case ticked by the line's solver; a case with wind is solved \
     with the wind from the right (blown left) and from the left (blown right). The volume holds \
     every position. The swing arc swings each span as one between the blowouts (three solves \
     per windy case, conservative with its band margin); the wind steps solve every pressure \
     (exact at the pressures solved, one solve per step and side).",
);

/// *Mesh*, in its (?).
const MESH_HELP: (&str, &str) = (
    "The mesh holds the exact volume whole; outside it by at most the tolerance where it is \
     smooth.",
    "Smaller: more triangles, a longer run, larger files. The results give each volume's \
     \"outside by at most\", measured: where two tubes meet, the triangles bridge the groove \
     between them (up to one grid cell), so it can be larger than the tolerance.",
);

/// *Export*, in its (?).
const EXPORT_HELP: (&str, &str) = (
    "The volumes shown, in the formats ticked, georeferenced in the line's coordinate system.",
    "DXF for CAD, IFC for BIM models, KML/KMZ for maps. Each file carries the line, the distance, \
     the wind and the date. DXF: the line's coordinates, the system as WKT in the .prj. IFC: a \
     map conversion to the projected system named by its EPSG code. KML: converted to WGS84, \
     heights kept as they are (above the line's height datum, not corrected to a geoid). Set the \
     system in the line's properties (CRS).",
);

/// *Results*, in its (?).
const RESULTS_HELP: (&str, &str) = (
    "One row per volume; a row clicked turns the 3D view to it.",
    "Each mesh holds the whole exact volume (never inside it) and lies outside it by at most the \
     value shown where the volume is smooth; where tubes meet, its triangles may bridge the \
     groove by up to one grid cell. What is not on the safe side is written above the table; \
     the other notes are folded.",
);

/// Under the wind when a windy case is taken at its full blowouts only.
pub const NO_ARC_UNSAFE: &str = "NOT ON THE SAFE SIDE: without the swing arc or the wind steps a \
     windy case gives only its two full blowouts; the positions between still air and them are \
     not in the volumes, so a wire can come closer than they show. The results say so. Tick the \
     swing arc or the wind steps.";

/// The Safety volumes window.
pub struct SafetyVolumeWindow {
    /// Shown (closed: its layer is taken off the views).
    pub open: bool,
    /// **Use local conditions** (decided 2026-11-03): the volumes with the structures' wind
    /// for clearances and wire ice on their spans.
    pub local: bool,
    /// Weather cases ticked (indices in the model's cases).
    pub cases: Vec<usize>,
    /// The settings.
    pub settings: Settings,
    /// **Whole line**: with nothing ticked, every route and not only those
    /// worked on ([`check_ui::Scope::whole_line`]; for this session).
    pub whole_line: bool,
    pub(crate) job: Job<Report>,
    /// Counts the reports taken (a new one is drawn).
    generation: u64,
    /// The results table's rows, by the answers taken (runs, saved runs
    /// shown) and the report's volumes.
    rows: crate::check_ui::CachedRows<(u64, u64, usize)>,
    /// What the views draw now: shown, report.
    drawn: Option<(bool, u64)>,
    /// A saved run shown: what changed since it was saved.
    saved_stale: Option<String>,
    /// The name to save the run as, and what the last save did.
    save_name: String,
    save_message: Option<(String, bool)>,
    overwrite: Option<String>,
    /// The preset and rule chosen to fill the distance.
    preset: Option<(usize, usize)>,
    rule: usize,
    /// The formats ticked for export.
    pub formats: Vec<Format>,
    /// What the last export did.
    export_message: Option<(String, bool)>,
    /// The setup kept in the project ([`SETTING`]).
    kept: check_ui::Kept,
}

impl Default for SafetyVolumeWindow {
    fn default() -> Self {
        Self {
            open: false,
            local: false,
            whole_line: false,
            cases: Vec::new(),
            settings: Settings::default(),
            job: Job::default(),
            generation: 0,
            rows: Default::default(),
            drawn: None,
            saved_stale: None,
            save_name: "safety volumes".into(),
            save_message: None,
            overwrite: None,
            preset: None,
            rule: 0,
            formats: vec![Format::Dxf, Format::Ifc, Format::Kmz],
            export_message: None,
            kept: Default::default(),
        }
    }
}

impl SafetyVolumeWindow {
    /// Opens the window on the case shown (ticked, if nothing is).
    pub fn show(&mut self, case: usize) {
        self.open = true;
        if self.cases.is_empty() {
            self.cases.push(case);
        }
    }

    /// The report shown.
    pub fn report(&self) -> Option<&Report> {
        match &self.job.result {
            Some(Ok(r)) => Some(r),
            _ => None,
        }
    }

    /// The last run's answer, and whether one runs (tests).
    #[cfg(test)]
    pub fn result(&self) -> (Option<&Result<Report, String>>, bool) {
        (self.job.result.as_ref(), self.job.running())
    }

    /// Sets the name a run is saved as (tests).
    #[cfg(test)]
    pub fn set_save_name(&mut self, name: &str) {
        self.save_name = name.to_owned();
    }

    /// What the views should draw, when it changed since the last call.
    pub fn overlay_change(&mut self) -> Option<Overlay> {
        let shown = self.open && self.report().is_some_and(|r| r.meshes);
        let key = (shown, self.generation);
        if self.drawn == Some(key) {
            return None;
        }
        self.drawn = Some(key);
        Some(match (shown, self.report()) {
            (true, Some(r)) => Overlay::of(r),
            _ => Overlay::default(),
        })
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]). The preset and rule chosen to fill the
    /// distance and the formats of the export are no part of it.
    pub(crate) fn asked(&self, model: &Model) -> crate::revision::Asked {
        let mut rest = self.settings.clone();
        let steps = std::mem::take(&mut rest.steps);
        let a = crate::revision::Asked::nothing()
            .the(
                "the weather cases",
                &crate::revision::case_names(model, self.cases.iter().copied()),
            )
            .the("the whole line ticked", &self.whole_line)
            .the("the tick Use local conditions", &self.local)
            .the("the settings", &rest)
            .the("the wind steps", &(steps.step, steps.sides));
        // The bands' margins (2026-10-21) and levels (2026-11-16): with the
        // arc on only.
        if rest.wind.arc() {
            a.the("the band margin", &steps.band_margin)
                .the("the jumper band margin", &steps.jumper_band_margin)
                .the("the band levels", &steps.band_levels)
        } else {
            a
        }
    }

    /// What the report shown was computed from that changed since, or was
    /// asked otherwise than the panel is set now, in words (`None`:
    /// nothing, or no report).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.report()?;
        match &self.saved_stale {
            Some(s) => Some(s.clone()),
            None => self.job.out_of_date(model, USES, || self.asked(model)),
        }
    }

    /// Starts a run on the model as it is.
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        if self.job.waits_for_ground(model) {
            return;
        }
        let cases: Vec<ohl_weather::WeatherCase> = self
            .cases
            .iter()
            .filter_map(|&k| model.cases.get(k).map(|c| c.case.clone()))
            .collect();
        if cases.is_empty() {
            self.job.result = Some(Err("tick a weather case".into()));
            return;
        }
        if let Some(p) = self.settings.scope_problem() {
            self.job.result = Some(Err(p));
            return;
        }
        let mut params = self.settings.params();
        if let Some(p) = params.problem() {
            self.job.result = Some(Err(p));
            return;
        }
        self.saved_stale = None;
        // The line with the local conditions when ticked (the wind for
        // clearances), by the calculation chosen (2026-11-01; none: each
        // section's own).
        // On what is ticked; nothing ticked: the routes worked on.
        let on = RunOn::of(
            model,
            &self.settings.sections(&model.line, self.whole_line),
            Reads::Own,
        );
        if on.reads_targets() && self.settings.chosen().is_none() {
            params.spans = model
                .line
                .sections
                .iter()
                .filter(|s| on.checks(&s.id))
                .flat_map(|s| (0..s.points.len().saturating_sub(1)).map(|k| (s.id.clone(), k)))
                .collect();
        }
        let local = crate::local_solve::prepare(on.line(&model.line), self.local, LOCAL.0);
        let line = ohl_clearance::calculation::line_for(local.line(), self.settings.calculation)
            .into_owned();
        let library = model.library.clone();
        let settings = self.settings.clone();
        // The colours are the line's: taken now, kept with the report.
        let sections: Vec<(String, [u8; 3])> = model
            .line
            .sections
            .iter()
            .map(|s| {
                (
                    s.id.clone(),
                    crate::scene::rgb(&model.line.section_color(s)),
                )
            })
            .collect();
        let cancel = self.job.cancel_token();
        let asked = self.asked(model);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let started = std::time::Instant::now();
            // Exit clause: an hour is far beyond what a line needs.
            let budget = ohl_core::budget::Budget::new()
                .time_limit(std::time::Duration::from_secs(3600))
                .cancel_token(cancel.clone());
            let mut v = ohl_clearance::safety_volume::run(
                &line,
                &library,
                &cases,
                settings.wind,
                settings.steps,
                &params,
                &budget,
                &Default::default(),
            )?;
            v.notes.splice(0..0, local.with_reference());
            on.exact_notes(&line, &mut v.notes);
            v.notes.splice(0..0, on.notes());
            local.finish(LOCAL.1, started.elapsed());
            let colors = v
                .volumes
                .iter()
                .map(|s| {
                    s.sections
                        .first()
                        .and_then(|id| sections.iter().find(|x| &x.0 == id))
                        .map_or([230, 120, 40], |x| x.1)
                })
                .collect();
            Ok(Report {
                volumes: Arc::new(v),
                colors,
                settings,
                saved: None,
                meshes: true,
            })
        });
    }

    /// The saved run `r` shown (its settings, cases and volumes), with
    /// what changed since it was saved.
    pub fn load_saved(&mut self, r: &CheckReport, model: &Model) -> Result<(), String> {
        let (settings, cases) = Settings::from_json(&r.parameters)?;
        let mut volumes = saved::read(&r.results)?;
        volumes.cases = cases.clone();
        let meshes = volumes.volumes.iter().any(|v| !v.mesh.triangles.is_empty());
        self.saved_stale = None;
        if let Some(s) = model.session()
            && let Ok(now) = s.check_state()
            && !reports::changed_since(&r.state, &now).is_empty()
        {
            self.saved_stale = Some("the line".into());
        }
        // The ice and wind per stretched or unstretched metre (2026-10-21).
        if let Some(o) = crate::revision::saved_loads_per_changed(&r.parameters, model) {
            self.saved_stale = Some(match self.saved_stale.take() {
                Some(l) => format!("{l} and {o}"),
                None => o,
            });
        }
        self.settings = settings.clone();
        self.cases = cases
            .iter()
            .filter_map(|n| model.cases.iter().position(|c| &c.case.name == n))
            .collect();
        // The ticks it was run with (saved since 2026-12-24; before, the
        // panel's stay: its notes say what it covers).
        if let Some(l) = crate::field_saved::part(&r.parameters, "local") {
            self.local = l;
        }
        if let Some(w) = crate::field_saved::part(&r.parameters, "whole_line") {
            self.whole_line = w;
        }
        let asked = self.asked(model);
        self.job
            .stamp
            .set(crate::revision::saved_revision(&r.parameters, model), asked);
        self.save_name = r.id.clone();
        let colors = colors(model, &volumes);
        self.job.result = Some(Ok(Report {
            volumes: Arc::new(volumes),
            colors,
            settings,
            saved: Some(r.id.clone()),
            meshes,
        }));
        self.generation += 1;
        self.open = true;
        Ok(())
    }

    /// The run shown as a report named `name` of the performed checks.
    fn to_check_report(&self, model: &Model, name: &str) -> Result<CheckReport, String> {
        let report = self.report().ok_or("run it first")?;
        crate::revision::refuse_to_save(self.out_of_date(model))?;
        let editing = model
            .editing
            .as_ref()
            .map_err(|e| format!("read-only: {e}"))?;
        let s = &editing.session;
        let mut parameters = report.settings.to_json(&report.volumes.cases);
        parameters["version"] = json!(SAVED_VERSION);
        // (The panel's are the run's: refused above otherwise.)
        parameters["local"] = json!(self.local);
        parameters["whole_line"] = json!(self.whole_line);
        // The ice and wind per stretched or unstretched metre (2026-10-21).
        parameters["loads_per"] = json!(self.job.stamp.loads_per(model).as_str());
        let triangles: usize = report
            .volumes
            .volumes
            .iter()
            .map(|v| v.mesh.triangles.len())
            .sum();
        Ok(CheckReport {
            format: reports::REPORT_FILE_FORMAT.into(),
            version: reports::REPORT_FILE_VERSION,
            id: name.to_owned(),
            check: CHECK_ID.into(),
            title: CHECK_TITLE.into(),
            time: s.now().map_err(|e| e.to_string())?,
            user: editing.user.clone(),
            app: format!("OHL-Design {}", env!("CARGO_PKG_VERSION")),
            plugin: None,
            status: ReportStatus::Draft,
            note: s.report(name).map(|o| o.note).unwrap_or_default(),
            state: s.check_state().map_err(|e| e.to_string())?,
            summary: format!(
                "{} volumes, {} from the conductors, {}; {} triangles",
                report.volumes.volumes.len(),
                report.settings.distance_text(),
                report.settings.wind_text(),
                triangles
            ) + &crate::run_on::after_summary(&report.volumes.notes),
            parameters,
            results: saved::results(&report.volumes, triangles <= MAX_SAVED_TRIANGLES)?,
        })
    }

    /// Writes the volumes shown in the formats ticked into `dir`.
    pub fn export_to(&mut self, model: &Model, dir: &std::path::Path) -> Result<String, String> {
        let report = self.report().ok_or("run it first")?;
        if !report.meshes {
            return Err("this saved run holds no meshes: run it again".into());
        }
        if self.formats.is_empty() {
            return Err("tick a format".into());
        }
        let (date, _) = ohl_io::landxml::utc_now();
        let d = Description {
            line: model.line.name.clone(),
            crs: model.line.crs.clone(),
            distance: report.settings.distance_text(),
            wind: report.settings.wind_text(),
            date,
        };
        let stem: String = format!("{} safety volume", model.line.name)
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let (files, notes) =
            ohl_io::safety_volume::write(dir, &stem, &report.volumes, &d, &self.formats)?;
        let mut text = format!(
            "written: {}",
            files
                .iter()
                .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect::<Vec<_>>()
                .join(", ")
        );
        for n in notes {
            text.push_str(&format!("; {n}"));
        }
        Ok(text)
    }

    /// The window; what it asks of the app.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        presets: &[crate::rule_editor::PluginPresets],
    ) -> Out {
        let was = self.job.running();
        self.job.poll();
        if was && !self.job.running() {
            self.generation += 1;
        }
        let mut out = Out::default();
        if !self.open {
            return out;
        }
        let mut open = true;
        let mut again = false;
        let stale = self.out_of_date(model);
        let why = self.why_not_run(model);
        let findings = self.report().map(|r| r.volumes.volumes.len());
        help::window(
            ctx,
            crate::dockable::Panel::SafetyVolumes,
            CHECK_TITLE,
            [860.0, 760.0],
            &mut open,
            |ui| {
                if let Some(what) = &stale {
                    again = crate::revision::banner(ui, what, !self.job.running() && why.is_none());
                }
                // Two tabs (decided 2026-10-27): the setup scrolls, the
                // results fill theirs; Run in the footer, always visible.
                let tab = check_ui::tabs(
                    ui,
                    WINDOW,
                    findings,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, WINDOW, |ui| {
                        // The grey lines in the (?) of their section or
                        // group (decided 2026-11-12: the check windows one
                        // by one, "and the safety volumes").
                        if let Some(a) = check_ui::section_help(
                            ui,
                            1,
                            "What it checks",
                            Some("what-it-answers"),
                            Some(WHAT_HELP),
                        ) {
                            out.guide = Some(a);
                        }
                        check_ui::how_computed(
                            ui,
                            WINDOW,
                            "The wires are solved in every position of the cases ticked (still \
                             air, the blowouts, the wind steps or the swing arc). Around each \
                             position the space within the distance plus the margin of the \
                             conductors' surface is a tube; the tubes of a wire, circuit or \
                             system are joined into one closed mesh that holds the exact volume \
                             whole and lies outside it by at most the tolerance where it is \
                             smooth (5 Model).",
                            |ui| {
                                ui.horizontal(|ui| {
                                    help::safety_distance(ui, 4.0, 1.0);
                                    help::mesh_outside(ui, self.settings.tolerance);
                                });
                            },
                        );
                        ui.separator();
                        check_ui::section_help(ui, 2, "Scope", None, Some(SCOPE_HELP));
                        let names: Vec<String> =
                            model.cases.iter().map(|c| c.case.name.clone()).collect();
                        check_ui::ScopePicker::new(WINDOW, &model.line)
                            .route_of(model, check_ui::Others::Ticked)
                            .cases(check_ui::Cases::Many(&names, &mut self.cases))
                            .ui(ui);
                        self.settings_ui(ui, model, presets, &mut out, Part::Included);
                        ui.separator();
                        check_ui::section(ui, 3, "Rules", None);
                        self.settings_ui(ui, model, presets, &mut out, Part::Distance);
                        ui.separator();
                        // The wind out of the fold (2026-11-12): it decides
                        // what the volumes hold, and says when not on the
                        // safe side.
                        check_ui::section(ui, 4, "Wind", None);
                        self.settings_ui(ui, model, presets, &mut out, Part::Positions);
                        ui.separator();
                        // The modelling settings, folded (check pages'
                        // guidelines): how the wires are solved, the mesh.
                        check_ui::model_section(ui, WINDOW, 5, |ui| {
                            self.settings_ui(ui, model, presets, &mut out, Part::Calculation);
                            ui.separator();
                            self.settings_ui(ui, model, presets, &mut out, Part::Mesh);
                        });
                        ui.separator();
                        if let Some(a) = heading_help(ui, "Export", "export", EXPORT_HELP) {
                            out.guide = Some(a);
                        }
                        self.export_ui(ui, model);
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, WINDOW, |ui| match &self
                        .job
                        .result
                    {
                        None => {
                            ui.label(egui::RichText::new("No run yet: Run at the bottom.").weak());
                        }
                        Some(Err(e)) => {
                            crate::menu::error_label(ui, e);
                        }
                        Some(Ok(_)) => {
                            // The table in the room the save and the
                            // export leave; they scroll under it.
                            if let Some(a) =
                                heading_help(ui, "Results", "the-results", RESULTS_HELP)
                            {
                                out.guide = Some(a);
                            }
                            if let Some(k) = self.report_ui(ui) {
                                self.row_clicked(k, &mut out);
                            }
                            egui::ScrollArea::vertical()
                                .id_salt("safety-volume-results")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    self.save_ui(ui, model, &mut out);
                                    if let Some(a) =
                                        heading_help(ui, "Export", "export", EXPORT_HELP)
                                    {
                                        out.guide = Some(a);
                                    }
                                    self.export_ui(ui, model);
                                });
                        }
                    }),
                }
                // The volumes of what is ticked, in each case ticked.
                let (plan, others) = {
                    let s = &self.settings;
                    let rows = scope_rows(ui.ctx(), model, s.scope);
                    let chosen = match s.scope {
                        Scope::Systems => &s.systems,
                        Scope::Circuits => &s.circuits,
                        Scope::Spans => &s.spans,
                    };
                    let id = ("safety-volume-scope", s.scope.as_str());
                    let untouched = untouched(model, self.whole_line);
                    let (n, others) =
                        crate::tick_list::counts(ui.ctx(), id, &rows, chosen, untouched);
                    let n = n + others;
                    let one = match s.scope {
                        Scope::Systems => "system",
                        Scope::Circuits => "circuit",
                        Scope::Spans => "span",
                    };
                    let plan = check_ui::Plan::new(
                        format!(
                            "{} in {}, one volume per {}",
                            check_ui::count(n, one),
                            check_ui::count(self.cases.len(), "case"),
                            s.grouping.as_str()
                        ),
                        n * self.cases.len(),
                    );
                    (plan, check_ui::others_words(model, others, one, true))
                };
                help::footer(ui, WINDOW, |ui| {
                    let local = &mut self.local;
                    again |= check_ui::job_footer(
                        ui,
                        &mut self.job,
                        why.clone(),
                        "Solve the cases ticked and build the volumes (in the background)",
                        others,
                        Some(plan),
                        |ui| {
                            let _ = crate::local_solve::switch(
                                ui,
                                local,
                                LOCAL.1,
                                LOCAL.0,
                                LOCAL.2,
                                &model.line,
                            );
                        },
                    );
                });
            },
        );
        self.open = open;
        if again && why.is_none() {
            self.start(model, ctx);
        }
        out
    }

    /// Why the volumes cannot be built, if they cannot ("Before Run: …").
    pub fn why_not_run(&self, model: &Model) -> Option<String> {
        if !self.cases.iter().any(|&k| k < model.cases.len()) {
            return Some("tick a weather case (2 Scope)".into());
        }
        if let Some(p) = self.settings.scope_problem() {
            return Some(p);
        }
        self.settings
            .distance
            .problem()
            .map(|p| format!("the distance: {p} (3 Rules)"))
    }

    /// The setup as kept in the project: the settings and the cases (by
    /// name), Use local conditions (JSON).
    fn stored(&self, model: &Model) -> String {
        let cases: Vec<String> = self
            .cases
            .iter()
            .filter_map(|&k| model.cases.get(k).map(|c| c.case.name.clone()))
            .collect();
        serde_json::json!({
            "settings": self.settings.to_json(&cases),
            "local": self.local,
        })
        .to_string()
    }

    /// Takes the setup kept in the project (none: as it is).
    fn take_stored(&mut self, model: &Model, text: Option<&str>) {
        let Some(v) = text.and_then(|t| serde_json::from_str::<Value>(t).ok()) else {
            return;
        };
        if let Some(s) = v.get("settings")
            && let Ok((settings, cases)) = Settings::from_json(s)
        {
            self.settings = settings;
            let found: Vec<usize> = cases
                .iter()
                .filter_map(|n| model.cases.iter().position(|c| &c.case.name == n))
                .collect();
            if !found.is_empty() {
                self.cases = found;
            }
        }
        // Use local conditions (2026-11-03; the old "overrides" ignored).
        self.local = v.get("local").and_then(Value::as_bool).unwrap_or(false);
    }

    /// Reads the setup from the project when not read yet for the line
    /// worked on, and writes it into it when it changed (decided
    /// 2026-10-27: project setting [`SETTING`] per project line).
    pub fn keep(&mut self, model: &mut Model, ctx: &egui::Context) {
        let json = self.stored(model);
        let mut kept = std::mem::take(&mut self.kept);
        if let check_ui::Step::Load(text) =
            kept.step(model, ctx, SETTING, "safety volume settings", &json)
        {
            self.take_stored(model, text.as_deref());
            kept.loaded(self.stored(model));
        }
        self.kept = kept;
    }

    /// A part of the settings: `part`. Each group's explanation in the
    /// **(?)** after its heading (decided 2026-11-12: "move the grey lines
    /// into the help"); warnings and what blocks Run stay written.
    fn settings_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        presets: &[crate::rule_editor::PluginPresets],
        out: &mut Out,
        part: Part,
    ) {
        let voltages = ohl_clearance::zone::line_voltages(&model.line);
        let mut heading =
            |ui: &mut egui::Ui, title: &str, anchor: &'static str, h: (&str, &str)| {
                if let Some(a) = heading_help(ui, title, anchor, h) {
                    out.guide = Some(a);
                }
            };
        let cases = &mut self.cases;
        let s = &mut self.settings;
        let whole_line = &mut self.whole_line;
        // Wire positions: the wind (the cases in the scope).
        if part == Part::Positions {
            heading(ui, "Wire positions", "wire-positions", POSITIONS_HELP);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    // The wind choice shared with the danger-tree check (the
                    // full blowouts from both sides; the sides for the steps).
                    let full = cases
                        .iter()
                        .filter_map(|&k| model.cases.get(k))
                        .map(|c| c.case.wind_pressure.si())
                        .fold(0.0, f64::max);
                    let mut wind = WindSteps {
                        arc: s.wind.arc(),
                        stepped: s.wind.stepped(),
                        ..s.steps
                    };
                    help::wind_choice_with(
                        ui,
                        "safety-volume",
                        &mut wind,
                        false,
                        full,
                        true,
                        true,
                        false,
                    );
                    s.wind = match (wind.arc, wind.stepped) {
                        (false, false) => WindMode::None,
                        (false, true) => WindMode::Steps,
                        (true, false) => WindMode::Arc,
                        (true, true) => WindMode::Both,
                    };
                    s.steps = WindSteps {
                        arc: false,
                        stepped: false,
                        ..wind
                    };
                });
                let n = if s.wind.stepped() {
                    let full = cases
                        .iter()
                        .filter_map(|&k| model.cases.get(k))
                        .map(|c| c.case.wind_pressure.si())
                        .fold(0.0, f64::max);
                    (full / s.steps.step.max(1.0)).ceil() as usize
                } else {
                    0
                };
                help::wind_positions(ui, s.wind.arc(), n);
            });
            // Not on the safe side, under the wind at the window's full
            // width: said where it is chosen, and in the results
            // (`safe_side_notes`).
            let full = cases
                .iter()
                .filter_map(|&k| model.cases.get(k))
                .map(|c| c.case.wind_pressure.si())
                .fold(0.0, f64::max);
            let warn = |ui: &mut egui::Ui, text: &str| {
                // Wrapped within what is seen (the body may scroll
                // sideways).
                let seen = (ui.clip_rect().right() - ui.cursor().left() - 8.0).max(200.0);
                ui.scope(|ui| {
                    ui.set_max_width(seen);
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        egui::RichText::new(text).small(),
                    );
                });
            };
            if full > 0.0 && s.wind == WindMode::None {
                warn(ui, NO_ARC_UNSAFE);
            }
            if s.wind == WindMode::Arc
                && s.steps.jumper_band_margin <= 0.0
                && !model.line.jumpers.is_empty()
            {
                warn(ui, crate::clearance_zones::JUMPERS_UNSAFE);
            }
        }
        // How the wires are solved (decided 2026-11-01).
        if part == Part::Calculation {
            ui.horizontal(|ui| {
                ui.label("Wires by");
                crate::rule_table::calculation_combo(
                    ui,
                    "safety-volume-calculation",
                    &mut s.calculation,
                );
                help::question(
                    ui,
                    "How every wire is solved for the volumes (e.g. max sag; finite elements or \
                     ruling span); none chosen: each section's own calculation. A larger sag: a \
                     volume reaching lower. Finite elements are slower.",
                );
            });
        }
        // Distance: the rule, a preset's, the margin.
        if part == Part::Distance {
            heading(ui, "Distance", "distance", DISTANCE_HELP);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.label("from the conductors' surface");
                    crate::requirement_ui::requirement_ui(
                        ui,
                        "safety-volume-distance",
                        &mut s.distance,
                        &voltages,
                    );
                    // Kept written: nothing is filled in for the user.
                    ui.label(
                        egui::RichText::new(
                            "No safety distance is built in: enter yours or fill it from a preset.",
                        )
                        .small(),
                    );
                    // A preset's rule fills the distance (its radial distance,
                    // else its vertical one).
                    ui.horizontal(|ui| {
                        ui.label("preset");
                        if crate::rule_editor::preset_dropdown(
                            ui,
                            "safety-volume-preset",
                            presets,
                            |p| {
                                p.rules
                                    .rules
                                    .iter()
                                    .any(|r| r.radial.is_some() || r.vertical.is_some())
                            },
                            &mut self.preset,
                        ) {
                            self.rule = 0;
                        }
                    });
                    if let Some(preset) = self
                        .preset
                        .and_then(|(i, k)| presets.get(i)?.presets.as_ref().ok()?.get(k).cloned())
                    {
                        let rules: Vec<(String, Requirement)> = preset
                            .rules
                            .rules
                            .iter()
                            .filter_map(|r| {
                                r.radial
                                    .clone()
                                    .or_else(|| r.vertical.clone())
                                    .map(|q| (r.name.clone(), q))
                            })
                            .collect();
                        ui.horizontal(|ui| {
                            ui.label("rule");
                            let shown = rules.get(self.rule).map_or("-", |r| r.0.as_str());
                            egui::ComboBox::from_id_salt("safety-volume-preset-rule")
                                .selected_text(shown)
                                .show_ui(ui, |ui| {
                                    for (k, (name, q)) in rules.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut self.rule,
                                            k,
                                            format!("{name}: {q}"),
                                        );
                                    }
                                });
                            if let Some((name, q)) = rules.get(self.rule)
                                && ui
                                    .button("Fill the distance")
                                    .on_hover_text(format!(
                                        "Replaces the distance above by the rule \"{name}\"'s \
                                         radial distance (else its vertical one): {q}"
                                    ))
                                    .clicked()
                            {
                                s.distance = q.clone();
                            }
                        });
                        if let Some((_, q)) = rules.get(self.rule) {
                            crate::requirement_ui::requirement_view(
                                ui,
                                "safety-volume-preset-rule",
                                q,
                                &voltages,
                            );
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label("Margin [m]");
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut s.margin)
                                .speed(0.05)
                                .range(0.0..=50.0)
                                .suffix(" m"),
                        )
                        .on_hover_text(
                            "Added to the distance for every wire (e.g. the survey's accuracy, \
                             tools or loads swinging near the line). Larger: a larger volume; \
                             a little longer to mesh.",
                        );
                    });
                });
                let d = voltages
                    .iter()
                    .filter_map(|kv| s.distance.at(*kv).ok())
                    .fold(0.0, f64::max);
                help::safety_distance(ui, d, s.margin);
            });
        }
        // What is included: the circuits or systems, the grouping.
        if part == Part::Included {
            heading(ui, "What is included", "what-is-included", INCLUDED_HELP);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label("scope by");
                        for (scope, tip) in [
                            (
                                Scope::Systems,
                                "Tick the line's electrical systems; the row (no system) holds \
                                 the earthed wires and any section without a system",
                            ),
                            (Scope::Circuits, "Tick the line's circuits"),
                            (
                                Scope::Spans,
                                "Tick spans: every wire on them, and the jumpers whose two ends \
                                 are on spans ticked",
                            ),
                        ] {
                            if ui
                                .add(
                                    egui::Button::new(scope.title())
                                        .selected(s.scope == scope)
                                        .frame_when_inactive(true),
                                )
                                .on_hover_text(tip)
                                .clicked()
                            {
                                s.scope = scope;
                            }
                        }
                    });
                    let rows = scope_rows(ui.ctx(), model, s.scope);
                    let chosen = match s.scope {
                        Scope::Systems => &mut s.systems,
                        Scope::Circuits => &mut s.circuits,
                        Scope::Spans => &mut s.spans,
                    };
                    let untouched = untouched(model, *whole_line);
                    let how = crate::tick_list::How {
                        note: check_ui::RUN_TOO,
                        untouched,
                        ..Default::default()
                    };
                    let id = ("safety-volume-scope", s.scope.as_str());
                    let changed = crate::tick_list::object_ticks(ui, id, &rows, how, chosen, 130.0);
                    if model.working_on().is_some() {
                        if check_ui::whole_line_button(ui, &model.line, whole_line) && *whole_line {
                            *chosen = None;
                        }
                        // Every row ticked: the whole line, as its button.
                        if changed && chosen.as_ref().is_some_and(|c| c.len() == rows.len()) {
                            *chosen = None;
                            *whole_line = true;
                        } else if changed && chosen.is_some() {
                            *whole_line = false;
                        }
                    }
                    if let Some(p) = s.scope_problem() {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            egui::RichText::new(p).small(),
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.label("one volume per");
                        ui.radio_value(&mut s.grouping, Grouping::Wire, "wire")
                            .on_hover_text(
                                "A circuit's phase through all its sections: the most volumes \
                                 and rows",
                            );
                        ui.radio_value(&mut s.grouping, Grouping::Circuit, "circuit")
                            .on_hover_text("A circuit's phases together: one volume per circuit");
                        ui.radio_value(&mut s.grouping, Grouping::System, "system")
                            .on_hover_text(
                                "Every circuit of one electrical system together (the wires \
                                 without a system together: (no system)); the same space, fewer \
                                 volumes",
                            );
                    });
                });
                help::volume_grouping(ui, s.grouping);
            });
        }
        // Mesh: the tolerance.
        if part == Part::Mesh {
            heading(ui, "Mesh", "mesh", MESH_HELP);
            ui.horizontal_top(|ui| {
                ui.horizontal(|ui| {
                    ui.label("Tolerance [m]");
                    crate::style::field(
                        ui,
                        egui::DragValue::new(&mut s.tolerance)
                            .speed(0.005)
                            .range(0.005..=1.0)
                            .suffix(" m"),
                    )
                    .on_hover_text(
                        "How far the mesh may lie outside the exact volume where it is smooth; \
                         it is never inside it. Smaller: more triangles, a longer run, larger \
                         files; never a smaller volume.",
                    );
                });
                help::mesh_outside(ui, s.tolerance);
            });
        }
    }

    /// Row `k` of the report clicked: the volume's first span selected,
    /// the 3D view looking at its mesh across its longer side.
    fn row_clicked(&self, k: usize, out: &mut Out) {
        let Some(vol) = self.report().and_then(|r| r.volumes.volumes.get(k)) else {
            return;
        };
        if let Some(section) = vol.sections.first() {
            out.select = Some(crate::selection::Selection::Span {
                section: section.clone(),
                span: 0,
            });
        }
        let v = &vol.mesh.vertices;
        if v.is_empty() {
            return;
        }
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in v {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        let (dx, dy) = (hi[0] - lo[0], hi[1] - lo[1]);
        // Looking across the longer side, from far enough to see it.
        let ahead = if dx >= dy {
            0.0
        } else {
            std::f64::consts::FRAC_PI_2
        };
        out.look = Some(crate::field_results::FieldRequest::Look {
            target: [0, 1, 2].map(|i| 0.5 * (lo[i] + hi[i])),
            distance: (0.8 * dx.hypot(dy)).clamp(60.0, 5000.0),
            yaw: ahead + std::f64::consts::FRAC_PI_2 * 0.6,
        });
    }

    /// The report; the row clicked.
    fn report_ui(&mut self, ui: &mut egui::Ui) -> Option<usize> {
        let Some(Ok(r)) = &self.job.result else {
            return None;
        };
        let v = &r.volumes;
        ui.label(format!(
            "{} volumes from {} wire positions; weather cases: {}; {} from the conductors, {}.",
            v.volumes.len(),
            v.positions,
            v.cases.join(", "),
            r.settings.distance_text(),
            r.settings.wind_text()
        ));
        if !r.meshes {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Saved without its meshes (too large): run it again to see and export them.",
            );
        }
        // Not on the safe side: written, in warning colour (decided
        // 2026-11-12: always visible); the other notes folded.
        let (unsafe_notes, notes): (Vec<String>, Vec<String>) =
            v.notes.iter().cloned().partition(|n| n.starts_with("NOT "));
        for n in &unsafe_notes {
            ui.colored_label(ui.visuals().warn_fg_color, egui::RichText::new(n).small());
        }
        // What was assumed and left out, folded above the table.
        crate::check_ui::notes_fold(ui, "safety-volume-rows", &notes);
        // The shared results table (decided 2026-10-28): sortable, units in
        // the headers, CSV (the colour of each volume: in the views).
        use crate::check_ui::Col;
        // Built once per report (a run's, or a saved run's shown), each
        // mesh's volume summed over its triangles then, not every frame.
        let key = (self.job.generation, self.generation, v.volumes.len());
        let rows = self.rows.get_or_build(key, || table_rows(r));
        let cols = vec![
            Col::text("Volume"),
            Col::num("Voltage"),
            Col::num("Distance [m]"),
            Col::num("Triangles"),
            Col::num("Volume [m³]"),
            Col::num("Outside by ≤ [m]").tip(
                "The most the mesh lies outside the exact volume, measured (never inside \
                     it); where tubes meet, its triangles may bridge the groove by up to one grid \
                     cell, so it can exceed the tolerance",
            ),
            Col::num("Time [s]"),
        ];
        crate::check_ui::ResultTable::new("safety-volume-rows", cols)
            .rows_kept(rows)
            .no_filter()
            .csv("safety-volumes.csv")
            .below(260.0)
            .ui(ui)
    }

    fn save_ui(&mut self, ui: &mut egui::Ui, model: &Model, out: &mut Out) {
        ui.horizontal(|ui| {
            ui.label("Save in the library of performed checks as");
            ui.add(egui::TextEdit::singleline(&mut self.save_name).desired_width(160.0));
            let exists = model
                .session()
                .is_some_and(|s| s.report(self.save_name.trim()).is_some());
            let asked = self.overwrite.as_deref() == Some(self.save_name.trim());
            let label = if exists && asked {
                "Replace it"
            } else {
                "Save in Performed checks"
            };
            if ui
                .button(label)
                .on_hover_text("Kept with the branch; reopened from Checks › Performed checks")
                .clicked()
            {
                let name = self.save_name.trim().to_owned();
                if name.is_empty() {
                    self.save_message = Some(("give it a name".into(), true));
                } else if exists && !asked {
                    self.overwrite = Some(name.clone());
                    self.save_message = Some((
                        format!("\"{name}\" exists: click again to replace it"),
                        true,
                    ));
                } else {
                    self.overwrite = None;
                    match self.to_check_report(model, &name) {
                        Ok(report) => {
                            out.apply =
                                Some((format!("saved the safety volumes {name}"), report.put()));
                            self.save_message = Some((format!("saved as \"{name}\""), false));
                            if let Some(Ok(rep)) = &mut self.job.result {
                                rep.saved = Some(name);
                            }
                        }
                        Err(e) => self.save_message = Some((e, true)),
                    }
                }
            }
        });
        if let Some((m, error)) = &self.save_message {
            crate::menu::message(
                ui,
                egui::RichText::new(m).small(),
                error.then_some(ui.visuals().warn_fg_color),
            );
        }
    }

    fn export_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let ready = self.report().is_some_and(|r| r.meshes);
        ui.add_enabled_ui(ready, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (f, name, hover) in [
                    (
                        Format::Dxf,
                        "DXF + .prj",
                        "3D faces in the line's coordinates, a layer per volume; the coordinate \
                         system as WKT beside it",
                    ),
                    (
                        Format::Ifc,
                        "IFC4",
                        "One element per volume with its properties; georeferenced by a map \
                         conversion to the projected system (EPSG code)",
                    ),
                    (
                        Format::Kml,
                        "KML",
                        "WGS84 with absolute heights (the line's, not corrected to a geoid)",
                    ),
                    (Format::Kmz, "KMZ", "The KML zipped"),
                ] {
                    let mut on = self.formats.contains(&f);
                    if ui.checkbox(&mut on, name).on_hover_text(hover).changed() {
                        if on {
                            self.formats.push(f);
                        } else {
                            self.formats.retain(|x| *x != f);
                        }
                    }
                }
                if ui
                    .button("Export to a folder…")
                    .on_hover_text("Write the formats ticked into a folder chosen")
                    .clicked()
                    && let Some(dir) = rfd::FileDialog::new().pick_folder()
                {
                    self.export_message = Some(match self.export_to(model, &dir) {
                        Ok(m) => (m, false),
                        Err(e) => (e, true),
                    });
                }
            });
        });
        // What blocks the export and the coordinate system: written
        // (the formats explained in the (?) of Export).
        if !ready {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                egui::RichText::new("Run first (a saved run without meshes: run it again).")
                    .small(),
            );
        }
        let crs = if model.line.crs.is_empty() {
            "none set (KML needs one: the line's properties, CRS)"
        } else {
            model.line.crs.as_str()
        };
        ui.label(egui::RichText::new(format!("Coordinate system: {crs}")).small());
        if let Some((m, error)) = &self.export_message {
            crate::menu::message(
                ui,
                egui::RichText::new(m).small(),
                error.then_some(ui.visuals().warn_fg_color),
            );
        }
    }
}

/// The results table's rows: one per volume (its mesh's volume summed
/// over its triangles here, once).
fn table_rows(r: &Report) -> Vec<crate::check_ui::Row> {
    use crate::check_ui::Cell;
    r.volumes
        .volumes
        .iter()
        .map(|s| {
            crate::check_ui::Row::new(
                vec![
                    Cell::text(&s.name),
                    Cell::sorted(
                        s.kv.map_or("earthed".into(), |k| format!("{k} kV")),
                        s.kv.unwrap_or(0.0),
                    ),
                    Cell::num(Some(s.distance + s.margin), 2),
                    Cell::sorted(
                        s.mesh.triangles.len().to_string(),
                        s.mesh.triangles.len() as f64,
                    ),
                    Cell::num(r.meshes.then(|| s.mesh.volume()), 0),
                    Cell::num(Some(s.allowance), 3),
                    Cell::num(Some(s.seconds), 2),
                ],
                false,
            )
        })
        .collect()
}

/// What the app does with the window's asks.
pub fn handle(r: &mut crate::app::Ready, out: Out) {
    if let Some((what, command)) = out.apply {
        r.perform(crate::edit::Action::Command { what, command });
    }
    if let Some(s) = out.status {
        r.status = Some(s);
    }
    if let Some(anchor) = out.guide {
        r.status = Some(match crate::help::open_section(GUIDE, anchor) {
            Ok(m) => (format!("user guide opened: {m}"), false),
            Err(e) => (e, true),
        });
    }
    if let Some(s) = out.select {
        r.select(s);
    }
    if let Some(look) = out.look {
        crate::app::field_request(r, look, crate::scene::Layer::SafetyVolume);
    }
}

/// The 3D layer: each volume's triangles translucent in its colour (its
/// circuit's), dimmed while out of date.
pub fn scene(origin: [f64; 3], overlay: &Overlay) -> ohl_render::Scene {
    let mut s = ohl_render::Scene::new(origin);
    let Some(v) = &overlay.volumes else {
        return s;
    };
    for (vol, rgb) in v.volumes.iter().zip(&overlay.colors) {
        let c = crate::revision::dimmed([rgb[0], rgb[1], rgb[2], 70], overlay.stale);
        for t in &vol.mesh.triangles {
            s.triangle(vol.mesh.corners(t), [c; 3]);
        }
    }
    s
}

/// The plan: each volume's outline seen from above, in its colour.
pub fn paint_plan(
    painter: &egui::Painter,
    rect: egui::Rect,
    to_screen: &impl Fn([f64; 3]) -> egui::Pos2,
    overlay: &Overlay,
) {
    for (edges, rgb) in overlay.outlines.iter().zip(&overlay.colors) {
        let c = crate::revision::dimmed32(
            egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
            overlay.stale,
        );
        let stroke = egui::Stroke::new(1.0, c);
        for [a, b] in edges {
            let (p, q) = (to_screen(*a), to_screen(*b));
            if rect.contains(p) || rect.contains(q) {
                painter.line_segment([p, q], stroke);
            }
        }
    }
}

/// The saved form of a run: its volumes (name, circuit, voltage,
/// distances, statistics) and, up to [`MAX_SAVED_TRIANGLES`], their
/// meshes packed ([`ohl_session::packing`]: vertices in mm as differences,
/// triangle corners as differences).
pub mod saved {
    use super::*;

    fn pack_mesh(m: &Mesh) -> Result<String, String> {
        pack(&m.vertices, &m.triangles)
    }

    fn unpack_mesh(text: &str) -> Result<Mesh, String> {
        let (vertices, triangles) = unpack(text)?;
        Ok(Mesh {
            vertices,
            triangles,
        })
    }

    /// A triangle mesh packed (also the field windows' surfaces).
    pub(crate) fn pack(vertices: &[[f64; 3]], triangles: &[[u32; 3]]) -> Result<String, String> {
        let mm = |v: f64| (v * 1000.0).round() as i64;
        let mut w = Writer::default();
        w.u(vertices.len() as u64);
        for k in 0..3 {
            w.deltas(vertices.iter().map(|p| mm(p[k])));
        }
        w.u(triangles.len() as u64);
        for k in 0..3 {
            w.deltas(triangles.iter().map(|t| i64::from(t[k])));
        }
        ohl_session::packing::pack(&w.0)
    }

    /// The vertices and triangles of a mesh [`pack`]ed.
    #[allow(clippy::type_complexity)]
    pub(crate) fn unpack(text: &str) -> Result<(Vec<[f64; 3]>, Vec<[u32; 3]>), String> {
        let raw = ohl_session::packing::unpack(text, 1 << 31)?;
        let mut r = Reader(&raw);
        let n = usize::try_from(r.u()?).map_err(|e| e.to_string())?;
        if n > raw.len() {
            return Err(format!("{n} vertices in {} bytes", raw.len()));
        }
        let cols: Vec<Vec<i64>> = (0..3).map(|_| r.deltas(n)).collect::<Result<_, _>>()?;
        let vertices = (0..n)
            .map(|i| [0, 1, 2].map(|k| cols[k][i] as f64 / 1000.0))
            .collect();
        let m = usize::try_from(r.u()?).map_err(|e| e.to_string())?;
        if m > raw.len() {
            return Err(format!("{m} triangles in {} bytes", raw.len()));
        }
        let cols: Vec<Vec<i64>> = (0..3).map(|_| r.deltas(m)).collect::<Result<_, _>>()?;
        let mut triangles = Vec::with_capacity(m);
        for ((&a, &b), &c) in cols[0].iter().zip(&cols[1]).zip(&cols[2]) {
            let t = [a, b, c];
            if t.iter().any(|&x| x < 0 || x as usize >= n) {
                return Err("a triangle's corner out of range".into());
            }
            triangles.push(t.map(|x| x as u32));
        }
        if !r.done() {
            return Err("bytes left over".into());
        }
        Ok((vertices, triangles))
    }

    /// The results of a run (`meshes`: with them).
    pub fn results(v: &SafetyVolumes, meshes: bool) -> Result<Value, String> {
        let list: Vec<Value> = v
            .volumes
            .iter()
            .map(|s| -> Result<Value, String> {
                Ok(json!({
                    "name": s.name,
                    "circuit": s.circuit,
                    "phases": s.phases,
                    "sections": s.sections,
                    "kv": s.kv,
                    "distance": s.distance,
                    "margin": s.margin,
                    "outer": s.outer,
                    "positions": s.positions,
                    "arc_error": s.arc_error,
                    "arc_error_median": s.arc_error_median,
                    "allowance": s.allowance,
                    "cell": s.stats.cell,
                    "level": s.stats.level,
                    "triangles": s.mesh.triangles.len(),
                    "volume_m3": s.mesh.volume(),
                    "seconds": s.seconds,
                    "mesh": if meshes { Some(pack_mesh(&s.mesh)?) } else { None },
                }))
            })
            .collect::<Result<_, _>>()?;
        Ok(json!({
            "volumes": list,
            "positions": v.positions,
            "notes": v.notes,
        }))
    }

    /// Read back from [`results`] (the cases come from the parameters).
    pub fn read(v: &Value) -> Result<SafetyVolumes, String> {
        let num = |o: &Value, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let text = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let list = |o: &Value, k: &str| -> Vec<String> {
            o.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut volumes = Vec::new();
        for o in v
            .get("volumes")
            .and_then(Value::as_array)
            .ok_or("no volumes in the saved run")?
        {
            let mesh = match o.get("mesh").and_then(Value::as_str) {
                Some(t) => unpack_mesh(t)?,
                None => Mesh::default(),
            };
            volumes.push(SafetyVolume {
                name: text(o, "name"),
                circuit: text(o, "circuit"),
                phases: list(o, "phases"),
                sections: list(o, "sections"),
                kv: o.get("kv").and_then(Value::as_f64),
                distance: num(o, "distance"),
                margin: num(o, "margin"),
                outer: num(o, "outer"),
                positions: num(o, "positions") as usize,
                arc_error: num(o, "arc_error"),
                arc_error_median: num(o, "arc_error_median"),
                simplified: Default::default(),
                timings: [0.0; 2],
                allowance: num(o, "allowance"),
                stats: MeshStats {
                    cell: num(o, "cell"),
                    level: num(o, "level"),
                    ..MeshStats::default()
                },
                mesh,
                seconds: num(o, "seconds"),
            });
        }
        Ok(SafetyVolumes {
            volumes,
            cases: Vec::new(),
            positions: v.get("positions").and_then(Value::as_u64).unwrap_or(0) as usize,
            notes: list(v, "notes"),
        })
    }
}
