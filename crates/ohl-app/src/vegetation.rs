// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › Vegetation: the danger-tree panel — points of the LiDAR
//! classes chosen (by default those with the role vegetation) near the
//! wires of the weather cases ticked (each windy case blown left and
//! right, along its swing arc and/or at every wind step, with unbalanced
//! ice on the spans near vegetation): grow-in now or after the growth
//! until the next cut, and trees that could fall onto a wire turning about
//! their root ball (heights above the surface of the checks) — per span
//! with the case and position of the worst, and **every** grow-in and
//! fall-in point found ([`ohl_clearance::vegetation`]); optionally the
//! isoclearance lines of the ground ([`ohl_clearance::isoclearance`]).
//! The required clearance and the allowance A are requirements by voltage
//! (each wire checked with its system's). The points are read again from
//! the point cloud in the search corridor, on a background thread.
//!
//! The panel can be docked ([`crate::dockable`]); each setting is
//! explained beside it, with small drawings ([`crate::check_help`]).
//! A design-code plugin's vegetation preset
//! ([`ohl_clearance::rules::VegetationPreset`]) is chosen from a dropdown,
//! previewed, then applied (its weather cases matched to the project's by
//! physics first, then by name, those with none created:
//! [`crate::preset_cases`]). A run is saved in Checks › Performed checks ([`CHECK_ID`])
//! and reopened from there.
//!
//! What it found is drawn on four layers ([`Overlay`]) while the panel
//! is open: every grow-in point and every danger tree (its trunk from base
//! to top) in two colours of the user's, the questionable trees (violet
//! crosses, [`paint_cross`]), and the isoclearance lines; what each mark
//! is, written in the views ([`Overlay::paint_legend`]).
//! Closing the panel takes them off the views; reopening it (or a saved
//! run) draws them again.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use eframe::egui;
use ohl_clearance::WindSides;
use ohl_clearance::found::FoundBySpan;
use ohl_clearance::isoclearance::{Contour, IsoParams};
use ohl_clearance::positions::{PositionOptions, Positions, UnbalancedIce};
use ohl_clearance::rules::{PresetCheck, Requirement, VegetationPreset, WindSteps};
use ohl_clearance::vegetation::{
    DEFAULT_MAX_BASE_GROUND_DISTANCE, DEFAULT_SEARCH_DISTANCE, Rectangle, VegetationCheck,
    VegetationParams, WireVegetation,
};
use ohl_clearance::work_sites::SpanName;
use ohl_io::codes::RulePresetChecked;
use ohl_session::packing::{Reader, Writer};
use ohl_session::reports::CheckReport;
use serde_json::{Value, json};

use crate::check_help as help;
use crate::check_ui;
use crate::field_saved::{self, SaveWords, Saving};
use crate::found_points::{FoundPoint, FoundPoints, Paired};
use crate::job::{Job, save_csv};
use crate::model::Model;
use crate::run_on::{Reads, RunOn};
use crate::scene::Layer;
use crate::selection::Selection;
use crate::vegetation_run::{Count, Early, Going, How, LIMIT};
use crate::vegetation_sites::{Shown, SitesView};

/// The id of a saved vegetation run in the library of performed checks.
pub const CHECK_ID: &str = "ohl.vegetation";
/// Its title.
pub const CHECK_TITLE: &str = "Vegetation and danger trees";
/// The version of its parameters and results ([`saved`]): 2
/// (2026-11-11) adds the questionable points, 3 (2026-12-25) the grow-in
/// by a rectangle, 4 (2026-12-29) a run ended early with the sections it
/// had not checked; each written only when a run has it
/// ([`saved::results`]), so that an older program refuses such a run
/// instead of showing it as something else; 1 is read as before.
pub const SAVED_VERSION: u32 = 4;
/// The version of saved results by a rectangle, of a run gone through.
pub const RECTANGLE_VERSION: u32 = 3;
/// The version of saved results with questionable points, radially.
pub const QUESTIONABLE_VERSION: u32 = 2;
/// The version of saved results without questionable points.
pub const BEFORE_QUESTIONABLE_VERSION: u32 = 1;
/// The window's own page of the user guide (decided 2026-11-12: every
/// check window "with a helper page"); its **user guide ↗** buttons open
/// its sections.
pub const GUIDE: &str = "user-guide/vegetation";

/// What a vegetation report is computed from.
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::ALL;

/// Its **Use local conditions**: the wind taken, the check's name for
/// the run times, what the wind is for.
const LOCAL: (ohl_line::local::Purpose, &str, &str) = (
    ohl_line::local::Purpose::Clearance,
    "vegetation",
    "the wires' swing and sag over the vegetation",
);

/// The id of the window's body, tabs and footer.
const PANEL: &str = "vegetation-panel";

/// The project setting holding the window's setup (per project line:
/// `app.vegetation.<line>`; decided 2026-10-27).
pub const SETTING: &str = "app.vegetation";

/// The note, in the window and the results, when a windy case is
/// checked with neither the swing arc nor the wind steps (safe side,
/// 2026-11-12).
pub const BLOWOUTS_ONLY: &str = "NOT ON THE SAFE SIDE: without the swing arc or the wind steps \
    only still air and the full blowouts are checked — a point nearer a wire between them is not \
    found; tick the swing arc (3 solves per windy case)";

/// The help of *2 Scope* (short line, longer text).
const SCOPE_HELP: (&str, &str) = (
    "The circuits, routes, sections and weather cases checked.",
    "The line is still solved whole (sections solved together stay together); the spans of \
     the wires out of scope are left out of the check and the scope is said in the notes. \
     Fewer circuits, sections or cases: fewer solves, a faster run. A case group ticks its \
     cases at once.",
);

/// The help of *3 Rules*.
const RULES_HELP: (&str, &str) = (
    "The distances of the check: grow-in (c, g, b) and fall-in (k, A, the trees).",
    "Take them from the regulation and the practice you work to: no distance is given for \
     you (the defaults are the program's). A design-code preset may set them all.",
);

/// The help of the preset.
const PRESET_HELP: (&str, &str) = (
    "A design-code plugin may preset the classes, the distances and the wind steps of this \
     check.",
    "The presets of every design-code plugin turned on (File › Plugins › Plugin manager), read \
     with the parameter file of Project › Criteria › Design code. Choose one to see what it sets; \
     Apply puts its values in, creates its weather cases the project lacks and ticks them.",
);

/// The help of the required clearance.
const CLEARANCE_HELP: (&str, &str) = (
    "Radially from the conductor's surface; one distance, or by the voltage of each wire's \
     system.",
    "A table \"up to kV: distance\" or a base plus an amount per kV checks each wire with the \
     distance for its own system's nominal voltage (an earthed wire: 0 kV). The line under it \
     gives it at the line's voltages. A larger c: more grow-in points, more points read.",
);

/// The two ways the grow-in distance is measured, each with its hover.
const GROW_IN_WAYS: [(bool, &str, &str); 2] = [
    (
        false,
        "one distance all round (radially)",
        "The default: a point closer than c + growth + buffer to the conductor's surface, in \
         any direction",
    ),
    (
        true,
        "across and up (a rectangle)",
        "A horizontal and a vertical distance: a point nearer than both, each with the growth \
         and the buffer added. For a regulation that asks for the two apart. With both equal to \
         c it finds every point the radial way finds, and those in the corners besides; no \
         change in the solves; with the swing arc the check of the points takes 2 to 5 times as \
         long",
    ),
];

/// The help of the rectangle's horizontal distance.
const ACROSS_HELP: (&str, &str) = (
    "In plan, from the conductor's surface to each side; one distance or by voltage.",
    "Growth and buffer are added sideways as upward (safe side: a tree gains most of its \
     height upward). A larger distance: more grow-in points, more points read.",
);

/// The help of the rectangle's vertical distance.
const UP_HELP: (&str, &str) = (
    "In height, below the conductor and above it alike; one distance or by voltage.",
    "A tree below grows towards the wire by the growth in full; a point above the wire is held \
     to the same distance (safe side). A larger distance: more grow-in points, more points \
     read.",
);

/// The help of the allowance A.
const ALLOWANCE_HELP: (&str, &str) = (
    "What a falling tree must keep from the wire (flashover, buffers).",
    "A tree whose sector comes within A of a wire position is a danger tree; by voltage like \
     the clearance when it depends on it. A larger A: more danger trees, more points read.",
);

/// The help of the unbalanced ice.
const ICE_HELP: (&str, &str) = (
    "The span checked carries more ice than its neighbours (spans near vegetation only).",
    "Solved with its section on its own, the span in a weather case of its own: the case's ice \
     on it alone, more radial ice (mm), more ice load per wire (N/m), or a load at mid-span (N, \
     the whole bundle's). It sags further: more findings. One solve per span near vegetation, \
     case and side: the notes say how many.",
);

/// The help of how the wires are solved.
const CALCULATION_HELP: &str = "How every wire is solved for this check (initial, after creep, \
    after load, max sag; ruling span or finite elements); none: each section's own \
    calculation. Finite elements are slower than ruling span.";

/// The help of the points kept per span.
const KEEP_HELP: &str = "How many worst points of each span the Worst points list keeps; every \
    point found is still counted, written to the CSV and drawn";

/// The help of *5 Colours in the views*.
const COLOURS_HELP: (&str, &str) = (
    "Drawn while this window is open (View › Layers: Vegetation).",
    "Every grow-in point (a dot), every danger tree (its trunk; a triangle at its base in the \
     plan) and the questionable trees listed (a violet cross: no tree base, fall-in not checked) \
     are drawn in the 3D view, the plan and the profile while the window is open, each with its \
     word at the bottom left of the view; closing it takes them off the views, reopening it (or \
     a saved run) draws them again. Each is a layer of its own (View › Layers, Results). The \
     two colours are kept with this project's view settings.",
);

/// A number field: its label (with its unit), the value between 0 and
/// `range.1` dragged by `range.0`, and `hover` saying its effect.
fn number_field(ui: &mut egui::Ui, label: &str, v: &mut f64, range: (f64, f64), hover: &str) {
    ui.label(label).on_hover_text(hover);
    crate::style::field(
        ui,
        egui::DragValue::new(v).speed(range.0).range(0.0..=range.1),
    )
    .on_hover_text(hover);
}

/// How unbalanced ice is checked (none: not).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ice {
    /// Not checked.
    Off,
    /// The case's ice on the span alone.
    OfCase,
    /// More radial ice, mm.
    Thickness,
    /// More ice load per wire, N/m.
    Extra,
    /// A load at mid-span, N.
    Concentrated,
}

impl Ice {
    const ALL: [(Ice, &'static str, &'static str); 5] = [
        (Ice::Off, "off", "off"),
        (Ice::OfCase, "case", "the case's ice on the span"),
        (Ice::Thickness, "thickness", "more radial ice, mm"),
        (Ice::Extra, "extra", "more ice load per wire, N/m"),
        (Ice::Concentrated, "load", "a load at mid-span, N"),
    ];

    fn key(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|x| x.0 == self)
            .map_or("off", |x| x.1)
    }

    fn text(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|x| x.0 == self)
            .map_or("off", |x| x.2)
    }

    /// The unit of its value (none: it has none).
    fn unit(self) -> Option<&'static str> {
        match self {
            Ice::Off | Ice::OfCase => None,
            Ice::Thickness => Some("mm"),
            Ice::Extra => Some("N/m"),
            Ice::Concentrated => Some("N"),
        }
    }

    fn parse(s: &str) -> Ice {
        Self::ALL
            .iter()
            .find(|x| x.1 == s)
            .map_or(Ice::Off, |x| x.0)
    }
}

/// The panel's settings: what a run uses, saved with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The LiDAR classes checked as vegetation (empty: those with the
    /// role vegetation).
    pub classes: Vec<u8>,
    /// Required clearance c from the wires (by voltage or not).
    pub clearance: Requirement,
    /// Grow-in by a horizontal and a vertical distance (`across`, `up`)
    /// instead of `clearance` (2026-12-25; off: radially, as before).
    pub by_rectangle: bool,
    /// The rectangle's horizontal distance.
    pub across: Requirement,
    /// The rectangle's vertical distance.
    pub up: Requirement,
    /// Growth per year, m.
    pub growth_per_year: f64,
    /// Years until the next cut.
    pub years: f64,
    /// Buffer b, m.
    pub buffer: f64,
    /// Look for trees falling in.
    pub fall_in: bool,
    /// Root-ball fraction k.
    pub root_ball: f64,
    /// A falling trunk turns on through the ground (off: it rests on it;
    /// 2026-11-05).
    pub fall_through_ground: bool,
    /// Clearance allowance A of a falling tree (by voltage or not).
    pub allowance: Requirement,
    /// Smallest tree, m.
    pub min_tree_height: f64,
    /// Tallest tree, m.
    pub max_tree_height: f64,
    /// A limit to the distance of a tree base's ground point, m.
    pub base_limit: (bool, f64),
    /// Search distance: half width of the corridor read and drawn, m.
    pub search: f64,
    /// Each span along its swing arc too.
    pub arc: bool,
    /// The wind stepped (on with `stepped`), its step and sides.
    pub steps: WindSteps,
    /// Unbalanced ice and its value (mm, N/m or N).
    pub ice: (Ice, f64),
    /// Worst points kept per span.
    pub keep: usize,
    /// The grouping distance of the work sites, m (2026-12-25: sorts the
    /// findings only).
    pub site_distance: f64,
    /// Isoclearance lines asked for, and how.
    pub iso: (bool, IsoParams),
    /// How the wires are solved (decided 2026-11-01: e.g. max sag; none:
    /// each section's own).
    pub calculation: ohl_clearance::calculation::Calc,
}

impl Default for Settings {
    fn default() -> Self {
        // The defaults: the utility practice (root ball, allowance, base
        // ground point, search distance), as the command line.
        let p = VegetationParams::default();
        Self {
            classes: Vec::new(),
            clearance: Requirement::Fixed(p.clearance),
            by_rectangle: false,
            // Both the radial one: the rectangle then holds its circle.
            across: Requirement::Fixed(p.clearance),
            up: Requirement::Fixed(p.clearance),
            growth_per_year: p.growth_per_year,
            years: p.years,
            buffer: p.buffer,
            fall_in: true,
            root_ball: p.root_ball,
            fall_through_ground: p.fall_through_ground,
            allowance: Requirement::Fixed(p.fall_allowance),
            min_tree_height: p.min_tree_height,
            max_tree_height: p.max_tree_height,
            base_limit: (true, DEFAULT_MAX_BASE_GROUND_DISTANCE),
            search: DEFAULT_SEARCH_DISTANCE,
            // On by default (decided 2026-11-12: "swing arc on for both");
            // settings saved without the key keep it off.
            arc: true,
            steps: WindSteps::default(),
            ice: (Ice::Off, 5.0),
            keep: p.keep,
            site_distance: ohl_clearance::work_sites::DEFAULT_DISTANCE,
            iso: (false, IsoParams::default()),
            calculation: None,
        }
    }
}

/// A requirement's single distance, the largest of its rows or its base:
/// for the drawings, and what a check starts from before it knows the
/// wires' voltages (it takes the distance of each wire's own; how far
/// points are read goes by them too, [`VegetationParams::read_width`]).
fn largest(r: &Requirement) -> f64 {
    match r {
        Requirement::Fixed(d) => *d,
        Requirement::ByVoltage(rows) => rows.iter().map(|x| x.1).fold(0.0, f64::max),
        Requirement::Formula { base, .. } => *base,
    }
}

impl Settings {
    /// The check's parameters.
    pub fn params(&self) -> VegetationParams {
        let by = |r: &Requirement| r.by_voltage().then(|| r.clone());
        VegetationParams {
            clearance: largest(&self.clearance),
            growth_per_year: self.growth_per_year,
            years: self.years,
            buffer: self.buffer,
            fall_in: self.fall_in,
            root_ball: self.root_ball,
            fall_through_ground: self.fall_through_ground,
            fall_allowance: largest(&self.allowance),
            min_tree_height: self.min_tree_height,
            max_tree_height: self.max_tree_height,
            max_base_ground_distance: self.base_limit.0.then_some(self.base_limit.1),
            keep: self.keep,
            clearance_by_voltage: by(&self.clearance),
            allowance_by_voltage: by(&self.allowance),
            rectangle: self.by_rectangle.then(|| Rectangle {
                across: self.across.clone(),
                up: self.up.clone(),
            }),
            keep_all: true,
            structures: ohl_line::StructuresInSolve::default(),
        }
    }

    /// The classes checked: those chosen, else those with the role
    /// vegetation in `scheme`.
    pub fn classes_of(&self, scheme: &ohl_lidar::ClassScheme) -> Vec<u8> {
        if self.classes.is_empty() {
            scheme.codes_with_role("vegetation")
        } else {
            self.classes.clone()
        }
    }

    /// A preset's values put in (those it gives), and its wind steps.
    pub fn apply(&mut self, p: &VegetationPreset, wind: Option<WindSteps>) {
        if !p.classes.is_empty() {
            self.classes = p.classes.clone();
        }
        if let Some(r) = &p.clearance {
            // A preset's clearance is a radial one.
            self.clearance = r.clone();
            self.by_rectangle = false;
        }
        if let Some(r) = &p.fall_allowance {
            self.allowance = r.clone();
        }
        let set = |to: &mut f64, v: Option<f64>| {
            if let Some(v) = v {
                *to = v;
            }
        };
        set(&mut self.growth_per_year, p.growth_per_year);
        set(&mut self.years, p.years);
        set(&mut self.buffer, p.buffer);
        set(&mut self.root_ball, p.root_ball);
        set(&mut self.min_tree_height, p.min_tree_height);
        set(&mut self.max_tree_height, p.max_tree_height);
        set(&mut self.search, p.search_distance);
        if let Some(d) = p.max_base_ground_distance {
            self.base_limit = (true, d);
        }
        if let Some(f) = p.fall_through_ground {
            self.fall_through_ground = f;
        }
        if let Some(f) = p.fall_in {
            self.fall_in = f;
        }
        if let Some(w) = wind {
            // The arc of a `[wind]` table turns the swing arc on; its
            // steps and sides are the steps'.
            self.arc |= w.arc;
            self.steps = WindSteps { arc: false, ..w };
        }
        if let Some(a) = p.swing_arc {
            self.arc = a;
        }
    }

    /// As saved (JSON), with the weather cases' names.
    pub fn to_json(&self, cases: &[String]) -> Value {
        let mut out = json!({
            "classes": self.classes,
            "cases": cases,
            "clearance": self.clearance.to_toml(),
            "growth_per_year": self.growth_per_year,
            "years": self.years,
            "buffer": self.buffer,
            "fall_in": self.fall_in,
            "root_ball": self.root_ball,
            "fall_through_ground": self.fall_through_ground,
            "fall_allowance": self.allowance.to_toml(),
            "min_tree_height": self.min_tree_height,
            "max_tree_height": self.max_tree_height,
            "max_base_ground_distance": self.base_limit.0.then_some(self.base_limit.1),
            "search_distance": self.search,
            "swing_arc": self.arc,
            "band_margin": self.steps.band_margin,
            "jumper_band_margin": self.steps.jumper_band_margin,
            "band_spacing": self.steps.band_levels.spacing,
            "band_levels": self.steps.band_levels.count,
            "wind_steps": self.steps.stepped,
            "wind_step": self.steps.step,
            "wind_sides": self.steps.sides.as_str(),
            "unbalanced_ice": self.ice.0.key(),
            "unbalanced_ice_value": self.ice.1,
            "keep": self.keep,
            "calculation": self.calculation.map(|c| c.name()),
            "isoclearance": self.iso.0.then(|| json!({
                "interval": self.iso.1.interval,
                "max_level": self.iso.1.max_level,
                "spacing": self.iso.1.spacing,
            })),
        });
        if self.site_distance != Self::default().site_distance {
            out["site_distance"] = json!(self.site_distance);
        }
        // Written only when used: the settings of a radial check as before.
        if self.by_rectangle {
            out["clearance_across"] = json!(self.across.to_toml());
            out["clearance_up"] = json!(self.up.to_toml());
        }
        out
    }

    /// Read back from [`Settings::to_json`]: the settings and the cases'
    /// names.
    pub fn from_json(v: &Value) -> Result<(Self, Vec<String>), String> {
        let d = Self::default();
        let num = |k: &str, or: f64| v.get(k).and_then(Value::as_f64).unwrap_or(or);
        let req = |k: &str, or: &Requirement| -> Result<Requirement, String> {
            match v.get(k).and_then(Value::as_str) {
                Some(t) => Requirement::parse(t).map_err(|e| format!("{k}: {e}")),
                None => Ok(or.clone()),
            }
        };
        let cases = v
            .get("cases")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|c| c.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let base = v.get("max_base_ground_distance").and_then(Value::as_f64);
        let mut iso = IsoParams::default();
        let iso_on = match v.get("isoclearance") {
            Some(Value::Object(o)) => {
                let n = |k: &str, or: f64| o.get(k).and_then(Value::as_f64).unwrap_or(or);
                iso.interval = n("interval", iso.interval);
                iso.max_level = n("max_level", iso.max_level);
                iso.spacing = n("spacing", iso.spacing);
                true
            }
            _ => false,
        };
        Ok((
            Self {
                classes: v
                    .get("classes")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|c| c.as_u64().and_then(|c| u8::try_from(c).ok()))
                            .collect()
                    })
                    .unwrap_or_default(),
                clearance: req("clearance", &d.clearance)?,
                by_rectangle: v.get("clearance_across").is_some(),
                across: req("clearance_across", &d.across)?,
                up: req("clearance_up", &d.up)?,
                growth_per_year: num("growth_per_year", d.growth_per_year),
                years: num("years", d.years),
                buffer: num("buffer", d.buffer),
                fall_in: v
                    .get("fall_in")
                    .and_then(Value::as_bool)
                    .unwrap_or(d.fall_in),
                root_ball: num("root_ball", d.root_ball),
                fall_through_ground: v
                    .get("fall_through_ground")
                    .and_then(Value::as_bool)
                    .unwrap_or(d.fall_through_ground),
                allowance: req("fall_allowance", &d.allowance)?,
                min_tree_height: num("min_tree_height", d.min_tree_height),
                max_tree_height: num("max_tree_height", d.max_tree_height),
                base_limit: (base.is_some(), base.unwrap_or(d.base_limit.1)),
                search: num("search_distance", d.search),
                arc: v.get("swing_arc").and_then(Value::as_bool).unwrap_or(false),
                steps: WindSteps {
                    stepped: v
                        .get("wind_steps")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    step: num("wind_step", d.steps.step),
                    sides: v
                        .get("wind_sides")
                        .and_then(Value::as_str)
                        .and_then(|s| WindSides::parse(s).ok())
                        .unwrap_or(WindSides::Both),
                    arc: false,
                    // Runs saved before 2026-10-21: the margin then fixed.
                    band_margin: num("band_margin", d.steps.band_margin),
                    // Not used by the danger-tree check (no jumpers); kept
                    // as the shared wind choice gives it.
                    jumper_band_margin: num("jumper_band_margin", d.steps.jumper_band_margin),
                    // Runs saved before 2026-11-16: the band of still air
                    // and the blowouts alone.
                    band_levels: crate::safety_volume::band_levels(v),
                },
                ice: (
                    Ice::parse(
                        v.get("unbalanced_ice")
                            .and_then(Value::as_str)
                            .unwrap_or("off"),
                    ),
                    num("unbalanced_ice_value", d.ice.1),
                ),
                keep: v
                    .get("keep")
                    .and_then(Value::as_u64)
                    .map_or(d.keep, |k| k as usize),
                site_distance: num("site_distance", d.site_distance),
                iso: (iso_on, iso),
                // Runs saved before 2026-11-01: each section's own.
                calculation: v
                    .get("calculation")
                    .and_then(Value::as_str)
                    .and_then(ohl_line::condition::Calculation::parse),
            },
            cases,
        ))
    }
}

/// A questionable point (decided 2026-11-11): a vegetation point without
/// a tree base where a tree could reach a span — its fall-in not worked
/// out ([`ohl_clearance::vegetation::Questionable`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuestionablePoint {
    /// The point.
    pub point: [f64; 3],
    /// Its class.
    pub class: u8,
    /// The nearest span ([`Report::questionable_spans`]).
    pub place: u32,
    /// Its distance in plan from that span's swept volume, m.
    pub distance: f64,
    /// Why it has no base.
    pub why: ohl_clearance::vegetation::NoBase,
}

/// A worst point of a span.
#[derive(Debug, Clone, PartialEq)]
pub struct WorstPoint {
    /// The point.
    pub point: [f64; 3],
    /// Its class.
    pub class: u8,
    /// Distance to the nearest wire position's surface, m.
    pub distance: Option<f64>,
    /// Height above the ground, m.
    pub height: Option<f64>,
    /// Fall-in margin, m.
    pub fall_margin: Option<f64>,
    /// The smaller margin, m.
    pub margin: f64,
    /// By a rectangle: its horizontal and vertical distance, m.
    pub gap: Option<[f64; 2]>,
    /// Its case and position.
    pub label: u32,
}

/// One span's results.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanRow {
    /// Section.
    pub section: String,
    /// Span.
    pub span: usize,
    /// The required clearance applied, m (by a rectangle: its horizontal
    /// distance).
    pub required: f64,
    /// By a rectangle: its vertical distance, m.
    pub required_up: Option<f64>,
    /// Grow-in points.
    pub encroaching: u64,
    /// Fall-in points.
    pub fall_in: u64,
    /// The nearest point: distance, case and position.
    pub nearest: Option<(f64, u32)>,
    /// By a rectangle, the nearest point's (the deepest in it) horizontal
    /// and vertical distances and its margin, m.
    pub nearest_gap: Option<[f64; 3]>,
    /// The worst falling tree: margin, case and position.
    pub worst_fall: Option<(f64, u32)>,
    /// The worst points, worst first.
    pub worst: Vec<WorstPoint>,
}

/// What a run found (or a saved run holds).
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The spans with what was found near each.
    pub spans: Vec<SpanRow>,
    /// Every grow-in point.
    pub grow: Arc<FoundPoints>,
    /// Every danger tree (top and base).
    pub fall: Arc<FoundPoints>,
    /// The spans the points found are of (section, span).
    pub places: Vec<(String, usize)>,
    /// Every point found has its place, class and margin (not in a run
    /// saved before 2026-12-25: no work sites then).
    pub placed: bool,
    /// The cases and positions named (indices from the points and rows).
    pub labels: Vec<String>,
    /// Vegetation points read.
    pub points: u64,
    /// Wire positions checked.
    pub positions: usize,
    /// Notes.
    pub notes: Vec<String>,
    /// The questionable points listed, nearest to the wires first (at
    /// most [`ohl_clearance::vegetation::QUESTIONABLE_KEPT`]).
    pub questionable: Vec<QuestionablePoint>,
    /// How many there are in all ([`Report::questionable`] may list fewer).
    pub questionable_points: u64,
    /// The spans the questionable points are near (section, span).
    pub questionable_spans: Vec<(String, usize)>,
    /// The settings of the run.
    pub settings: Settings,
    /// Its weather cases' names.
    pub cases: Vec<String>,
    /// The isoclearance lines (a run, when asked for: not saved).
    pub lines: Option<(Vec<Contour>, f64)>,
    /// The spans something was found near, in every position checked: the
    /// report draws its cross-sections on them. They go with the result (a
    /// saved run has none, and the next run lets go of them as it starts).
    pub wires: Option<Arc<Positions>>,
    /// It ended before its last point (none: every one is checked).
    pub early: Option<Early>,
    /// The saved report it was read from, if any.
    pub saved: Option<String>,
}

impl Report {
    /// The report of a run.
    pub(crate) fn of_run(
        positions: &Positions,
        (results, found): (&[WireVegetation], &FoundBySpan),
        (required, required_up): (&[f64], Option<&[f64]>),
        params: &VegetationParams,
        settings: Settings,
        cases: Vec<String>,
        early: Option<Early>,
    ) -> Self {
        // Of a section not checked whole nothing is taken but how much.
        let mut early = early;
        let mut unchecked: HashMap<String, &mut u64> = (early.iter_mut())
            .flat_map(|e| &mut e.not_checked)
            .map(|(s, n)| (s.clone(), n))
            .collect();
        let mut labels: Vec<String> = Vec::new();
        let mut index: HashMap<usize, u32> = HashMap::new();
        let mut label = |k: Option<usize>| -> u32 {
            let Some(k) = k else {
                return u32::MAX;
            };
            *index.entry(k).or_insert_with(|| {
                labels.push(positions.describe(k));
                (labels.len() - 1) as u32
            })
        };
        let mut spans = Vec::new();
        let mut places = Vec::new();
        let steps = found.steps();
        let (mut grow, mut fall) = (FoundPoints::new(steps), FoundPoints::new(steps));
        for (k, ((s, r), req)) in (positions.spans.iter().zip(results).zip(required)).enumerate() {
            if let Some(n) = unchecked.get_mut(&s.wire.section) {
                **n += found.of_span(k).len() as u64;
                continue;
            }
            let place = places.len() as u32;
            let all = found.of_span(k);
            if all.len() > 0 {
                places.push((s.wire.section.clone(), s.wire.span));
            }
            for f in all {
                if f.grows {
                    grow.push(FoundPoint {
                        point: f.point,
                        base: None,
                        label: label(f.position),
                        place,
                        class: f.class,
                        margin: f.grow_margin.unwrap_or(f64::NAN),
                    });
                }
                if f.falls {
                    fall.push(FoundPoint {
                        point: f.point,
                        base: Some(f.base.unwrap_or(f.point)),
                        label: label(f.fall_position),
                        place,
                        class: f.class,
                        margin: f.fall_margin.unwrap_or(f64::NAN),
                    });
                }
            }
            if r.encroaching == 0 && r.fall_in == 0 && r.nearest.is_none() {
                continue;
            }
            spans.push(SpanRow {
                section: s.wire.section.clone(),
                span: s.wire.span,
                required: *req,
                required_up: required_up.map(|v| v[k]),
                encroaching: r.encroaching,
                fall_in: r.fall_in,
                nearest: r.nearest.map(|v| (v.distance, label(v.position))),
                nearest_gap: r
                    .nearest
                    .and_then(|v| v.rectangle)
                    .map(|g| [g.across, g.up, g.margin]),
                worst_fall: r
                    .worst_fall
                    .and_then(|v| v.fall_margin.map(|m| (m, label(v.fall_position)))),
                worst: r
                    .worst
                    .iter()
                    .map(|v| WorstPoint {
                        point: v.point,
                        class: v.class,
                        distance: v.distance.is_finite().then_some(v.distance),
                        height: v.height,
                        fall_margin: v.fall_margin,
                        margin: v.margin(params),
                        gap: v.rectangle.map(|g| [g.across, g.up]),
                        label: if v.fall_margin.is_some_and(|m| m < 0.0) {
                            label(v.fall_position)
                        } else {
                            label(v.position)
                        },
                    })
                    .collect(),
            });
        }
        drop(unchecked);
        Self {
            spans,
            grow: Arc::new(grow.close()),
            fall: Arc::new(fall.close()),
            places,
            placed: true,
            labels,
            points: 0,
            positions: positions.positions.len(),
            notes: Vec::new(),
            questionable: Vec::new(),
            questionable_points: 0,
            questionable_spans: Vec::new(),
            settings,
            cases,
            lines: None,
            wires: None,
            early,
            saved: None,
        }
    }

    /// Whether section `id` was checked whole.
    fn checked(&self, id: &str) -> bool {
        (self.early.iter().flat_map(|e| &e.not_checked)).all(|(s, _)| s != id)
    }

    /// Takes the questionable points of a run (`count` in all, `list`
    /// those kept): each with its span, the spans named once. Ended early,
    /// those listed of a section not checked are left out, here and in the
    /// count (one not listed counts, whatever its section).
    fn set_questionable(
        &mut self,
        positions: &Positions,
        count: u64,
        list: &[ohl_clearance::vegetation::Questionable],
    ) {
        let mut place: HashMap<usize, u32> = HashMap::new();
        let section = |q: &ohl_clearance::vegetation::Questionable| {
            positions.spans[q.span].wire.section.as_str()
        };
        let taken: Vec<_> = list.iter().filter(|q| self.checked(section(q))).collect();
        self.questionable_points = count - (list.len() - taken.len()) as u64;
        self.questionable = taken
            .into_iter()
            .map(|q| {
                let k = *place.entry(q.span).or_insert_with(|| {
                    let w = &positions.spans[q.span].wire;
                    self.questionable_spans.push((w.section.clone(), w.span));
                    (self.questionable_spans.len() - 1) as u32
                });
                QuestionablePoint {
                    point: q.point,
                    class: q.class,
                    place: k,
                    distance: q.distance,
                    why: q.why,
                }
            })
            .collect();
    }

    /// Every point found with its span and margins, a danger tree that
    /// also grows in at the same span once with both; the spans numbered
    /// as in [`Report::span_names`]. Read from the points held.
    pub fn findings(&self) -> Paired {
        Paired::of(Arc::clone(&self.grow), Arc::clone(&self.fall))
    }

    /// The names of the spans the findings are numbered by, their
    /// structures from `line`.
    pub fn span_names(&self, line: &ohl_line::Line) -> Vec<SpanName> {
        self.places
            .iter()
            .map(|(section, span)| SpanName {
                section: section.clone(),
                span: *span,
                structures: line.span_structures(section, *span),
            })
            .collect()
    }

    /// The span a questionable point is near.
    pub fn questionable_span(&self, q: &QuestionablePoint) -> Option<Selection> {
        self.questionable_spans
            .get(q.place as usize)
            .map(|(section, span)| Selection::Span {
                section: section.clone(),
                span: *span,
            })
    }

    /// Why a questionable point has no base, in words.
    pub fn why(&self, q: &QuestionablePoint) -> String {
        let (limited, limit) = self.settings.base_limit;
        q.why.words(limited.then_some(limit))
    }

    /// The case and position of `label`.
    pub fn label(&self, label: u32) -> &str {
        self.labels.get(label as usize).map_or("-", String::as_str)
    }

    /// The worst points of every span, and every point found, as CSV;
    /// each span's structures taken from `line` (2026-12-02; a point
    /// without a span: empty).
    pub fn csv(&self, line: &ohl_line::Line) -> String {
        use std::fmt::Write as _;
        let mut t = String::from(
            "section,span,from_structure,to_structure,kind,class,x,y,z,distance_m,height_m,fall_margin_m,margin_m,required_m,case_position\n",
        );
        // By a rectangle three more columns at the end.
        let wide = self.settings.by_rectangle;
        if wide {
            t.truncate(t.trim_end().len());
            t.push_str(",across_m,up_m,required_up_m\n");
        }
        let none = if wide { ",,," } else { "" };
        let digits = |v: Option<f64>, d: usize| v.map_or(String::new(), |v| format!("{v:.d$}"));
        let f = |v: Option<f64>| digits(v, 3);
        let structures = |section: &str, span: usize| {
            line.span_structures(section, span)
                .map(|s| ohl_core::text::csv_field(&s))
                .join(",")
        };
        // Ended early: the sections not checked first.
        if let Some(e) = &self.early {
            for (section, _) in &e.not_checked {
                let _ = writeln!(
                    t,
                    "{},,,,{},,,,,,,,,,{}{none}",
                    ohl_core::text::csv_field(section),
                    ohl_document::NOT_CHECKED,
                    ohl_core::text::csv_field(&e.why),
                );
            }
        }
        for s in &self.spans {
            for w in &s.worst {
                // (One that grows or falls in: as many digits as show it, in
                // the distances, the margins and what is required.)
                let seen = ohl_clearance::written::decimals;
                let d = (w.distance.filter(|_| !wide && w.margin < 0.0))
                    .map_or(3, |v| seen(v, s.required, 3))
                    .max(ohl_clearance::written::margin_digits(
                        [w.margin].into_iter().chain(w.fall_margin),
                    ));
                let _ = writeln!(
                    t,
                    "{},{},{},worst,{},{:.3},{:.3},{:.3},{},{},{},{:.d$},{:.d$},{}{}",
                    ohl_core::text::csv_field(&s.section),
                    s.span,
                    structures(&s.section, s.span),
                    w.class,
                    w.point[0],
                    w.point[1],
                    w.point[2],
                    digits(w.distance, d),
                    f(w.height),
                    digits(w.fall_margin, d),
                    w.margin,
                    s.required,
                    ohl_core::text::csv_field(self.label(w.label)),
                    if wide {
                        let gap = |k: usize| digits(w.gap.map(|g| g[k]), d);
                        format!(",{},{},{}", gap(0), gap(1), digits(s.required_up, d))
                    } else {
                        String::new()
                    },
                );
            }
        }
        // The questionable points: where and why, nothing worked out.
        for q in &self.questionable {
            let (section, span, at) = self.questionable_spans.get(q.place as usize).map_or(
                (String::new(), String::new(), ",".to_owned()),
                |(s, k)| {
                    (
                        ohl_core::text::csv_field(s),
                        k.to_string(),
                        structures(s, *k),
                    )
                },
            );
            let _ = writeln!(
                t,
                "{section},{span},{at},{},{},{:.3},{:.3},{:.3},,,,,,{none}",
                ohl_core::text::csv_field(&format!("questionable: {}", self.why(q))),
                q.class,
                q.point[0],
                q.point[1],
                q.point[2],
            );
        }
        for (kind, list) in [("grow_in", &self.grow), ("fall_in", &self.fall)] {
            for p in list.iter() {
                let _ = writeln!(
                    t,
                    ",,,,{kind},,{:.3},{:.3},{:.3},,{},,,,{}{none}",
                    p.point[0],
                    p.point[1],
                    p.point[2],
                    f(p.base.map(|b| p.point[2] - b[2])),
                    ohl_core::text::csv_field(self.label(p.label)),
                );
            }
        }
        t
    }
}

/// What the views draw of a report.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlay {
    /// Every grow-in point (shared between the views, as the others).
    pub grow: Arc<FoundPoints>,
    /// Every danger tree: its top and its base.
    pub fall: Arc<FoundPoints>,
    /// The questionable trees listed (no tree base: fall-in not checked).
    pub questionable: Arc<Vec<[f64; 3]>>,
    /// How many questionable trees there are (more than those listed,
    /// maybe).
    pub questionable_points: u64,
    /// Isoclearance lines: clearance, colour, points on the ground.
    pub lines: Vec<(f64, [u8; 3], Vec<[f64; 3]>)>,
    /// The colours of the grow-in points and of the danger trees.
    pub colors: [[u8; 3]; 2],
    /// The report is out of date: drawn dimmed ([`crate::revision`]).
    pub stale: bool,
}

impl Overlay {
    /// Every point of `report` and its lines, in `colors`.
    pub fn of(report: &Report, colors: [[u8; 3]; 2]) -> Self {
        let mut out = Self {
            colors,
            ..Self::default()
        };
        // (The report's own, not copied.)
        out.grow = Arc::clone(&report.grow);
        out.fall = Arc::clone(&report.fall);
        out.questionable = Arc::new(report.questionable.iter().map(|q| q.point).collect());
        out.questionable_points = report.questionable_points;
        if let Some((lines, top)) = &report.lines {
            for c in lines {
                let hex = ohl_drawing::isoclearance_color(c.level, *top);
                let rgb = crate::scene::rgb(&hex);
                out.lines.push((c.level, rgb, c.points.clone()));
            }
        }
        out
    }

    /// The words of the legend, per layer drawn with something on it: the
    /// layer, its colour, the words.
    pub fn legend(&self, shown: impl Fn(Layer) -> bool) -> Vec<(Layer, [u8; 3], String)> {
        let mut out = Vec::new();
        let mut add = |layer: Layer, color: [u8; 3], n: usize, words: String| {
            if n > 0 && shown(layer) {
                let stale = if self.stale { " — OUT OF DATE" } else { "" };
                out.push((layer, color, words + stale));
            }
        };
        let (grow, fall) = (self.grow.len(), self.fall.len());
        add(Layer::GrowIn, self.colors[0], grow, "grow-in".into());
        add(Layer::FallIn, self.colors[1], fall, "danger trees".into());
        let n = self.questionable.len();
        let mut words = String::from("questionable trees: fall-in not checked");
        if (n as u64) < self.questionable_points {
            words += &format!(" (the {n} nearest of {} drawn)", self.questionable_points);
        }
        add(Layer::Questionable, crate::scene::QUESTIONABLE, n, words);
        out
    }

    /// The legend at the bottom left of `rect`, `lift` px above its edge:
    /// each mark and its word in its colour, without a box; nothing when
    /// nothing is drawn or the view is small.
    pub fn paint_legend(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        lift: f32,
        shown: impl Fn(Layer) -> bool,
    ) {
        const ROW: f32 = 15.0;
        let rows = self.legend(shown);
        if rect.height() < lift + ROW * (rows.len() as f32 + 4.0) || rect.width() < 220.0 {
            return;
        }
        for (k, (layer, c, words)) in rows.iter().rev().enumerate() {
            let c =
                crate::revision::dimmed32(egui::Color32::from_rgb(c[0], c[1], c[2]), self.stale);
            let at = rect.left_bottom() + egui::vec2(18.0, -lift - ROW * (k as f32 + 0.5));
            match layer {
                Layer::GrowIn => {
                    painter.circle_filled(at, 3.0, c);
                }
                Layer::FallIn => {
                    let up = egui::vec2(0.0, 5.0);
                    painter.line_segment([at - up, at + up], egui::Stroke::new(2.0, c));
                    painter.circle_filled(at - up, 2.5, c);
                }
                _ => paint_cross(painter, at, c),
            }
            painter.text(
                at + egui::vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                words,
                egui::FontId::proportional(11.0),
                c,
            );
        }
    }
}

/// The layers the report is drawn on.
pub const LAYERS: [Layer; 4] = [
    Layer::GrowIn,
    Layer::FallIn,
    Layer::Questionable,
    Layer::Isoclearance,
];

/// The mark of a questionable tree in the plan, the profile and the
/// legend: a cross, 8 px across.
pub fn paint_cross(painter: &egui::Painter, at: egui::Pos2, c: egui::Color32) {
    let d = 4.0;
    for s in [1.0, -1.0] {
        let e = egui::vec2(d, s * d);
        painter.line_segment([at - e, at + e], egui::Stroke::new(1.8, c));
    }
}

/// What the panel asks of the application.
#[derive(Default)]
pub struct Out {
    /// A span to go to.
    pub go: Option<Selection>,
    /// A command to apply (a run saved), with what it does.
    pub apply: Option<(String, ohl_session::Command)>,
    /// A preset to apply (its plugin, the preset): its weather cases
    /// missing from the project created, then selected.
    pub preset: Option<(String, RulePresetChecked)>,
    /// A box to bring into the views (a work site, a point of it).
    pub frame: Option<[[f64; 3]; 2]>,
    /// The colours of the two layers chosen.
    pub colors: Option<[[u8; 3]; 2]>,
    /// A section of the user guide to open.
    pub guide: Option<&'static str>,
}

/// The Vegetation panel.
#[derive(Default)]
pub struct VegetationWindow {
    /// Shown (closed: its layers are taken off the views).
    pub open: bool,
    /// **Use local conditions** (decided 2026-11-03): the clearances with the structures'
    /// wind for clearances and wire ice on their spans.
    pub local: bool,
    /// Weather cases ticked (indices in the model's cases).
    pub cases: Vec<usize>,
    /// The settings.
    pub settings: Settings,
    pub(crate) job: Job<Report>,
    /// The points along the sections chosen.
    count: Count,
    /// Counts the reports taken (a new one is drawn).
    generation: u64,
    /// The results table's rows, by the answers taken (runs, saved runs
    /// shown) and the report's spans.
    rows: check_ui::CachedRows<(u64, u64, usize)>,
    /// The work sites of the report shown.
    pub(crate) sites: SitesView,
    /// What the views draw now: shown, report, colours.
    drawn: Option<(bool, u64, [[u8; 3]; 2])>,
    /// The Save row; a saved run shown: what changed since it was saved,
    /// when it was read (none: unchanged then, tracked live since).
    saving: Saving,
    /// The preset chosen (plugin, preset).
    pub preset: Option<(usize, usize)>,
    /// The colour tool open: which layer (0 grow-in, 1 fall-in).
    color_tool: Option<(usize, crate::color_tool::ColorTool)>,
    /// The case names a preset selects, once the model has them.
    pending_cases: Option<Vec<String>>,
    /// The circuits, routes and sections checked (decided 2026-10-27).
    pub scope: check_ui::Scope,
    /// The setup kept in the project ([`SETTING`]).
    kept: check_ui::Kept,
}

/// The Save row's words.
const SAVE_WORDS: SaveWords = SaveWords {
    label: "save as",
    hover: "Keep this run (its settings, cases, results and every point found) in Checks › \
            Performed checks; reopened from there",
    greyed: "Run the check first (in a project you may edit)",
    replace: "Replace the saved run",
    nameless: "give the run a name",
};

/// Added to the note on questionable trees where the point cloud has
/// ground points and the checks' ground is not built from them.
const BUILD_GROUND: &str = ". The point cloud has ground points: build the ground from them \
    (Project › Terrain › Terrain surfaces, Build from LiDAR) and choose it for the checks";

/// The ground the checks use, in words (a saved run says whether it
/// changed since).
fn ground_key(model: &Model) -> String {
    format!(
        "{}|{}",
        model.ground_source,
        model.check_surface.clone().unwrap_or_default()
    )
}

impl VegetationWindow {
    /// Opens the panel on the case shown (ticked, if nothing is).
    pub fn show(&mut self, case: usize) {
        self.open = true;
        if self.cases.is_empty() {
            self.cases.push(case);
        }
    }

    /// Sets the name a run is saved as (tests).
    #[cfg(test)]
    pub fn set_save_name(&mut self, name: &str) {
        self.saving.name = name.to_owned();
    }

    /// The last run's answer, and whether one runs.
    #[cfg(test)]
    pub fn result(&self) -> (Option<&Result<Report, String>>, bool) {
        (self.job.result.as_ref(), self.job.running())
    }

    /// The report shown.
    fn report(&self) -> Option<&Report> {
        match &self.job.result {
            Some(Ok(r)) => Some(r),
            _ => None,
        }
    }

    /// The isoclearance lines of the report shown while the panel is
    /// open, for the drawings.
    pub fn isoclearance_lines(&self) -> Option<Arc<crate::drawings::IsoLines>> {
        if !self.open {
            return None;
        }
        let (lines, top) = self.report()?.lines.as_ref()?;
        Some(Arc::new((
            lines.iter().map(|c| (c.level, c.points.clone())).collect(),
            *top,
        )))
    }

    /// What the views should draw, when it changed since the last call:
    /// the report shown while the panel is open (in the model's colours),
    /// nothing once it is closed.
    pub fn overlay_change(&mut self, model: &Model) -> Option<Overlay> {
        let shown = self.open && self.report().is_some();
        let key = (shown, self.generation, model.vegetation_colors);
        check_ui::drawn_anew(&mut self.drawn, key)?;
        Some(match (shown, self.report()) {
            (true, Some(r)) => Overlay::of(r, model.vegetation_colors),
            _ => Overlay::default(),
        })
    }

    pub(crate) fn start(&mut self, model: &Model, ctx: &egui::Context) {
        if self.job.must_wait(model) {
            return;
        }
        let Some(spec) = model.cloud.clone() else {
            self.job.result = Some(Err(crate::cloud_choice::no_cloud(model)));
            return;
        };
        let classes = self.settings.classes_of(&model.scheme);
        if classes.is_empty() {
            self.job.result = Some(Err(format!(
                "no class chosen, and no class of \"{}\" has the role vegetation",
                model.scheme.name
            )));
            return;
        }
        let cases = check_ui::ticked_cases(model, &self.cases);
        if cases.is_empty() {
            self.job.result = Some(Err("tick a weather case".into()));
            return;
        }
        let s = &self.settings;
        let grow_in = if s.by_rectangle {
            vec![
                ("horizontal distance", &s.across),
                ("vertical distance", &s.up),
            ]
        } else {
            vec![("required clearance", &s.clearance)]
        };
        for (what, r) in grow_in.into_iter().chain([("allowance A", &s.allowance)]) {
            // One distance may be 0 m (no allowance); a table or formula
            // must be complete.
            if r.by_voltage()
                && let Some(e) = r.problem()
            {
                self.job.result = Some(Err(format!("{what}: {e}")));
                return;
            }
        }
        self.saving.stale = None;
        // The line with the local conditions when ticked (the wind for
        // clearances), by the calculation chosen (2026-11-01; none: each
        // section's own).
        // On the scope's sections (each span's vegetation is its own).
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let (scope, ticked) = (self.scope.clone(), self.local);
        let library = model.library.clone();
        let ground = model.ground_for_checks();
        let mut ground_notes: Vec<String> =
            crate::check_ground::warning(model).into_iter().collect();
        ground_notes.extend(crate::check_ground::missing_notes(model, [None], true));
        // Questionable trees where the cloud has the ground they lack.
        let build_ground = if crate::check_ground::of_checks(model).lidar_cell.is_none()
            && crate::surfaces::lidar_classes(model)
                .iter()
                .any(|(_, _, n, ground)| *ground && *n > 0)
        {
            BUILD_GROUND
        } else {
            ""
        };
        let settings = self.settings.clone();
        let mut params = settings.params();
        params.structures = model.line.solver.structures;
        let options = PositionOptions {
            swing_arc: settings.arc,
            wind_steps: settings.steps.stepped.then_some(settings.steps),
            jumpers: false,
            band_margin: settings.steps.band_margin,
            band_levels: settings.steps.band_levels,
            ..PositionOptions::default()
        };
        let ice = match settings.ice.0 {
            Ice::Off => None,
            Ice::OfCase => Some(UnbalancedIce::CaseIce),
            Ice::Thickness => Some(UnbalancedIce::ExtraThickness(settings.ice.1 / 1000.0)),
            Ice::Extra => Some(UnbalancedIce::ExtraLoad(settings.ice.1)),
            Ice::Concentrated => Some(UnbalancedIce::Concentrated(settings.ice.1)),
        };
        let corridor_width = settings.search;
        let iso = settings.iso.0.then_some(settings.iso.1);
        let noise = model.scheme.codes_with_role("noise");
        let origin = model.origin;
        let names: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
        // The wires in scope (decided 2026-10-27): solved with everything
        // their solution reads, the others' spans left out of the check.
        let scope_note = (!self.scope.whole()).then(|| {
            format!(
                "scope: {}; only the points along these sections are read",
                check_ui::scope_words(&model.line, &self.scope, true)
            )
        });
        // Neither the arc nor the steps, a windy case: said (safe side).
        let blowouts_only = !settings.arc
            && !settings.steps.stepped
            && cases.iter().any(|c| c.wind_pressure.si() > 0.0);
        let cancel = self.job.cancel_token();
        let asked = self.asked(model);
        let how = How::now();
        // (Stop: the sections finished are shown.)
        self.job.gives_finished = true;
        let going = Arc::new(Going::default());
        let shown = Arc::clone(&going);
        self.job.tell(move |elapsed| Some(shown.say(elapsed)));
        self.count.starts();
        // (Never two runs' wires at once.)
        if let Some(Ok(r)) = &mut self.job.result {
            r.wires = None;
        }
        self.job.start_at(ctx, model.revision(), asked, move || {
            use ohl_io::vegetation_batches::{self, Batches, Pieces, metres, millimetres};
            let started = std::time::Instant::now();
            // Exit clause: ~1 µs a point and position set; an hour is far
            // beyond what a line needs. Stop cancels it.
            let budget = ohl_core::budget::Budget::new()
                .time_limit(LIMIT)
                .cancel_token(cancel.clone());
            let on = RunOn::of(&copy, &scope, Reads::Own);
            let local = crate::local_solve::prepare(on.line(&copy.line), ticked, LOCAL.0);
            drop(copy);
            let line = ohl_clearance::calculation::line_for(local.line(), settings.calculation)
                .into_owned();
            let mut positions = ohl_clearance::positions::solve_positions(
                &line, &library, &cases, options, &budget,
            )?;
            if let Some(keep) = on.checked() {
                // (The scope of the check: the others' spans left out.)
                positions.retain_spans(|s| keep.contains(&s.wire.section));
            }
            on.exact_notes(&line, &mut positions.notes);
            // The points along the sections asked for alone, whatever routes
            // are worked on (2026-12-29): each span's vegetation is its own,
            // and the strip is as wide as the check looks from its wires.
            let covered = if how.whole_line {
                on.along(&line)
            } else {
                on.along_checked(&line)
            };
            let source = ohl_pointcloud::of_spec::open_whole(&spec)?;
            // As far as the check looks from any wire in any position, by
            // the largest distances required at the wires' voltages.
            let mut width = corridor_width.max(params.read_width(&positions, &covered));
            let mut notes = on.notes();
            notes.extend(local.with_reference());
            // Withheld points (O41): said, never gone silently.
            notes.extend(crate::lidar_edit::withheld_note(
                &crate::lidar_edit::withheld_of(&spec)?,
                |c| classes.contains(&c),
            ));
            notes.extend(ohl_clearance::solve_notes::of(
                local.line(),
                Some(&library),
                [],
                ohl_clearance::solve_notes::Check {
                    // (Said by the check itself.)
                    rigid: false,
                    sections: on.checked(),
                    // (`solve_positions`: every set's positions.)
                    every_set: true,
                    ..ohl_clearance::solve_notes::Check::below(&[None])
                },
            ));
            if blowouts_only {
                notes.push(BLOWOUTS_ONLY.to_owned());
            }
            notes.extend(scope_note);
            if let Some(mode) = ice {
                // (Read for this, none held, and again to be checked.)
                let reach = params.reach(&positions.voltages());
                let mut near = ohl_clearance::vegetation::SpansNear::new(&positions, reach);
                source.visit(
                    Some(&ohl_lidar::Corridor::along_spans(&covered, width)),
                    Some(&classes),
                    &budget,
                    &mut |x, y, z, _| {
                        let [x, y, _] = metres(millimetres([x, y, z], origin), origin);
                        near.add([x, y]);
                    },
                )?;
                let spans = near.spans();
                let solves = ohl_clearance::positions::add_unbalanced_ice(
                    &mut positions,
                    &line,
                    &library,
                    &cases,
                    mode,
                    &spans,
                    &budget,
                )?;
                notes.push(format!(
                    "unbalanced ice: {} of {} spans with vegetation within reach, {solves} solves",
                    spans.len(),
                    positions.spans.len()
                ));
                // A wire with more ice on its own span swings further out.
                width = width.max(params.read_width(&positions, &covered));
            }
            // (After the unbalanced ice: its solves left out are said too.)
            notes.extend(positions.notes.iter().cloned());
            // Where the cloud has no points as far as the check looks
            // (2026-12-26).
            let gaps = source.gaps(
                &ohl_lidar::Corridor::along_spans(
                    &covered,
                    params.read_width(&positions, &covered),
                ),
                &noise,
                &budget,
            )?;
            notes.extend(params.scan_ends_note(&positions, &covered, &gaps, &budget)?);
            let positions = Arc::new(positions);
            let mut check =
                VegetationCheck::with_positions(Arc::clone(&positions), &classes, params.clone())
                    .on_steps(ohl_clearance::found::Steps {
                        per: 1000.0,
                        origin,
                    });
            // A voltage above a distance table's last row: warned (decided
            // 2026-10-27).
            notes.extend(check.warnings().iter().map(|w| format!("warning: {w}")));
            let pieces = Pieces::along(&covered, width, how.side);
            going.begin();
            let ended = vegetation_batches::check(
                &mut check,
                &Batches {
                    source: source.as_ref(),
                    pieces: &pieces,
                    classes: &classes,
                    origin,
                    ground: ground.as_deref(),
                    size: how.batch,
                    limit: &how.limit(cancel.clone()),
                    cancel,
                    progress: Some(&going.points),
                },
            )?;
            // Ended early (2026-12-29): the sections checked whole stay.
            let early = Early::of(&ended, &pieces, &covered, going.points.share())?;
            if let Some(e) = &early {
                notes.insert(0, e.note());
            }
            notes.extend(check.too_tall_note().map(|n| format!("warning: {n}")));
            notes.extend(ground_notes);
            if params.fall_in && ground.is_none() {
                notes.push(format!(
                    "{}: trees that could fall onto a wire: no ground surface to take their \
                     height from. A tree outside the clearance can still reach a wire when it \
                     falls. Safe: a ground surface",
                    ohl_clearance::not_checked::MARK
                ));
            } else if check.without_ground > 0 {
                notes.push(format!(
                    "{} points without a tree base (no fall-in check): {} with no ground below them, {} with no ground point within the distance",
                    check.without_ground,
                    check.without_ground - check.ground_too_far,
                    check.ground_too_far
                ));
            }
            let lines = match (iso, ground.as_deref()) {
                (Some(_), _) if early.is_some() => {
                    notes.push("the run ended early: no isoclearance lines".into());
                    None
                }
                (Some(iso), Some(g)) => {
                    let area = ohl_lidar::Corridor::along_spans(&covered, corridor_width);
                    let bounds = area.bounds().ok_or("no span to draw the lines along")?;
                    let found = ohl_clearance::isoclearance::isoclearance(
                        &positions,
                        g,
                        bounds,
                        &|x, y| area.contains(x, y),
                        &iso,
                        &budget,
                    )?;
                    Some((found.contours, iso.max_level))
                }
                (Some(_), None) => {
                    notes.push("no ground surface: no isoclearance lines".into());
                    None
                }
                _ => None,
            };
            let read = check.points;
            let required = check.required().to_vec();
            let required_up = check.required_up().map(<[f64]>::to_vec);
            // The questionable points (2026-11-11): none silently
            // unchecked.
            let questionable_points = check.questionable_points;
            let questionable = check.questionable().to_vec();
            if let Some(n) = ohl_clearance::vegetation::questionable_note(
                questionable_points,
                questionable.len(),
                check.fall_reach(),
            ) {
                notes.push(n + build_ground);
            }
            let (results, found) = check.finish_found();
            let mut report =
                Report::of_run(
                    &positions,
                    (&results, &found),
                    (&required, required_up.as_deref()),
                    &params,
                    settings,
                    names,
                    early,
                );
            drop((results, found));
            report.set_questionable(&positions, questionable_points, &questionable);
            report.points = read;
            report.notes = notes;
            report.lines = lines;
            // (The check has let go of them: nothing is copied.)
            let mut positions = Arc::unwrap_or_clone(positions);
            let found: BTreeSet<(&str, usize)> =
                (report.places.iter()).map(|(s, k)| (s.as_str(), *k)).collect();
            positions.retain_spans(|s| found.contains(&(s.wire.section.as_str(), s.wire.span)));
            report.wires = Some(Arc::new(positions));
            local.finish(LOCAL.1, started.elapsed());
            Ok(report)
        });
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]). The colours of the layers and the
    /// preset chosen are shown only.
    fn asked(&self, model: &Model) -> crate::revision::Asked {
        let mut rest = self.settings.clone();
        // The distances of the way not taken change nothing.
        let unused = Settings::default();
        if rest.by_rectangle {
            rest.clearance = unused.clearance;
        } else {
            (rest.across, rest.up) = (unused.across, unused.up);
        }
        // It sorts the findings only.
        rest.site_distance = unused.site_distance;
        let steps = std::mem::take(&mut rest.steps);
        let a = crate::revision::Asked::nothing()
            .the(
                "the weather cases",
                &crate::revision::case_names(model, self.cases.iter().copied()),
            )
            .the("the scope", &self.scope)
            .the("the tick Use local conditions", &self.local)
            .the("the settings", &rest)
            .the(
                "the wind steps",
                &steps
                    .stepped
                    .then_some((steps.step, steps.sides, steps.arc)),
            );
        // The band's margin (2026-10-21) and levels (2026-11-16): with the
        // arc on only.
        if rest.arc {
            a.the("the band margin", &steps.band_margin)
                .the("the band levels", &steps.band_levels)
        } else {
            a
        }
    }

    /// What the report shown was computed from that changed since, or was
    /// asked otherwise than the panel is set now, in words (`None`:
    /// nothing, or no report): the line, the LiDAR points, the ground
    /// ([`crate::revision`]); a saved run: since it was saved.
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.report()?;
        match &self.saving.stale {
            Some(s) => Some(s.clone()),
            None => self.job.out_of_date(model, USES, || self.asked(model)),
        }
    }

    /// The saved run `r` shown (its settings, cases and results; its
    /// layers drawn), with what changed since it was saved.
    pub fn load_saved(&mut self, r: &CheckReport, model: &Model) -> Result<(), String> {
        let (report, params) = saved::read(r)?;
        // What changed since: the line by its fingerprints, the points by
        // their state, the ground by its source.
        let kept = |key: &str| params.get(key).and_then(Value::as_str);
        let points = model
            .session()
            .is_some_and(|s| kept("points_state") != Some(&s.points_state()));
        let ground = kept("ground") != Some(&ground_key(model));
        self.saving.stale = field_saved::changed_since_with(
            r,
            model,
            points
                .then_some("the LiDAR points")
                .into_iter()
                .chain(ground.then_some("the ground")),
        );
        self.settings = report.settings.clone();
        self.cases = check_ui::cases_by_name(model, &report.cases);
        // The scope and the tick it was run with (saved since 2026-12-24;
        // before, the panel's stay: its notes say what it covers).
        if let Some(s) = field_saved::part(&params, "scope") {
            self.scope = s;
        }
        if let Some(l) = field_saved::part(&params, "local") {
            self.local = l;
        }
        // Unchanged: tracked from now on, as a run.
        let asked = self.asked(model);
        self.job
            .stamp
            .set(crate::revision::saved_revision(&params, model), asked);
        self.saving.name = r.id.clone();
        self.job.result = Some(Ok(report));
        self.generation += 1;
        self.open = true;
        Ok(())
    }

    /// The run shown as a report named `name` of the performed checks.
    pub(crate) fn to_check_report(&self, model: &Model, name: &str) -> Result<CheckReport, String> {
        let report = self.report().ok_or("run the check first")?;
        crate::revision::refuse_to_save(self.out_of_date(model))?;
        let mut parameters = report.settings.to_json(&report.cases);
        parameters["points_state"] = json!(model.session().map(|s| s.points_state()));
        parameters["ground"] = json!(ground_key(model));
        // (The panel's are the run's: refused above otherwise.)
        parameters["scope"] = json!(self.scope);
        parameters["local"] = json!(self.local);
        // The parameters are as before: version 1 (the results' version
        // rises with the questionable points, `saved::results`).
        parameters["version"] = json!(BEFORE_QUESTIONABLE_VERSION);
        // The ice and wind per stretched or unstretched metre (2026-10-21).
        parameters["loads_per"] = json!(self.job.stamp.loads_per(model).as_str());
        let (enc, fall) = report
            .spans
            .iter()
            .fold((0, 0), |(e, f), r| (e + r.encroaching, f + r.fall_in));
        let head = (report.early.as_ref()).map_or(String::new(), |e| format!("{}; ", e.words()));
        let summary = format!(
            "{head}{} vegetation points; grow-in {enc}, fall-in {fall} ({} and {} points listed)",
            report.points,
            report.grow.len(),
            report.fall.len()
        ) + &crate::run_on::after_summary(&report.notes);
        field_saved::report(
            model,
            (CHECK_ID, CHECK_TITLE),
            name,
            summary,
            parameters,
            saved::results(report)?,
        )
    }

    /// The panel (a window, or a dock panel); what it asks of the app.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        presets: &[crate::rule_editor::PluginPresets],
        palette: &mut crate::color_tool::Palette,
    ) -> Out {
        let (was, answers) = (self.job.running(), self.job.generation);
        self.job.poll();
        // (Ended early: the time is of the share checked.)
        if self.job.generation != answers
            && let Some(Ok(Report { early: Some(e), .. })) = &self.job.result
        {
            self.job.units = (self.job.units as f64 * e.share) as usize;
        }
        if was && !self.job.running() {
            self.generation += 1;
        }
        if let Some(names) = self.pending_cases.take() {
            let found: Vec<usize> = check_ui::cases_by_name(model, &names);
            if found.len() == names.len() {
                self.cases = found;
            } else {
                self.pending_cases = Some(names);
            }
        }
        let mut out = Out::default();
        if !self.open {
            return out;
        }
        let mut open = true;
        let mut again = false;
        let stale = self.out_of_date(model);
        let why = self.why_not_run(model);
        let findings = self.report().map(|r| {
            r.spans
                .iter()
                .filter(|s| s.encroaching > 0 || s.fall_in > 0)
                .count()
                + r.early.as_ref().map_or(0, |e| e.not_checked.len())
        });
        help::window(
            ctx,
            crate::dockable::Panel::Vegetation,
            CHECK_TITLE,
            // Taller than the other checks' (2026-12-26): its table has the
            // open questionable trees below.
            [860.0, 860.0],
            &mut open,
            |ui| {
                // Out of date: said at the top, Run again beside.
                if let Some(what) = &stale
                    && self.report().is_some()
                {
                    again = crate::revision::banner(ui, what, !self.job.running() && why.is_none());
                }
                // Two tabs (decided 2026-10-27): the setup scrolls, the
                // results fill theirs; Run in the footer, always visible.
                let tab = check_ui::tabs(
                    ui,
                    PANEL,
                    findings,
                    self.job.generation,
                    why.is_some() && !self.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, PANEL, |ui| {
                        if let Some(a) =
                            check_ui::section(ui, 1, "What it checks", Some("1-what-it-checks"))
                        {
                            out.guide = Some(a);
                        }
                        help::explain(
                            ui,
                            "Vegetation near the wires of the cases ticked, now and after growth, \
                             and trees that could fall onto them turning about their root ball.",
                            "Grow-in: every vegetation point within the clearance c plus the \
                             growth g and the buffer b of a wire in any of its positions. \
                             Fall-in: a tree (a point above its base on the ground) that, \
                             falling about its root ball, would come within the allowance A of \
                             a wire.",
                        );
                        check_ui::how_computed(
                            ui,
                            PANEL,
                            "The wires are solved in every position of the weather cases ticked \
                             (still air, each side, the wind steps or the swing arc, unbalanced \
                             ice). Every LiDAR point of the vegetation classes within the search \
                             distance is measured to the nearest wire surface in any position: \
                             closer than c + g + b, it grows in (by a rectangle: nearer than \
                             the horizontal and the vertical distance, each + g + b, of one \
                             wire point). A point's tree base is the \
                             ground below it (or the nearest ground point); the tree falls about \
                             the root ball's edge in every direction of its sector, and comes \
                             within A of a wire: a danger tree.",
                            |ui| {
                                ui.horizontal(|ui| {
                                    help::falling_tree(
                                        ui,
                                        self.settings.root_ball,
                                        largest(&self.settings.allowance),
                                    );
                                });
                            },
                        );
                        ui.separator();
                        // The grey lines in the (?) of their section or
                        // field (check pages' guidelines §6, decided
                        // 2026-11-12); warnings, what blocks Run and the
                        // solves stay written.
                        if let Some(a) = check_ui::section_help(
                            ui,
                            2,
                            "Scope",
                            Some("2-scope"),
                            Some(SCOPE_HELP),
                        ) {
                            out.guide = Some(a);
                        }
                        let names: Vec<String> =
                            model.cases.iter().map(|c| c.case.name.clone()).collect();
                        // The circuits, routes and sections checked (decided
                        // 2026-10-27: "some of them we will model but we
                        // don't need them checked").
                        check_ui::ScopePicker::new(PANEL, &model.line)
                            .route_of(model, check_ui::Others::Ticked)
                            .wires(&mut self.scope, true)
                            .cases(check_ui::Cases::Many(&names, &mut self.cases))
                            .ui(ui);
                        ui.horizontal_wrapped(|ui| {
                            let groups = crate::case_groups::groups(model);
                            crate::case_groups::pick_indices(ui, model, &groups, &mut self.cases);
                        });
                        ui.separator();
                        if let Some(a) = check_ui::section_help(
                            ui,
                            3,
                            "Rules",
                            Some("3-rules"),
                            Some(RULES_HELP),
                        ) {
                            out.guide = Some(a);
                        }
                        self.preset_ui(ui, model, presets, &mut out);
                        ui.separator();
                        self.rule_values_ui(ui, model, &mut out);
                        ui.separator();
                        // The modelling settings, folded (check pages'
                        // guidelines); the colours in the views after.
                        check_ui::model_section(ui, PANEL, 4, |ui| {
                            self.settings_ui(ui, model, &mut out);
                            ui.separator();
                            self.search_ui(ui, model, &mut out);
                        });
                        ui.separator();
                        if let Some(a) = check_ui::section_help(
                            ui,
                            5,
                            "Colours in the views",
                            Some("5-colours-in-the-views"),
                            Some(COLOURS_HELP),
                        ) {
                            out.guide = Some(a);
                        }
                        self.colors_ui(ui, model);
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, PANEL, |ui| {
                        let Some(report) = check_ui::found(ui, &self.job.result) else {
                            return;
                        };
                        // The table's rows: built once per answer (a run's,
                        // or a saved run's shown).
                        let key = (self.job.generation, self.generation, report.spans.len());
                        let line = &model.line;
                        let rows = self.rows.get_or_build(key, || table_rows(report, line));
                        let mut sites = SitesUi {
                            view: &mut self.sites,
                            answer: (self.job.generation, self.generation),
                            distance: &mut self.settings.site_distance,
                            stale: stale.as_deref(),
                        };
                        if let Some(go) = report_ui(ui, report, line, rows, &mut sites) {
                            out.go = Some(go);
                        }
                        out.frame = self.sites.go.take();
                        self.save_ui(ui, model, &mut out);
                    }),
                }
                again |= help::footer(ui, PANEL, |ui| {
                    let scope =
                        check_ui::run_words(ui.ctx(), PANEL, model, &self.scope, true, true);
                    let local = &mut self.local;
                    let plan = self.count.plan(
                        ui.ctx(),
                        model,
                        &self.scope,
                        self.settings.classes_of(&model.scheme),
                        self.settings.search,
                        self.cases.len(),
                        |units| self.job.estimate(units),
                    );
                    check_ui::job_footer(
                        ui,
                        &mut self.job,
                        why.clone(),
                        "Solve the cases, read the vegetation points again and check every span \
                         in scope. It ends by itself at three times the time estimated for the \
                         points, at least an hour: the sections finished are then shown, the \
                         others NOT CHECKED",
                        Some(scope),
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
                    )
                });
            },
        );
        self.open = open;
        if again && why.is_none() {
            self.start(model, ctx);
        }
        // The colour tool, when open.
        if let Some((k, tool)) = &mut self.color_tool {
            match tool.show(ctx, egui::Id::new(("vegetation-color", *k)), palette) {
                Some(crate::color_tool::Outcome::Pick(c)) => {
                    let mut colors = model.vegetation_colors;
                    colors[*k] = c;
                    out.colors = Some(colors);
                    self.color_tool = None;
                }
                Some(crate::color_tool::Outcome::Cancel) => self.color_tool = None,
                None => {}
            }
        }
        out
    }

    /// Why the check cannot run, if it cannot ("Before Run: …").
    pub fn why_not_run(&self, model: &Model) -> Option<String> {
        if model.cloud.is_none() {
            return Some(crate::cloud_choice::no_cloud(model));
        }
        if self.settings.classes_of(&model.scheme).is_empty() {
            return Some(format!(
                "no class chosen, and no class of \"{}\" has the role vegetation (4 Model)",
                model.scheme.name
            ));
        }
        if !self.cases.iter().any(|&k| k < model.cases.len()) {
            return Some("tick a weather case (2 Scope)".into());
        }
        self.scope.why_not_on(model)
    }

    /// The setup as kept in the project: the settings, the cases (by
    /// name), the scope, Use local conditions (JSON).
    fn stored(&self, model: &Model) -> String {
        let cases = check_ui::names_of_cases(model, &self.cases);
        serde_json::json!({
            "settings": self.settings.to_json(&cases),
            "scope": self.scope,
            "local": self.local,
        })
        .to_string()
    }

    /// Takes the setup kept in the project (none: the defaults; what
    /// cannot be read, said in the window's status line).
    fn take_stored(&mut self, model: &Model, text: Option<&str>) {
        let Some(v) = text.and_then(|t| serde_json::from_str::<Value>(t).ok()) else {
            return;
        };
        if let Some(s) = v.get("settings")
            && let Ok((settings, cases)) = Settings::from_json(s)
        {
            self.settings = settings;
            let found: Vec<usize> = check_ui::cases_by_name(model, &cases);
            if !found.is_empty() {
                self.cases = found;
            }
        }
        if let Some(s) = v.get("scope")
            && let Ok(scope) = serde_json::from_value(s.clone())
        {
            self.scope = scope;
        }
        // Use local conditions (2026-11-03; the old "overrides" ignored).
        self.local = v.get("local").and_then(Value::as_bool).unwrap_or(false);
    }

    /// Reads the setup from the project when not read yet for the line
    /// worked on, and writes it into it when it changed (decided
    /// 2026-10-27: kept in the project as the magnetic field's, project
    /// setting [`SETTING`] per project line).
    pub fn keep(&mut self, model: &mut Model, ctx: &egui::Context) {
        check_ui::keep(
            self,
            |w| &mut w.kept,
            (SETTING, "vegetation check settings"),
            model,
            ctx,
            Self::stored,
            Self::take_stored,
        );
    }

    /// The preset dropdown, its preview and Apply.
    fn preset_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        presets: &[crate::rule_editor::PluginPresets],
        out: &mut Out,
    ) {
        ui.horizontal(|ui| {
            ui.label("Preset");
            crate::rule_editor::preset_dropdown(
                ui,
                "vegetation-preset",
                presets,
                |p| crate::preset_cases::Part::Check(PresetCheck::Vegetation).lists(&p.rules),
                &mut self.preset,
            );
            help::question_both(ui, PRESET_HELP.0, PRESET_HELP.1);
        });
        let Some((plugin, p)) = self.preset.and_then(|(i, k)| {
            let pp = presets.get(i)?;
            Some((pp.plugin.clone(), pp.presets.as_ref().ok()?.get(k)?.clone()))
        }) else {
            return;
        };
        let Some(v) = &p.rules.vegetation else {
            return;
        };
        let voltages = model.line_voltages();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong(format!("{plugin}: {}", p.name));
            if !p.description.is_empty() {
                crate::menu::message(ui, egui::RichText::new(&p.description).small(), None);
            }
            let mut rows: Vec<(String, String)> = Vec::new();
            if !v.classes.is_empty() {
                let names: Vec<String> = v
                    .classes
                    .iter()
                    .map(|c| match model.scheme.class(*c) {
                        Some(d) => format!("{c} {}", d.name),
                        None => format!("{c}"),
                    })
                    .collect();
                rows.push(("classes".into(), names.join(", ")));
            }
            if let Some(r) = &v.clearance {
                rows.push((
                    "required clearance".into(),
                    format!(
                        "{r} — {}",
                        crate::requirement_ui::preview_text(r, &voltages)
                    ),
                ));
            }
            if let Some(r) = &v.fall_allowance {
                rows.push(("allowance A".into(), r.to_string()));
            }
            if let Some(f) = v.fall_through_ground {
                rows.push((
                    "falling trunk".into(),
                    if f {
                        "turns on through the ground".into()
                    } else {
                        "rests on the ground".into()
                    },
                ));
            }
            for (k, x) in [
                ("growth per year, m", v.growth_per_year),
                ("years", v.years),
                ("buffer b, m", v.buffer),
                ("root-ball fraction k", v.root_ball),
                ("smallest tree, m", v.min_tree_height),
                ("tallest tree, m", v.max_tree_height),
                ("tree base to a ground point, m", v.max_base_ground_distance),
                ("search distance, m", v.search_distance),
            ] {
                if let Some(x) = x {
                    rows.push((k.into(), format!("{x}")));
                }
            }
            if let Some(w) = p.rules.wind {
                rows.push((
                    "wind".into(),
                    if w.stepped {
                        format!("stepped by {} Pa, from {}", w.step, w.sides.as_str())
                    } else {
                        "not stepped".into()
                    },
                ));
                if w.band_margin != ohl_clearance::positions::BAND_MARGIN {
                    rows.push(("band margin, m".into(), format!("{}", w.band_margin)));
                }
                if w.band_levels != ohl_clearance::positions::BandLevels::DEFAULT {
                    rows.push(("band levels".into(), w.band_levels.words()));
                }
                if w.jumper_band_margin != ohl_clearance::positions::JUMPER_BAND_MARGIN {
                    rows.push((
                        "jumper band margin, m (no jumpers here)".into(),
                        format!("{}", w.jumper_band_margin),
                    ));
                }
            }
            if let Some(a) = v.swing_arc {
                rows.push(("swing arc".into(), if a { "yes" } else { "no" }.into()));
            }
            egui::Grid::new("vegetation-preset-preview")
                .num_columns(2)
                .show(ui, |ui| {
                    for (k, x) in rows {
                        ui.label(egui::RichText::new(k).small());
                        ui.label(egui::RichText::new(x).small());
                        ui.end_row();
                    }
                });
            // Only its vegetation part and its own weather cases (decided
            // 2026-10-21: presets are per check; its rules are not taken),
            // matched to the project's: the same weather used, the others
            // created.
            let matched = crate::preset_cases::for_project(
                model,
                &p,
                crate::preset_cases::Part::Check(PresetCheck::Vegetation),
            );
            match &matched {
                Ok((_, plan)) => {
                    for line in plan.lines() {
                        ui.label(egui::RichText::new(line).small());
                    }
                }
                Err(e) => {
                    ui.label(
                        egui::RichText::new(format!("its weather cases: {e}"))
                            .small()
                            .color(ui.visuals().error_fg_color),
                    );
                }
            }
            if ui
                .button("Apply preset")
                .on_hover_text(
                    "Its values replace the panel's (edit them freely after); your weather \
                     cases of the same weather are used, the others created (one change, \
                     undone by Undo); all of them ticked. Use local conditions is ticked when \
                     the preset asks for it",
                )
                .clicked()
                && let Ok((adapted, plan)) = matched
            {
                self.settings.apply(v, p.rules.wind);
                crate::local_solve::ask(&mut self.local, &p.rules);
                if adapted.weather.is_some() {
                    self.pending_cases = Some(plan.names());
                }
                out.preset = Some((plugin, adapted));
            }
        });
    }

    /// A heading with a link to its section of the user guide.
    fn heading(ui: &mut egui::Ui, title: &str, anchor: &'static str, out: &mut Out) {
        if let Some(a) = help::heading(ui, title, anchor) {
            out.guide = Some(a);
        }
    }

    /// The wire positions (4 Model).
    fn settings_ui(&mut self, ui: &mut egui::Ui, model: &Model, out: &mut Out) {
        // Wire positions.
        Self::heading(ui, "Wire positions", "wire-positions", out);
        let cases = &mut self.cases;
        let s = &mut self.settings;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        "Each case ticked: still air as it is, a windy case blown to each side.",
                    );
                    help::question(
                        ui,
                        "The wires are solved in each case ticked; a case with wind is solved \
                         with the wind from the right (blown left) and from the left (blown \
                         right), at its full pressure. The swing arc and the wind steps add the \
                         positions between.",
                    );
                });
                // The wind choice shared with the clearance windows (the
                // arc kept apart, as saved).
                let full = check_ui::largest_wind(model, cases);
                let mut wind = WindSteps {
                    arc: s.arc,
                    ..s.steps
                };
                // The danger-tree check leaves the jumpers out: their margin greyed.
                help::wind_choice_with(
                    ui,
                    "vegetation",
                    &mut wind,
                    false,
                    full,
                    false,
                    true,
                    false,
                );
                // Neither the arc nor the steps: the positions between
                // still air and the blowouts not checked — said (safe
                // side; also in the results' notes).
                if full > 0.0 && !wind.arc && !wind.stepped {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        egui::RichText::new(BLOWOUTS_ONLY).small(),
                    );
                }
                // How the wires are solved (decided 2026-11-01).
                ui.horizontal(|ui| {
                    ui.label("Wires by").on_hover_text(CALCULATION_HELP);
                    crate::rule_table::calculation_combo(
                        ui,
                        "vegetation-calculation",
                        &mut s.calculation,
                    );
                    help::question(ui, CALCULATION_HELP);
                });
                s.arc = wind.arc;
                s.steps = WindSteps { arc: false, ..wind };
                ui.horizontal(|ui| {
                    ui.label("unbalanced ice").on_hover_text(ICE_HELP.1);
                    egui::ComboBox::from_id_salt("vegetation-ice")
                        .selected_text(s.ice.0.text())
                        .show_ui(ui, |ui| {
                            for (k, _, n) in Ice::ALL {
                                ui.selectable_value(&mut s.ice.0, k, n);
                            }
                        });
                    if let Some(unit) = s.ice.0.unit() {
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut s.ice.1)
                                .speed(1.0)
                                .range(0.0..=1e6),
                        )
                        .on_hover_text(
                            "More ice on the span checked: it sags further; a larger value, \
                             more findings",
                        );
                        ui.label(unit);
                    }
                    help::question_both(ui, ICE_HELP.0, ICE_HELP.1);
                });
            });
            ui.vertical(|ui| {
                let n = if s.steps.stepped {
                    let full = check_ui::largest_wind(model, cases);
                    (full / s.steps.step.max(1.0)).ceil() as usize
                } else {
                    0
                };
                help::wind_positions(ui, s.arc, n);
                help::unbalanced_ice(ui, s.ice.0 != Ice::Off);
            });
        });
    }

    /// The values the rules give (3 Rules; decided 2026-10-31: the
    /// clearance, growth, buffer and allowance under Rules, their drawings
    /// unchanged): grow-in and fall-in.
    fn rule_values_ui(&mut self, ui: &mut egui::Ui, model: &Model, out: &mut Out) {
        let voltages = model.line_voltages();
        let num = number_field;
        let s = &mut self.settings;
        // Grow-in.
        Self::heading(ui, "Grow-in", "grow-in", out);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label("measured");
                    for (way, name, hover) in GROW_IN_WAYS {
                        ui.radio_value(&mut s.by_rectangle, way, name)
                            .on_hover_text(hover);
                    }
                });
                let mut distance = |label: &str, id: &str, r: &mut Requirement, h: (&str, &str)| {
                    ui.horizontal(|ui| {
                        ui.label(label).on_hover_text(h.1);
                        crate::requirement_ui::requirement_ui(ui, id, r, &voltages);
                        help::question_both(ui, h.0, h.1);
                    });
                };
                if s.by_rectangle {
                    distance(
                        "horizontal distance [m]",
                        "vegetation-across",
                        &mut s.across,
                        ACROSS_HELP,
                    );
                    distance("vertical distance [m]", "vegetation-up", &mut s.up, UP_HELP);
                } else {
                    distance(
                        "required clearance c [m]",
                        "vegetation-clearance",
                        &mut s.clearance,
                        CLEARANCE_HELP,
                    );
                }
                ui.horizontal(|ui| {
                    num(
                        ui,
                        "growth per year g [m]",
                        &mut s.growth_per_year,
                        (0.05, 5.0),
                        "Growth each year, in every direction and on each tree's height: more \
                         growth, more grow-in points and danger trees",
                    );
                    num(
                        ui,
                        "years",
                        &mut s.years,
                        (0.1, 30.0),
                        "Years until the next cut: the growth is g × years",
                    );
                    help::question_both(
                        ui,
                        "Growth until the next cut: g × years, in every direction.",
                        "A point closer than c + g·years + b to a wire grows in before the next \
                         cut; a tree's height grows by g·years too.",
                    );
                });
                ui.horizontal(|ui| {
                    num(
                        ui,
                        "buffer b [m]",
                        &mut s.buffer,
                        (0.05, 20.0),
                        "Added to the clearance: a larger buffer, more grow-in points",
                    );
                    help::question_both(
                        ui,
                        "Added to the clearance, e.g. the survey's accuracy.",
                        "The buffer b covers what the points do not say exactly: the survey's \
                         accuracy, the wire's position at the survey.",
                    );
                });
            });
            let more = ((s.growth_per_year * s.years).max(0.0), s.buffer);
            if s.by_rectangle {
                help::grow_in_rectangle(ui, [largest(&s.across), largest(&s.up)], more);
            } else {
                help::grow_in(ui, largest(&s.clearance), more.0, more.1);
            }
        });
        ui.separator();
        // Fall-in.
        Self::heading(ui, "Fall-in", "fall-in", out);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.checkbox(&mut s.fall_in, "trees falling in")
                    .on_hover_text(
                        "Off: no danger tree is looked for (grow-in only), a faster run",
                    );
                ui.add_enabled_ui(s.fall_in, |ui| {
                    ui.horizontal(|ui| {
                        num(
                            ui,
                            "root-ball fraction k",
                            &mut s.root_ball,
                            (0.01, 0.5),
                            "The hinge k × h from the trunk: a larger k, the tree reaches further \
                             and more danger trees are found",
                        );
                        help::question_both(
                            ui,
                            "The tree turns about the edge of its root ball, k × h from its trunk.",
                            "h: the tree's height grown until the next cut. k = 0: it turns about \
                             its base. The sector it sweeps has radius √(h² + (k·h)²).",
                        );
                    });
                    ui.checkbox(
                        &mut s.fall_through_ground,
                        "the trunk turns on through the ground",
                    )
                    .on_hover_text(
                        "Off (the default): a falling trunk rests on the ground — the sector \
                         stops where the ground stops it. On: it turns on through the ground, \
                         down to straight below its hinge, as some programs count it: more \
                         trees found below a steep slope (wires lower than the tree bases); \
                         nothing changes on level ground. No change in time.",
                    );
                    ui.horizontal(|ui| {
                        ui.label("allowance A [m]").on_hover_text(ALLOWANCE_HELP.1);
                        crate::requirement_ui::requirement_ui(
                            ui,
                            "vegetation-allowance",
                            &mut s.allowance,
                            &voltages,
                        );
                        help::question_both(ui, ALLOWANCE_HELP.0, ALLOWANCE_HELP.1);
                    });
                    ui.horizontal(|ui| {
                        num(
                            ui,
                            "smallest tree [m]",
                            &mut s.min_tree_height,
                            (0.1, 50.0),
                            "Points lower than this above the ground are not trees",
                        );
                        num(
                            ui,
                            "tallest tree [m]",
                            &mut s.max_tree_height,
                            (0.5, 120.0),
                            "Points are searched as far as a tree this tall can reach (the \
                             questionable trees too): taller, more points read",
                        );
                        help::question_both(
                            ui,
                            "Points lower than the smallest are not trees; bases are searched as \
                             far as the tallest can reach.",
                            "Heights above the surface of the checks (the TIN below the point).",
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut s.base_limit.0, "tree base to a ground point within")
                            .on_hover_text(
                                "Unticked: the ground's height trusted wherever it is \
                                 interpolated, every point a tree base",
                            );
                        ui.add_enabled(
                            s.base_limit.0,
                            egui::DragValue::new(&mut s.base_limit.1)
                                .speed(0.1)
                                .range(0.1..=100.0),
                        )
                        .on_hover_text(
                            "A point with no ground point this near in plan has no base: its \
                             fall-in is not checked, it is listed as questionable",
                        );
                        ui.label("m");
                        help::question_both(
                            ui,
                            "The base is taken from the ground only with a ground point this \
                             near in plan.",
                            "Where the ground surface is only interpolated far from any ground \
                             point (under dense trees), its height is not trusted: no fall-in \
                             check there — the point is listed as a questionable tree when a \
                             tree of the tallest height could reach a span from it.",
                        );
                    });
                });
            });
            ui.vertical(|ui| {
                help::falling_tree(ui, s.root_ball, largest(&s.allowance));
                help::tree_base(ui, s.base_limit.0.then_some(s.base_limit.1));
            });
        });
    }

    /// Where the vegetation points are searched (4 Model).
    fn search_ui(&mut self, ui: &mut egui::Ui, model: &Model, out: &mut Out) {
        let num = number_field;
        let s = &mut self.settings;
        // Search.
        Self::heading(ui, "Search", "search", out);
        ui.horizontal(|ui| {
            ui.label("classes");
            let chosen: BTreeSet<u8> = s.classes.iter().copied().collect();
            let shown = if chosen.is_empty() {
                "by role: vegetation".to_owned()
            } else {
                chosen
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            // A tick menu: it stays open while ticking.
            let r = ui.menu_button(format!("{shown} ⏷"), |ui| {
                ui.set_max_height(360.0);
                if ui
                    .button("By role (vegetation)")
                    .on_hover_text("The classes whose role is vegetation in the class scheme")
                    .clicked()
                {
                    s.classes.clear();
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for c in &model.scheme.classes {
                        let mut on = chosen.contains(&c.code)
                            || (chosen.is_empty() && c.roles.iter().any(|r| r == "vegetation"));
                        ui.horizontal(|ui| {
                            help::class_swatch(ui, &model.scheme, c.code);
                            if ui
                                .checkbox(&mut on, format!("{} {}", c.code, c.name))
                                .changed()
                            {
                                let mut set: BTreeSet<u8> = if s.classes.is_empty() {
                                    model
                                        .scheme
                                        .codes_with_role("vegetation")
                                        .into_iter()
                                        .collect()
                                } else {
                                    s.classes.iter().copied().collect()
                                };
                                if on {
                                    set.insert(c.code);
                                } else {
                                    set.remove(&c.code);
                                }
                                s.classes = set.into_iter().collect();
                            }
                        });
                    }
                });
            });
            r.response.on_hover_text(
                "The LiDAR classes checked as vegetation: more classes, more points read",
            );
            help::question_both(
                ui,
                "The LiDAR classes checked as vegetation (default: those whose role is \
                 vegetation).",
                "From the project's class scheme (number, name, colour). A design-code preset \
                 may set them.",
            );
        });
        ui.horizontal(|ui| {
            num(
                ui,
                "search distance ± [m]",
                &mut s.search,
                (1.0, 500.0),
                "Half width of the corridor read: wider, more points read (slower); widened by \
                 itself to what the checks reach",
            );
            ui.label("points kept per span").on_hover_text(KEEP_HELP);
            crate::style::field(ui, egui::DragValue::new(&mut s.keep).range(0..=1000))
                .on_hover_text(KEEP_HELP);
            help::question_both(
                ui,
                "Half width of the corridor read around the spans (and drawn for the lines).",
                "Points farther from every span's chord are not read; the reach of the checks is \
                 added when larger. Every grow-in and fall-in point found is listed and drawn; \
                 the table keeps the worst of each span.",
            );
        });
        ui.horizontal(|ui| {
            let iso = &mut s.iso;
            ui.checkbox(&mut iso.0, "isoclearance lines").on_hover_text(
                "The ground's clearance to the nearest wire contoured over the corridor: a \
                 drawing (the checks use the exact distances); a finer grid takes longer",
            );
            ui.add_enabled_ui(iso.0, |ui| {
                num(
                    ui,
                    "every [m]",
                    &mut iso.1.interval,
                    (0.1, 50.0),
                    "The interval between two lines",
                );
                num(
                    ui,
                    "hide above [m]",
                    &mut iso.1.max_level,
                    (0.5, 200.0),
                    "Lines of a larger clearance are not drawn",
                );
                num(
                    ui,
                    "grid [m]",
                    &mut iso.1.spacing,
                    (0.1, 10.0),
                    "The grid the clearance is worked out on: finer, the lines placed more \
                     exactly and a longer run",
                );
            });
            help::question_both(
                ui,
                "Isoclearance lines: the ground's clearance to the nearest wire, contoured.",
                "Over the search corridor, from 0 every interval up to the hide-above value. A \
                 tree of height h standing inside the h line can reach a wire when it falls (no \
                 root ball, level ground). A drawing only: a line is placed within about a grid \
                 cell of the true one.",
            );
        });
    }

    /// The colours of the two layers.
    fn colors_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        ui.horizontal(|ui| {
            ui.label("Colours:");
            for (k, name) in [(0, "grow-in points"), (1, "danger trees")] {
                let c = model.vegetation_colors[k];
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(18.0, 14.0), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, 3.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
                let label = format!("colour of the {name}");
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label)
                });
                if response
                    .on_hover_text(format!("The colour of the {name} (click to choose)"))
                    .clicked()
                {
                    self.color_tool = Some((
                        k,
                        crate::color_tool::ColorTool::new(format!("Colour of the {name}"), Some(c)),
                    ));
                }
                ui.label(name);
            }
            // The program's own mark, no choice.
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(18.0, 14.0), egui::Sense::hover());
            let [r, g, b] = crate::scene::QUESTIONABLE;
            paint_cross(
                ui.painter(),
                rect.center(),
                egui::Color32::from_rgb(r, g, b),
            );
            let hover = "Points without a tree base whose fall-in could not be checked: always \
                         a violet cross, so that they are not taken for a tree found or cleared";
            response.on_hover_text(hover);
            ui.label("questionable trees").on_hover_text(hover);
        });
    }

    /// Saving the run shown in Performed checks.
    fn save_ui(&mut self, ui: &mut egui::Ui, model: &Model, out: &mut Out) {
        let ready = self.report().is_some() && model.editing.is_ok();
        let Some(name) = self.saving.ui_with(ui, model, &SAVE_WORDS, ready) else {
            return;
        };
        let r = self.to_check_report(model, &name).map(|report| {
            out.apply = Some((format!("saved the vegetation run {name}"), report.put()));
        });
        self.saving.outcome(&name, &r);
        if r.is_ok()
            && let Some(Ok(rep)) = &mut self.job.result
        {
            rep.saved = Some(name);
        }
    }
}

/// The results table's rows: one per span.
fn table_rows(report: &Report, line: &ohl_line::Line) -> Vec<check_ui::Row> {
    use check_ui::Cell;
    report
        .spans
        .iter()
        .map(|r| {
            let label =
                |l: Option<(f64, u32)>| l.map_or("-".to_owned(), |v| report.label(v.1).to_owned());
            let d = (r.nearest).map_or(2, |v| ohl_clearance::written::decimals(v.0, r.required, 2));
            check_ui::Row::new(
                vec![
                    Cell::span(&r.section, r.span),
                    match r.required_up {
                        Some(up) => {
                            Cell::sorted(format!("{:.2} × {up:.2}", r.required), r.required)
                        }
                        None => Cell::num(Some(r.required), d),
                    },
                    Cell::sorted(r.encroaching.to_string(), r.encroaching as f64)
                        .bad(r.encroaching > 0),
                    Cell::sorted(r.fall_in.to_string(), r.fall_in as f64).bad(r.fall_in > 0),
                    match r.nearest_gap {
                        Some([across, up, margin]) => {
                            let k = ohl_clearance::written::decimals(margin, 0.0, 2);
                            Cell::sorted(format!("{across:.2} × {up:.2}"), margin).tip(format!(
                                "{margin:+.k$} m to the rectangle with the growth and the buffer"
                            ))
                        }
                        None => Cell::num(r.nearest.map(|v| v.0), d),
                    },
                    Cell::text(label(r.nearest)),
                    Cell::margin(r.worst_fall.map(|v| v.0)),
                    Cell::text(label(r.worst_fall)),
                ],
                r.encroaching > 0 || r.fall_in > 0,
            )
            .export(line.span_structures(&r.section, r.span))
        })
        .chain(
            (report.early.iter().flat_map(|e| &e.not_checked)).map(|(section, found)| {
                let none = || Cell::text("-");
                let until = match found {
                    0 => String::new(),
                    n => format!(
                        "{} already found when the run ended",
                        check_ui::count(*n as usize, "point")
                    ),
                };
                check_ui::Row::new(
                    vec![
                        Cell::text(format!("section {section}")),
                        none(),
                        none(),
                        none(),
                        none(),
                        Cell::text(ohl_document::NOT_CHECKED).bad(true).tip(until),
                        none(),
                        none(),
                    ],
                    true,
                )
            }),
        )
        .collect()
}

/// The work sites as the results show them.
struct SitesUi<'a> {
    view: &'a mut SitesView,
    /// The answer shown (runs, saved runs).
    answer: (u64, u64),
    /// The grouping distance, m.
    distance: &'a mut f64,
    /// What changed since the run.
    stale: Option<&'a str>,
}

/// The results: the verdict, the exports, the spans in the shared table
/// (spans 1-based, the units in the headers; a row clicked goes to its
/// span), the notes and the worst points folded under it.
fn report_ui(
    ui: &mut egui::Ui,
    report: &Report,
    line: &ohl_line::Line,
    rows: check_ui::KeptRows<'_>,
    sites: &mut SitesUi<'_>,
) -> Option<Selection> {
    let mut go = None;
    let (enc, fall) = report
        .spans
        .iter()
        .fold((0, 0), |(e, f), r| (e + r.encroaching, f + r.fall_in));
    let found: Vec<&SpanRow> = report
        .spans
        .iter()
        .filter(|r| r.encroaching > 0 || r.fall_in > 0)
        .collect();
    // Questionable trees are not cleared: never a green verdict with them.
    let questionable = report.questionable_points;
    let text = if found.is_empty() && questionable > 0 {
        format!(
            "✖ No vegetation found within reach, but {} of questionable trees not checked (no \
             tree base; listed below): {} vegetation points, {} spans checked",
            check_ui::count(questionable as usize, "point"),
            report.points,
            report.spans.len()
        )
    } else if found.is_empty() && report.points == 0 {
        format!(
            "No vegetation point read near the wires: nothing compared ({} spans checked)",
            report.spans.len()
        )
    } else if found.is_empty() {
        format!(
            "✔ No vegetation within reach: {} vegetation points, {} spans checked",
            report.points,
            report.spans.len()
        )
    } else {
        let worst = found
            .iter()
            .filter_map(|r| match r.nearest_gap {
                Some(g) => Some((g[2], *r)),
                None => r.nearest.map(|n| (n.0 - r.required, *r)),
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let mut t = format!(
            "✖ {} with vegetation: grow-in {}, fall-in {}",
            check_ui::count(found.len(), "span"),
            check_ui::count(enc as usize, "point"),
            check_ui::count(fall as usize, "point")
        );
        if let Some((m, r)) = worst {
            let d = ohl_clearance::written::decimals(m, 0.0, 2);
            t.push_str(&format!(
                " — nearest {m:+.d$} m to {}: {}",
                if report.settings.by_rectangle {
                    "the rectangle with growth and buffer"
                } else {
                    "c"
                },
                Selection::Span {
                    section: r.section.clone(),
                    span: r.span,
                }
                .describe()
            ));
        }
        if questionable > 0 {
            t.push_str(&format!(
                "; {} of questionable trees not checked (listed below)",
                check_ui::count(questionable as usize, "point")
            ));
        }
        t
    };
    // Ended early: said first, never green.
    let text = match &report.early {
        Some(e) => format!(
            "✖ {} (named below). Of the others: {}",
            e.words(),
            text.trim_start_matches(['✔', '✖', ' '])
        ),
        None => text,
    };
    let failing = !found.is_empty() || questionable > 0 || report.early.is_some();
    // (No vegetation point was read: nothing was compared.)
    let judged = check_ui::Found::of(failing, report.points > 0);
    if check_ui::verdict(ui, judged, &text, !found.is_empty(), &report.notes)
        && let Some(r) = found.first()
    {
        go = Some(Selection::Span {
            section: r.section.clone(),
            span: r.span,
        });
    }
    check_ui::notes_in_sight(ui, "vegetation", &report.notes);
    ui.horizontal_wrapped(|ui| {
        if let Some(s) = &report.saved {
            ui.label(
                egui::RichText::new(format!("saved run \"{s}\""))
                    .small()
                    .weak(),
            );
        }
        ui.label(
            egui::RichText::new(format!(
                "{} vegetation points along the sections checked, {} positions; drawn: {} grow-in points, {} points of \
                 danger trees and {} of questionable trees",
                report.points,
                report.positions,
                report.grow.len(),
                report.fall.len(),
                report.questionable.len()
            ))
            .small()
            .weak(),
        );
        if ui
            .button("Export points CSV…")
            .on_hover_text("Every span with its counts and every worst point, as a CSV file")
            .clicked()
        {
            save_csv("danger-trees.csv", &report.csv(line));
        }
        sites
            .view
            .maps_ui(ui, report, line, sites.answer, *sites.distance, sites.stale);
        if let Some((lines, _)) = &report.lines
            && ui
                .button(format!("Export {} lines (CSV)…", lines.len()))
                .clicked()
        {
            save_csv(
                "isoclearance.csv",
                &ohl_clearance::isoclearance::to_csv(lines),
            );
        }
    });
    // Room for the folds below: the notes, the worst points, the save
    // row, and the questionable trees' list open (2026-11-12: it covered
    // the worst points).
    let list = if questionable > 0 {
        QUESTIONABLE_HEIGHT + 74.0
    } else {
        0.0
    };
    let below = check_ui::FOLDS_BELOW + 30.0 + list;
    if sites.view.choose(ui, report, sites.answer, sites.distance) == Shown::Spans {
        go = span_table(ui, report, rows, below).or(go);
    } else {
        sites
            .view
            .table(ui, report, line, sites.answer, *sites.distance, below);
    }
    check_ui::rest_fold(ui, "vegetation", &report.notes);
    if let Some(s) = questionable_ui(ui, report) {
        go = Some(s);
    }
    worst_points_ui(ui, report);
    go
}

/// What the column of the falling trees counts.
pub(crate) const FALL_IN_POINTS: &str = "Points high enough that a tree with its top there would reach a wire when it falls: a tree has \
     many of them";

/// The table of the spans; the span clicked.
fn span_table(
    ui: &mut egui::Ui,
    report: &Report,
    rows: check_ui::KeptRows<'_>,
    below: f32,
) -> Option<Selection> {
    use check_ui::Col;
    let rectangle = report.settings.by_rectangle;
    let clicked = check_ui::ResultTable::new(
        "vegetation-rows",
        vec![
            Col::text("Span"),
            if rectangle {
                Col::num("Across × up [m]")
                    .tip("The horizontal and vertical distances required at the span's voltage")
            } else {
                Col::num("c [m]").tip("The clearance required at the span's voltage")
            },
            Col::num("Grow-in [points]"),
            Col::num("Fall-in [points]").tip(FALL_IN_POINTS),
            Col::num("Nearest [m]").tip(if rectangle {
                "The point deepest in the rectangle (or nearest to it): its horizontal × its \
                 vertical distance to the wire's surface; sorted by how deep"
            } else {
                "The nearest vegetation point to a wire's surface"
            }),
            Col::text("Case, position"),
            Col::num("Fall margin [m]").tip("The worst falling tree's margin to the allowance"),
            Col::text("Case, position (fall)"),
        ],
    )
    .rows_kept(rows)
    .span_structures(0)
    .csv("vegetation-spans.csv")
    .below(below)
    .ui(ui)?;
    // (After the spans the sections not checked: the first span of one.)
    let unchecked = || {
        let k = clicked - report.spans.len();
        let (section, _) = report.early.as_ref()?.not_checked.get(k)?;
        Some((section.clone(), 0))
    };
    (report.spans.get(clicked))
        .map(|r| (r.section.clone(), r.span))
        .or_else(unchecked)
        .map(|(section, span)| Selection::Span { section, span })
}

/// The worst points of every span, folded.
fn worst_points_ui(ui: &mut egui::Ui, report: &Report) {
    let worst: usize = report.spans.iter().map(|r| r.worst.len()).sum();
    egui::CollapsingHeader::new(format!("Worst points ({worst})"))
        .id_salt("vegetation-worst")
        .show(ui, |ui| {
            help::list(
                ui,
                "vegetation-list-4",
                200.0,
                egui::ScrollArea::vertical().id_salt("vegetation-worst-rows"),
                |ui| {
                    egui::Grid::new("vegetation-worst-grid")
                        .striped(true)
                        .spacing(help::GRID_SPACING)
                        .show(ui, |ui| {
                            for h in ["Span", "Class", "x, y, z", "Margin [m]", "Case, position"] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for r in &report.spans {
                                for w in &r.worst {
                                    ui.label(
                                        Selection::Span {
                                            section: r.section.clone(),
                                            span: r.span,
                                        }
                                        .describe(),
                                    );
                                    ui.label(w.class.to_string());
                                    ui.label(format!(
                                        "{:.2}, {:.2}, {:.2}",
                                        w.point[0], w.point[1], w.point[2]
                                    ));
                                    ui.label(check_ui::Cell::margin(Some(w.margin)).text);
                                    ui.label(report.label(w.label));
                                    ui.end_row();
                                }
                            }
                        });
                },
            );
        });
}

/// The heading of the questionable points' list: how many, and how many
/// of them are listed.
pub fn questionable_title(report: &Report) -> String {
    let (n, listed) = (report.questionable_points, report.questionable.len());
    if listed as u64 >= n {
        format!(
            "Questionable trees ({}): fall-in not checked",
            check_ui::count(n as usize, "point")
        )
    } else {
        format!("Questionable trees ({n} points, the {listed} nearest listed): fall-in not checked")
    }
}

/// The questionable trees' list at first, px: three rows whole, its lower
/// edge dragged for more (2026-12-26: 200, which left the table above it two
/// rows).
const QUESTIONABLE_HEIGHT: f32 = 96.0;

/// The questionable points (decided 2026-11-11), folded open when there
/// are some: where each is, the span it is near (a click goes there) and
/// why it could not be checked, in a list of a fixed height.
fn questionable_ui(ui: &mut egui::Ui, report: &Report) -> Option<Selection> {
    if report.questionable_points == 0 {
        return None;
    }
    let mut go = None;
    egui::CollapsingHeader::new(
        egui::RichText::new(questionable_title(report)).color(ui.visuals().warn_fg_color),
    )
    .id_salt("vegetation-questionable")
    .default_open(true)
    .show(ui, |ui| {
        ui.label(
            egui::RichText::new(
                "Vegetation points with no tree base (no ground below them, or no ground \
                 point within the search distance) where a tree of the tallest height checked \
                 could reach a span. Their fall-in is not worked out — neither found nor \
                 cleared: look at them, or give the ground there. Their grow-in is checked \
                 as every point's.",
            )
            .small()
            .weak(),
        );
        help::list(
            ui,
            "vegetation-list-questionable",
            QUESTIONABLE_HEIGHT,
            egui::ScrollArea::vertical().id_salt("vegetation-questionable-rows"),
            |ui| {
                egui::Grid::new("vegetation-questionable-grid")
                    .striped(true)
                    .spacing(help::GRID_SPACING)
                    .show(ui, |ui| {
                        for h in ["Near span", "Class", "x, y, z", "In plan [m]", "Why"] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for q in &report.questionable {
                            let span = report.questionable_span(q);
                            let name = span.as_ref().map_or("-".to_owned(), Selection::describe);
                            if ui.link(name).on_hover_text("Go to this span").clicked() {
                                go = span;
                            }
                            ui.label(q.class.to_string());
                            ui.label(format!(
                                "{:.2}, {:.2}, {:.2}",
                                q.point[0], q.point[1], q.point[2]
                            ));
                            ui.label(format!("{:.1}", q.distance)).on_hover_text(
                                "Its distance in plan from the span's wires in every position \
                                 checked",
                            );
                            ui.label(report.why(q));
                            ui.end_row();
                        }
                    });
            },
        );
    });
    go
}

/// What the application does with the panel's [`Out`].
pub fn handle(r: &mut crate::app::Ready, out: Out) {
    if let Some(target) = out.go {
        r.go_to(target);
    }
    if let Some([lo, hi]) = out.frame {
        r.show_box(lo, hi);
    }
    if let Some(colors) = out.colors {
        r.model.vegetation_colors = colors;
    }
    if let Some((what, command)) = out.apply {
        r.perform(crate::edit::Action::Command { what, command });
    }
    if let Some(anchor) = out.guide {
        r.status = Some(crate::help::section_opened(GUIDE, anchor));
    }
    if let Some((plugin, p)) = out.preset {
        let mut text = format!("preset {plugin} {} applied to the vegetation check", p.name);
        if p.rules.check.as_ref().is_some_and(|c| c.local) {
            text.push_str("; Use local conditions ticked, as it asks");
        }
        if let Some(wc) = &p.weather {
            match crate::rule_editor::preset_cases(r, &plugin, &p.name, &p.weather_text, wc) {
                Ok(m) if !m.is_empty() => text = format!("{text}; {m}"),
                Ok(_) => {}
                Err(e) => text = format!("{text}; weather cases: {e}"),
            }
        }
        r.status = Some((text, false));
    }
}

/// The saved form of a run ([`CHECK_ID`] in the performed checks): its
/// settings and cases in the parameters, its per-span results, worst
/// points and every point found (packed) in the results.
pub mod saved {
    use super::*;

    /// Points packed ([`ohl_session::packing`]): their count, x, y, z in
    /// mm (each the difference to the one before), a danger tree's base
    /// height likewise, then each label.
    fn pack_points(list: &FoundPoints, with_base: bool) -> Result<String, String> {
        let mm = |v: f64| (v * 1000.0).round() as i64;
        let mut w = Writer::default();
        w.u(list.len() as u64);
        for k in 0..3 {
            w.deltas(list.points().map(|p| mm(p[k])));
        }
        if with_base {
            w.deltas(list.trees().map(|(_, base)| mm(base[2])));
        }
        for p in list.iter() {
            w.u(u64::from(p.label));
        }
        ohl_session::packing::pack(&w.0)
    }

    /// A column of [`Writer::deltas`], read one number at a time.
    struct Column<'a> {
        from: Reader<'a>,
        last: i64,
    }

    impl<'a> Column<'a> {
        /// The column of `n` numbers `r` stands at, `r` moved past it: every
        /// number is there.
        fn of(r: &mut Reader<'a>, n: usize) -> Result<Self, String> {
            let from = Reader(r.0);
            for _ in 0..n {
                r.i()?;
            }
            Ok(Self { from, last: 0 })
        }

        fn next(&mut self) -> Result<i64, String> {
            self.last = self.last.wrapping_add(self.from.i()?);
            Ok(self.last)
        }
    }

    /// Reads [`pack_points`] back, with what [`pack_places`] wrote beside
    /// them (`places`: how many spans there are): point after point, the
    /// numbers read where they stand, so that only what is packed and the
    /// points held small are in memory.
    fn unpack_points(
        text: &str,
        with_base: bool,
        places: Option<(&str, usize)>,
    ) -> Result<FoundPoints, String> {
        let raw = ohl_session::packing::unpack(text, 1 << 31)?;
        let mut r = Reader(&raw);
        let n = usize::try_from(r.u()?).map_err(|e| e.to_string())?;
        if n > raw.len() {
            return Err(format!("{n} points in {} bytes", raw.len()));
        }
        let m = |v: i64| v as f64 / 1000.0;
        let mut at = Vec::new();
        for _ in 0..3 {
            at.push(Column::of(&mut r, n)?);
        }
        let mut bases = with_base.then(|| Column::of(&mut r, n)).transpose()?;
        let raw_places;
        let mut beside = match places {
            None => None,
            Some((text, spans)) => {
                raw_places = ohl_session::packing::unpack(text, 1 << 31)?;
                let mut r = Reader(&raw_places);
                if r.u()? != n as u64 {
                    return Err("places of another number of points".into());
                }
                Some((Column::of(&mut r, n)?, r, spans))
            }
        };
        let mut out = FoundPoints::new(ohl_clearance::found::Steps::MILLIMETRES);
        for _ in 0..n {
            let point = [m(at[0].next()?), m(at[1].next()?), m(at[2].next()?)];
            let mut p = FoundPoint {
                point,
                base: match &mut bases {
                    Some(b) => Some([point[0], point[1], m(b.next()?)]),
                    None => None,
                },
                label: u32::try_from(r.u()?).map_err(|e| e.to_string())?,
                place: u32::MAX,
                class: 0,
                margin: f64::NAN,
            };
            if let Some((margins, r, spans)) = &mut beside {
                p.margin = m(margins.next()?);
                p.place = u32::try_from(r.u()?).map_err(|e| e.to_string())?;
                p.class = u8::try_from(r.u()?).map_err(|e| e.to_string())?;
                if p.place as usize >= *spans {
                    return Err(format!("a point of span {} of {spans}", p.place));
                }
            }
            out.push(p);
        }
        if !r.done() || beside.is_some_and(|b| !b.1.done()) {
            return Err("bytes left over".into());
        }
        Ok(out.close())
    }

    /// The place, class and margin of each point (2026-12-25), beside the
    /// points: the margins in mm, rounded down — never better than they
    /// were.
    fn pack_places(list: &FoundPoints) -> Result<String, String> {
        let mut w = Writer::default();
        w.u(list.len() as u64);
        w.deltas(list.iter().map(|p| (p.margin * 1000.0).floor() as i64));
        for p in list.iter() {
            w.u(u64::from(p.place));
            w.u(u64::from(p.class));
        }
        ohl_session::packing::pack(&w.0)
    }

    /// The results of a report.
    pub fn results(report: &Report) -> Result<Value, String> {
        let point = |p: [f64; 3]| json!([p[0], p[1], p[2]]);
        let spans: Vec<Value> = report
            .spans
            .iter()
            .map(|s| {
                json!({
                    "section": s.section,
                    "span": s.span,
                    "required": s.required,
                    "required_up": s.required_up,
                    "encroaching": s.encroaching,
                    "fall_in": s.fall_in,
                    "nearest": s.nearest.map(|v| json!({"distance": v.0, "label": v.1})),
                    "nearest_gap": s.nearest_gap,
                    "worst_fall": s.worst_fall.map(|v| json!({"margin": v.0, "label": v.1})),
                    "worst": s.worst.iter().map(|w| json!({
                        "point": point(w.point),
                        "class": w.class,
                        "distance": w.distance,
                        "height": w.height,
                        "fall_margin": w.fall_margin,
                        "margin": w.margin,
                        "gap": w.gap,
                        "label": w.label,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        let mut out = json!({
            "version": BEFORE_QUESTIONABLE_VERSION,
            "points": report.points,
            "positions": report.positions,
            "notes": report.notes,
            "labels": report.labels,
            "spans": spans,
            "grow_in": pack_points(&report.grow, false)?,
            "fall_in": pack_points(&report.fall, true)?,
        });
        // For the work sites; an older program passes over them.
        if report.placed {
            out["places"] = report.places.iter().map(|(s, k)| json!([s, k])).collect();
            out["grow_in_places"] = json!(pack_places(&report.grow)?);
            out["fall_in_places"] = json!(pack_places(&report.fall)?);
        }
        // The questionable points: written only when there are some, the
        // version raised with them (an older program then refuses the
        // run instead of showing it without them).
        if report.questionable_points > 0 {
            out["version"] = json!(QUESTIONABLE_VERSION);
            out["questionable_points"] = json!(report.questionable_points);
            out["questionable_spans"] = report
                .questionable_spans
                .iter()
                .map(|(s, k)| json!([s, k]))
                .collect();
            out["questionable"] = report
                .questionable
                .iter()
                .map(|q| {
                    json!({
                        "point": point(q.point),
                        "class": q.class,
                        "place": q.place,
                        "distance": q.distance,
                        "why": q.why.as_str(),
                    })
                })
                .collect();
        }
        // By a rectangle: not to be shown as a radial check.
        if report.settings.by_rectangle {
            out["version"] = json!(RECTANGLE_VERSION);
        }
        // Ended early: never to be shown as one gone through.
        if let Some(e) = &report.early {
            out["version"] = json!(SAVED_VERSION);
            out["early"] = json!(e);
        }
        Ok(out)
    }

    /// The report and the parameters of a saved run.
    pub fn read(r: &CheckReport) -> Result<(Report, Value), String> {
        if r.check != CHECK_ID {
            return Err(format!("\"{}\" is not a vegetation run", r.id));
        }
        let v = &r.results;
        let version = v.get("version").and_then(Value::as_u64).unwrap_or(1);
        if version > u64::from(SAVED_VERSION) {
            return Err(format!(
                "saved run \"{}\": version {version} of a newer program",
                r.id
            ));
        }
        let (settings, cases) = Settings::from_json(&r.parameters)?;
        let f = |x: &Value| x.as_f64();
        let p3 = |x: &Value| -> Option<[f64; 3]> {
            let a = x.as_array()?;
            Some([
                a.first()?.as_f64()?,
                a.get(1)?.as_f64()?,
                a.get(2)?.as_f64()?,
            ])
        };
        let numbers =
            |x: &Value| -> Option<Vec<f64>> { x.as_array()?.iter().map(Value::as_f64).collect() };
        let label = |x: &Value| x.get("label").and_then(Value::as_u64).unwrap_or(u64::MAX) as u32;
        let strings = |k: &str| -> Vec<String> {
            v.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|x| x.as_str().unwrap_or_default().to_owned())
                        .collect()
                })
                .unwrap_or_default()
        };
        let spans = v
            .get("spans")
            .and_then(Value::as_array)
            .ok_or("no spans")?
            .iter()
            .map(|s| SpanRow {
                section: s["section"].as_str().unwrap_or_default().to_owned(),
                span: s["span"].as_u64().unwrap_or(0) as usize,
                required: s["required"].as_f64().unwrap_or(0.0),
                required_up: s["required_up"].as_f64(),
                encroaching: s["encroaching"].as_u64().unwrap_or(0),
                fall_in: s["fall_in"].as_u64().unwrap_or(0),
                nearest: s
                    .get("nearest")
                    .filter(|x| !x.is_null())
                    .map(|x| (x["distance"].as_f64().unwrap_or(f64::NAN), label(x))),
                nearest_gap: numbers(&s["nearest_gap"]).and_then(|g| g.try_into().ok()),
                worst_fall: s
                    .get("worst_fall")
                    .filter(|x| !x.is_null())
                    .map(|x| (x["margin"].as_f64().unwrap_or(f64::NAN), label(x))),
                worst: s["worst"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|w| {
                                Some(WorstPoint {
                                    point: p3(&w["point"])?,
                                    class: w["class"].as_u64().unwrap_or(0) as u8,
                                    distance: f(&w["distance"]),
                                    height: f(&w["height"]),
                                    fall_margin: f(&w["fall_margin"]),
                                    margin: w["margin"].as_f64().unwrap_or(f64::NAN),
                                    gap: numbers(&w["gap"]).and_then(|g| g.try_into().ok()),
                                    label: label(w),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect();
        let list = |k: &str| {
            v.get(k)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let questionable = list("questionable")
            .iter()
            .filter_map(|q| {
                Some(QuestionablePoint {
                    point: p3(&q["point"])?,
                    class: q["class"].as_u64().unwrap_or(0) as u8,
                    place: q["place"].as_u64().unwrap_or(u64::MAX) as u32,
                    distance: q["distance"].as_f64().unwrap_or(f64::NAN),
                    why: ohl_clearance::vegetation::NoBase::parse(q["why"].as_str()?)?,
                })
            })
            .collect();
        let named = |k: &str| -> Vec<(String, usize)> {
            list(k)
                .iter()
                .filter_map(|s| {
                    Some((s.get(0)?.as_str()?.to_owned(), s.get(1)?.as_u64()? as usize))
                })
                .collect()
        };
        let questionable_spans = named("questionable_spans");
        let places = named("places");
        let text = |k: &str| v.get(k).and_then(Value::as_str);
        let points = |k: &str, base: bool| -> Result<FoundPoints, String> {
            let beside = text(&format!("{k}_places")).map(|t| (t, places.len()));
            match text(k) {
                Some(t) => unpack_points(t, base, beside).map_err(|e| format!("{k}: {e}")),
                None => Ok(FoundPoints::default()),
            }
        };
        let early = match v.get("early") {
            Some(e) => Some(
                serde_json::from_value::<Early>(e.clone())
                    .map_err(|e| format!("the sections not checked: {e}"))?,
            ),
            // (Said by the version: never shown as checked whole.)
            None if version >= u64::from(SAVED_VERSION) => {
                return Err("a run ended early that does not say what it left out".into());
            }
            None => None,
        };
        let (grow, fall) = (points("grow_in", false)?, points("fall_in", true)?);
        // A run saved before 2026-12-25: no places.
        let placed = text("grow_in_places").is_some() && text("fall_in_places").is_some();
        let report = Report {
            spans,
            grow: Arc::new(grow),
            fall: Arc::new(fall),
            places,
            placed,
            labels: strings("labels"),
            points: v.get("points").and_then(Value::as_u64).unwrap_or(0),
            positions: v.get("positions").and_then(Value::as_u64).unwrap_or(0) as usize,
            notes: strings("notes"),
            questionable,
            questionable_points: v
                .get("questionable_points")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            questionable_spans,
            settings,
            cases,
            lines: None,
            wires: None,
            early,
            saved: Some(r.id.clone()),
        };
        Ok((report, r.parameters.clone()))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Every point and label read back to the millimetre.
        #[test]
        fn points_pack_and_read_back() {
            let grow: FoundPoints = (0..2000)
                .map(|i| FoundPoint {
                    point: [
                        2_600_000.0 + f64::from(i) * 0.731,
                        1_200_000.0 - f64::from(i % 17),
                        400.123 + f64::from(i % 5),
                    ],
                    base: None,
                    label: (i % 7) as u32,
                    place: (i % 3) as u32,
                    class: 3 + (i % 3) as u8,
                    margin: -f64::from(i % 900) * 0.01 - 0.0004,
                })
                .collect();
            let text = pack_points(&grow, false).unwrap();
            assert!(text.len() < 12 * grow.len(), "{}", text.len());
            let back = unpack_points(&text, false, None).unwrap();
            assert!(
                back.iter()
                    .all(|p| p.place == u32::MAX && p.margin.is_nan())
            );
            // Their places beside: margins rounded down to the millimetre.
            let places = pack_places(&grow).unwrap();
            assert!(
                unpack_points(&text, false, Some((&places, 2))).is_err(),
                "3 spans"
            );
            let back = unpack_points(&text, false, Some((&places, 3))).unwrap();
            assert_eq!(back.len(), grow.len());
            for (a, b) in back.iter().zip(grow.iter()) {
                assert_eq!((a.place, a.class), (b.place, b.class));
                assert!(a.margin < 0.0 && a.margin <= b.margin && b.margin - a.margin < 0.0011);
            }
            for (a, b) in back.iter().zip(grow.iter()) {
                for k in 0..3 {
                    assert!((a.point[k] - b.point[k]).abs() < 0.0005);
                }
                assert_eq!(a.label, b.label);
            }
            let fall: FoundPoints = grow
                .iter()
                .map(|p| FoundPoint {
                    base: Some([p.point[0], p.point[1], p.point[2] - 15.5]),
                    ..p
                })
                .collect();
            let text = pack_points(&fall, true).unwrap();
            let back = unpack_points(&text, true, None).unwrap();
            assert_eq!(back.len(), fall.len());
            assert!(back.iter().all(|p| p.base.is_some()));
        }

        /// The band's margin is saved with the run (2026-10-21) and read
        /// back; a run saved before reads the margin then fixed (0.15 m).
        #[test]
        fn the_band_margin_is_saved() {
            let mut s = Settings {
                arc: true,
                ..Settings::default()
            };
            s.steps.band_margin = 0.3;
            s.steps.jumper_band_margin = 0.2;
            let v = s.to_json(&["high wind".into()]);
            assert_eq!(v["band_margin"], 0.3);
            assert_eq!(v["jumper_band_margin"], 0.2);
            let (back, _) = Settings::from_json(&v).unwrap();
            assert_eq!(back, s);
            let mut old = v.clone();
            old.as_object_mut().unwrap().remove("band_margin");
            let (back, _) = Settings::from_json(&old).unwrap();
            assert_eq!(
                back.steps.band_margin,
                ohl_clearance::positions::BAND_MARGIN
            );
        }
    }
}
