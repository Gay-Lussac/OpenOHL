// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › (the plugin's submenu, LeV/OLEI) › Distance between conductors: the still-air distance
//! between the conductors of each span by a phase distance code
//! (`.ohlpd`, [`ohl_clearance::phase_distance`]), in the weather cases
//! ticked (each on its own), for the circuits ticked; the insulation
//! levels from the Electrical circuits table (the LeV plugin's column).
//! Computed on demand in the background; worst pairs first; a click
//! selects the span and draws the worst station's line with d and z.
//!
//! A run is saved in the library of performed checks
//! ([`ohl_session::reports`]) with its parameters (the values file's text
//! included) and the pairs below z or within [`KEPT_WITHIN`] of it;
//! reopened, it shows whether the line changed since; run again, the new
//! run is compared with it and may replace it.
//!
//! The same window runs the distance under unequal wind
//! ([`Kind::UnequalWind`], [`ohl_clearance::unequal_wind`]): one weather
//! case, its wind stepped from none to its pressure on one conductor and
//! from a share of it to it on the other.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use ohl_clearance::phase_distance::{Conductor, PhaseDistanceSettings, conductors};
use ohl_io::checks::PluginCheck;
use ohl_plugins::{ValueTable, WasmCheckPlugin, WasmHost};
use ohl_session::reports::{self, CheckReport, LineState, ReportStatus};
use serde::{Deserialize, Serialize};

use crate::check_help as help;
use crate::check_ui;
use crate::job::Job;
use crate::model::Model;
use crate::run_on::{Reads, RunOn};
use crate::selection::Selection;

/// The structures at the ends of each span of a line, by section (the
/// first of an id, as [`ohl_line::Line::span_structures`] finds it): looked
/// up, not searched for every pair (a country's pairs took hours).
struct SpanEnds<'a>(std::collections::HashMap<&'a str, &'a ohl_line::Section>);

impl<'a> SpanEnds<'a> {
    fn of(line: &'a ohl_line::Line) -> Self {
        let mut by = std::collections::HashMap::new();
        for s in &line.sections {
            by.entry(s.id.as_str()).or_insert(s);
        }
        Self(by)
    }

    /// [`ohl_line::Line::span_structures`].
    fn of_span(&self, section: &str, span: usize) -> [String; 2] {
        self.0
            .get(section)
            .and_then(|s| Some([s.points.get(span)?, s.points.get(span + 1)?]))
            .map_or_else(Default::default, |[a, b]| {
                [a.structure.clone(), b.structure.clone()]
            })
    }
}

/// What its results are computed from ([`crate::revision`]).
pub(crate) const USES: crate::revision::Uses = crate::revision::Uses::LINE;

/// Its **Use local conditions**: the wind taken, the check's name for
/// the run times, what the wind is for.
const LOCAL: (ohl_line::local::Purpose, &str, &str) = (
    ohl_line::local::Purpose::Clearance,
    "phase-distance",
    "the conductors' swing and sag between the phases",
);

/// The extension of a phase distance values file when the check gives
/// none (the LeV plugin's `.ohlpd`).
const PHASE_DISTANCE_FILE_EXTENSION: &str = "ohlpd";

/// A worst station within this of a conductor's clamp is marked "at a
/// clamp" (f about 0), m.
const NEAR_CLAMP: f64 = 2.0;

/// The check's id in the library of performed checks.
pub const CHECK_ID: &str = "phase-distance";

/// The check in words.
/// (A check's title is its plugin's; this where there is none.)
pub const CHECK_TITLE: &str = "Distance between conductors";

/// The unequal wind check's id in the library of performed checks.
pub const UNEQUAL_WIND_CHECK_ID: &str = "unequal-wind";

/// The unequal wind check in words (where its plugin gives none).
pub const UNEQUAL_WIND_CHECK_TITLE: &str = "Distance between conductors under unequal wind";

pub use ohl_clearance::rules::DEFAULT_WIND_STEP;

/// The project setting holding the window's setup (per project line:
/// `app.phase_distance.<line>`; decided 2026-10-27).
pub const SETTING: &str = "app.phase_distance";

/// The same for the window under unequal wind.
pub const UNEQUAL_WIND_SETTING: &str = "app.unequal_wind";

/// Which check the window runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// The distance in the span (sag and string).
    #[default]
    Span,
    /// The distance under unequal wind.
    UnequalWind,
}

impl Kind {
    /// The plugin check's id ([`ohl_io::checks`]), also the report's.
    pub fn check_id(self) -> &'static str {
        match self {
            Kind::Span => CHECK_ID,
            Kind::UnequalWind => UNEQUAL_WIND_CHECK_ID,
        }
    }

    /// The check in words.
    pub fn title(self) -> &'static str {
        match self {
            Kind::Span => CHECK_TITLE,
            Kind::UnequalWind => UNEQUAL_WIND_CHECK_TITLE,
        }
    }

    /// The page's id.
    fn page(self) -> &'static str {
        match self {
            Kind::Span => "phase-distance-page",
            Kind::UnequalWind => "unequal-wind-page",
        }
    }

    /// The sections of [`GUIDE`] its OpenOHL buttons open: how it is
    /// measured (*1 What it checks*), *2 Scope*, *3 Rules*, *4 Model*,
    /// the results.
    pub fn guide_sections(self) -> [&'static str; 5] {
        [
            match self {
                Kind::Span => "in-the-span-how-it-is-measured-step-by-step",
                Kind::UnequalWind => "under-unequal-wind-how-it-is-measured",
            },
            "2-scope",
            "3-rules",
            "4-model",
            "the-results",
        ]
    }

    /// *What it checks*: its short line and its (?) (check pages'
    /// guidelines §6: the grey lines in the help).
    fn what_help(self) -> (&'static str, &'static str) {
        match self {
            Kind::Span => (
                "The distance between the conductors of every span against the distance z the \
                 check plugin requires there.",
                "OpenOHL measures: the pairs of conductors of each span, stations along them, the \
                 distance d between their axes, the angle β, each one's local sag and string \
                 length l_k, the sag between phase spacers. The check plugin gives the distance \
                 z required at each station, from its rule and its values (3 Rules: the values \
                 used, the project's copy, else the plugin's). Per pair the worst station and the \
                 length of conductor below z. How it is measured ↗ opens OpenOHL's page, the \
                 plugin's rule ↗ the plugin's own (when it ships one).",
            ),
            Kind::UnequalWind => (
                "The closest approach of two conductors blown by unequal wind against the \
                 distance z the check plugin requires.",
                "One conductor at a wind p, the other from a share of p up to p (4 Model), p in \
                 steps from none to the weather case's wind, from each side: the exact closest \
                 approach between their axes, against the plugin's distance z (its values: 3 \
                 Rules). How it is measured ↗ opens OpenOHL's page, the plugin's rule ↗ the \
                 plugin's own (when it ships one).",
            ),
        }
    }
}

/// The two windows' own page of the user guide (decided 2026-11-12:
/// "update the tests phase distance and differential wind as for the
/// other tests").
pub const GUIDE: &str = "user-guide/distance-between-conductors";

/// *2 Scope*: what were its grey lines, in its (?).
const SCOPE_HELP: (&str, &str) = (
    "The weather cases, how the wires are solved, the circuits and routes checked.",
    "Weather cases: each one ticked is checked on its own, both conductors of a pair from the \
     same case (under unequal wind one case: its wind is the largest of the steps, its \
     temperature and ice kept). Wires by: how every wire is solved (each section's own \
     calculation, or e.g. the final sag). Circuits: a pair is checked when both its \
     conductors' circuits are ticked (none: Run greyed). Routes and alignments: only the pairs \
     on them (none ticked: the whole line). Fewer cases, circuits or routes: a faster run.",
);

/// *3 Rules*: what were its grey lines, in its (?).
const RULES_HELP: (&str, &str) = (
    "The check plugin's part: its values, its choices, a value per circuit where it needs one.",
    "OpenOHL has no rule of its own for this check: the distance z comes from the check \
     plugin's rule and its values file. The values used are shown as tables, locked: the \
     project's copy (edited by an admin of the project, used by every run on it), else the \
     plugin's; Choose a values file… uses another one for this session. The plugin's choices \
     (e.g. a diagram) and, when it needs one, a value per circuit (e.g. an insulation level, \
     the same as the Electrical circuits table's column) are set here. The plugin's rule ↗ \
     opens the plugin's own page on its rule.",
);

/// What **Show all not met** does, on hover and in the user guide.
pub const SHOW_ALL_HELP: &str = "Every pair below z drawn at once in the 3D view while the \
results are shown: its two wires as the check computed them (in the pair's weather case; under \
unequal wind each at its wind) and the line between the worst station's points with d, z and \
the case. Display only: nothing is solved again.";

/// A saved report keeps the pairs below z and those within this of it,
/// m (all of them are counted).
pub const KEPT_WITHIN: f64 = 1.0;

/// One pair of conductors in one weather case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// Weather case.
    pub case: String,
    /// Each conductor's span (section, span index).
    pub span: [(String, usize); 2],
    /// Each span's first and last structure, in the line's direction
    /// (2026-12-01; a report saved before: filled from the line when
    /// opened, empty where its span is no more).
    #[serde(default, skip_serializing_if = "no_structures")]
    pub structures: [[String; 2]; 2],
    /// Each conductor's circuit and phase, in words.
    pub what: [String; 2],
    /// Within one electrical system, or towards an earth wire: C₁.
    #[serde(alias = "same_circuit")]
    pub same_system: bool,
    /// Between the same two structures (else a nearby pair).
    pub same_span: bool,
    /// Nominal voltage used, kV.
    pub kv: f64,
    /// Distance at the worst station, m.
    pub distance: f64,
    /// Required z there, m.
    pub required: f64,
    /// Conductor below z, m.
    pub length_below: f64,
    /// The worst station's points.
    pub at: [[f64; 3]; 2],
    /// Where along each conductor, m.
    pub along: [f64; 2],
    /// The worst station is within [`NEAR_CLAMP`] of a clamp.
    pub at_clamp: bool,
    /// Local sag of each, m.
    #[serde(deserialize_with = "nan::pair")]
    pub sag: [f64; 2],
    /// l_k of each, m.
    #[serde(deserialize_with = "nan::pair")]
    pub lk: [f64; 2],
    /// System angle, degrees.
    #[serde(deserialize_with = "nan::one")]
    pub beta: f64,
    /// k of each (none under unequal wind: NaN, written `null`).
    #[serde(deserialize_with = "nan::pair")]
    pub k: [f64; 2],
    /// C after the altitude (the height correction), m.
    #[serde(deserialize_with = "nan::one")]
    pub c: f64,
    /// C as read from the values, before the height correction, m
    /// (2026-12-01; NaN, written `null`: a plugin or a report from
    /// before, or a plugin that does not give it).
    #[serde(default = "nan::none", deserialize_with = "nan::one")]
    pub c_table: f64,
    /// Mean conductor height of the span, m above sea level: the height
    /// correction of C is taken at it (2026-12-01; NaN: a report from
    /// before).
    #[serde(default = "nan::none", deserialize_with = "nan::one")]
    pub altitude: f64,
    /// The rule applied (e.g. "2.2.1"; "2.2.4 (phase spacers)").
    #[serde(default)]
    pub rule: String,
    /// Under unequal wind: the wind pressure on each, Pa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressure: Option<[f64; 2]>,
    /// Under unequal wind: the side it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    /// The two conductors as measured, to draw the pair without solving
    /// again: under unequal wind each at its wind; in the span (decided
    /// 2026-12-11) the subconductor of each the worst station is on, in
    /// the case as the check solved it — kept for the pairs a saved
    /// report keeps (below z or within [`KEPT_WITHIN`] of it), none for
    /// the others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wires: Vec<Vec<[f64; 3]>>,
}

/// A number not given (NaN) is written `null` in JSON (serde_json's way)
/// and read back as NaN. (A saved unequal wind report, whose k is none,
/// could not be opened again before 2026-11-04: `null` was refused.)
mod nan {
    use serde::{Deserialize, Deserializer};

    /// Not given (a field missing in a report saved before it).
    pub fn none() -> f64 {
        f64::NAN
    }

    /// A number; `null`: NaN.
    pub fn one<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::NAN))
    }

    /// Two numbers; each `null`: NaN.
    pub fn pair<'de, D: Deserializer<'de>>(d: D) -> Result<[f64; 2], D::Error> {
        let [a, b] = <[Option<f64>; 2]>::deserialize(d)?;
        Ok([a.unwrap_or(f64::NAN), b.unwrap_or(f64::NAN)])
    }
}

/// No structures named (a report saved before 2026-12-01 kept none).
fn no_structures(s: &[[String; 2]; 2]) -> bool {
    s.iter().flatten().all(String::is_empty)
}

/// The plugin's C at the worst station, from its numbers after z: with
/// the height correction (C used) and before it (C from its table).
/// `first`: where C used is (2 in the span, after k of each; 0 under
/// unequal wind); C from the table follows it. A plugin from before
/// 2026-12-01 sends no C from the table: NaN (shown "—").
fn plugin_c(values: &[f64], first: usize) -> (Option<f64>, f64) {
    let c = values.get(first).copied();
    let table = values.get(first + 1).copied().unwrap_or(f64::NAN);
    (c, table)
}

impl Row {
    /// d − z, m.
    pub fn margin(&self) -> f64 {
        self.distance - self.required
    }

    /// The pair in its case, to compare runs: its spans and its two
    /// conductors (a span's phases are pairs of the same spans).
    fn key(&self) -> PairKey {
        (self.case.clone(), self.span.clone(), self.what.clone())
    }
}

/// A weather case as checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseParams {
    /// Its name.
    pub name: String,
    /// Wire temperature, °C.
    pub temperature_c: f64,
    /// Wind pressure, Pa.
    pub wind_pressure_pa: f64,
    /// Ice thickness, m.
    pub ice_thickness_m: f64,
    /// Ice load given, N/m.
    pub ice_load_n_m: Option<f64>,
}

/// Every parameter of a run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Params {
    /// The values file's name.
    pub values_file: String,
    /// Its text, as used.
    pub values_text: String,
    /// SHA-256 of the text.
    pub values_sha256: String,
    /// The k diagram (index; the first choice).
    pub diagram: usize,
    /// The plugin's choices (the k diagram first).
    #[serde(default)]
    pub choices: Vec<u32>,
    /// The plugin that ran it, with its version.
    #[serde(default)]
    pub plugin: String,
    /// Its name.
    pub diagram_name: String,
    /// Station spacing, m.
    pub spacing: f64,
    /// Nearby spans too.
    pub nearby: bool,
    /// Their distance, m.
    pub max_distance: f64,
    /// Circuits ticked (none: all).
    pub circuits: Option<Vec<String>>,
    /// The weather cases.
    pub cases: Vec<CaseParams>,
    /// The insulation level used for each circuit.
    pub levels: BTreeMap<String, String>,
    /// Under unequal wind: the wind step, Pa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_step_pa: Option<f64>,
    /// Under unequal wind: the other conductor's least share of the wind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low_share: Option<f64>,
    /// How the wires were solved (2026-11-01; none: each section's own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculation: Option<ohl_line::condition::Calculation>,
}

/// What a saved report keeps as results.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// Pairs checked.
    pub pairs: usize,
    /// Pairs below z.
    pub below: usize,
    /// Conductor below z, all pairs, m.
    pub length_below_m: f64,
    /// The code's name.
    pub code: String,
    /// The notes of the run.
    pub notes: Vec<String>,
    /// The pairs below z or within [`KEPT_WITHIN`] of it, worst first.
    pub rows: Vec<Row>,
}

/// What a check found.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// The code's name.
    pub code: String,
    /// The diagram used.
    pub diagram: String,
    /// Notes (cases not solved, sections not solved).
    pub notes: Vec<String>,
    /// Pairs of every case, worst first.
    pub rows: Vec<Row>,
    /// Pairs checked (a saved report keeps only some rows).
    pub pairs: usize,
    /// Its parameters.
    pub params: Params,
    /// The state of the line it ran on (a project).
    pub state: Option<LineState>,
}

impl Report {
    /// Pairs below z, and conductor below z (m).
    fn below(&self) -> (usize, f64) {
        let b: Vec<&Row> = self.rows.iter().filter(|r| r.margin() < 0.0).collect();
        (b.len(), b.iter().map(|r| r.length_below).sum())
    }
}

/// A pair compared with the saved report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Below z now, not before.
    New,
    /// Below z before, not now.
    Fixed,
    /// Below z both times, worse now (by more than 1 cm).
    Worse,
    /// Below z both times, better now.
    Better,
}

impl Change {
    fn text(self) -> &'static str {
        match self {
            Change::New => "new",
            Change::Fixed => "fixed",
            Change::Worse => "worse",
            Change::Better => "better",
        }
    }
}

/// A pair, in its case.
type PairKey = (String, [(String, usize); 2], [String; 2]);

/// A run compared with a saved report: each pair's change, and the saved
/// pairs below z that are no more (their spans gone).
#[derive(Debug, Clone, Default)]
pub struct Comparison {
    /// By pair.
    pub changes: BTreeMap<PairKey, Change>,
    /// Saved pairs below z not found now.
    pub gone: usize,
}

impl Comparison {
    /// Compares a new run with the saved rows.
    pub fn of(new: &[Row], saved: &[Row]) -> Self {
        let old: BTreeMap<PairKey, &Row> = saved.iter().map(|r| (r.key(), r)).collect();
        let mut out = Comparison::default();
        for r in new {
            let before = old.get(&r.key()).map(|o| o.margin());
            let now = r.margin();
            let change = match before {
                Some(b) if b < 0.0 && now >= 0.0 => Some(Change::Fixed),
                Some(b) if b < 0.0 && now < b - 0.01 => Some(Change::Worse),
                Some(b) if b < 0.0 && now > b + 0.01 => Some(Change::Better),
                Some(b) if b < 0.0 => None,
                _ if now < 0.0 => Some(Change::New),
                _ => None,
            };
            if let Some(c) = change {
                out.changes.insert(r.key(), c);
            }
        }
        let now: BTreeSet<PairKey> = new.iter().map(Row::key).collect();
        out.gone = saved
            .iter()
            .filter(|r| r.margin() < 0.0 && !now.contains(&r.key()))
            .count();
        out
    }

    /// Counts in words.
    pub fn summary(&self) -> String {
        let n = |c: Change| self.changes.values().filter(|x| **x == c).count();
        let mut s = format!(
            "{} new, {} fixed, {} worse, {} better",
            n(Change::New),
            n(Change::Fixed),
            n(Change::Worse),
            n(Change::Better)
        );
        if self.gone > 0 {
            s.push_str(&format!(", {} gone (their spans are no more)", self.gone));
        }
        s
    }
}

/// A question waiting in the window.
#[derive(Debug, Clone, PartialEq)]
enum Ask {
    /// A report of this name exists: replace it?
    Overwrite(String),
    /// Run again: replace the saved report with this run?
    Replace,
}

/// A line to draw: the worst station of a pair, with its label.
pub type Measure = ([f64; 3], [f64; 3], String);

/// A wire to draw, with its label (a conductor as measured: in its case,
/// under unequal wind at its own wind).
pub type MeasureWire = (Vec<[f64; 3]>, String);

/// A pair drawn as measured: its line (d and z) and its two wires.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// The line between the worst station's points, labelled.
    pub measure: Measure,
    /// The two conductors as measured, labelled (none in a report saved
    /// before they were kept).
    pub wires: Vec<MeasureWire>,
}

impl Row {
    /// The pair to draw: its line labelled with d and z (and its case,
    /// `with_case`), its two wires as measured labelled with the
    /// conductor and its case or wind.
    pub fn drawn(&self, with_case: bool) -> Drawn {
        let d = ohl_clearance::written::decimals(self.distance, self.required, 2);
        let mut label = format!("d {:.d$} m · z {:.d$} m", self.distance, self.required);
        if with_case {
            label.push_str(&format!(" · {}", self.case));
        }
        let side = self.side.as_deref().unwrap_or("right");
        let wires = self
            .wires
            .iter()
            .zip(&self.what)
            .enumerate()
            .map(|(k, (w, what))| {
                let label = match self.pressure {
                    Some(p) if p[k] > 0.0 => format!("{what} at {:.0} Pa from the {side}", p[k]),
                    Some(_) => format!("{what} in still air"),
                    None => format!("{what} in {}", self.case),
                };
                (w.clone(), label)
            })
            .collect();
        Drawn {
            measure: (self.at[0], self.at[1], label),
            wires,
        }
    }
}

/// The subconductor of conductor `c` its worst station `at` is on (the
/// conductor itself when single), as the check solved it: the wire the
/// distance was measured to.
fn measured_wire(c: &Conductor, at: [f64; 3]) -> Vec<[f64; 3]> {
    use ohl_core::geometry::vec3::dist;
    let nearest = |p: &[[f64; 3]]| {
        p.iter()
            .enumerate()
            .min_by(|a, b| dist(*a.1, at).total_cmp(&dist(*b.1, at)))
            .map(|x| x.0)
    };
    let Some(k) = nearest(&c.wire.points) else {
        return Vec::new();
    };
    // The subconductors are the centre line moved across and up: the one
    // nearest at the centre line's nearest point.
    ohl_clearance::phase_distance::subconductors(&c.wire)
        .into_iter()
        .filter(|s| s.len() > k)
        .min_by(|a, b| dist(a[k], at).total_cmp(&dist(b[k], at)))
        .unwrap_or_default()
}

/// What the window asks of the application.
#[derive(Default)]
pub struct Out {
    /// A span to go to.
    pub go: Option<Selection>,
    /// The line to draw (d and z), replacing the last.
    pub measure: Option<Measure>,
    /// A command to apply (a report saved).
    pub apply: Option<(String, ohl_session::Command)>,
    /// The weather case of the result clicked, by name: drawn on the
    /// pair's sections ([`crate::result_case`]; the case shown for the
    /// line kept).
    pub case: Option<String>,
    /// The sections of the pair clicked.
    pub sections: Vec<String>,
    /// Under unequal wind, the winds of the pair clicked in words ("300
    /// and 180 Pa from the right"): said with its case on the span
    /// (decided 2026-10-28).
    pub wind: Option<String>,
    /// The wires to draw, replacing the last (empty: none).
    pub wires: Option<Vec<MeasureWire>>,
    /// Every pair below z drawn at once (**Show all not met**), replacing
    /// the last (empty: none).
    pub all: Option<Arc<Vec<Drawn>>>,
    /// A section of its user guide page to open ([`Kind::guide_sections`]).
    pub guide: Option<&'static str>,
}

/// The Distance between conductors window (and the one under unequal
/// wind).
pub struct PhaseDistanceWindow {
    /// The check it runs.
    pub kind: Kind,
    /// **Use local conditions** (decided 2026-11-03): the distances with the structures'
    /// wind for clearances and wire ice on their spans.
    pub local: bool,
    /// To be shown (the app opens its page).
    pub open: bool,
    /// A values file chosen (none: the project's copy, else the
    /// plugin's).
    pub file: Option<PathBuf>,
    /// Weather cases ticked (indices in the model's cases).
    pub cases: BTreeSet<usize>,
    /// Circuits ticked (none: all).
    pub circuits: Option<BTreeSet<String>>,
    /// The circuits and routes checked (2026-10-28; the circuits the
    /// same as [`Self::circuits`]): the pairs off the routes left out.
    pub scope: check_ui::Scope,
    /// The settings (circuits: from `circuits`).
    pub settings: PhaseDistanceSettings,
    /// The plugin's choices (the k diagram).
    pub choices: Vec<u32>,
    /// Under unequal wind: the wind step, Pa.
    pub wind_step: f64,
    /// Under unequal wind: the other conductor's least share of the wind.
    pub low_share: f64,
    /// How the wires are solved (decided 2026-11-01: e.g. the final sag;
    /// none: each section's own). Set in OpenOHL, not by the plugin.
    pub calculation: ohl_clearance::calculation::Calc,
    /// The row clicked.
    pub picked: Option<usize>,
    /// **Show all not met** (decided 2026-12-11): every pair below z drawn
    /// at once while the results are shown (on by default).
    pub show_all: bool,
    /// What the views were last given for it (the run, its rows, shown):
    /// given again when that changes ([`Out::all`]).
    pub(crate) all_sent: Option<(u64, usize, bool)>,
    /// The values of a saved report (file name, text), used instead of
    /// the file until another is chosen.
    pub values: Option<(String, String)>,
    /// The saved report shown or run again.
    pub loaded: Option<CheckReport>,
    /// The name to save under.
    pub save_name: String,
    /// The last run compared with the saved report.
    pub comparison: Option<Comparison>,
    ask: Option<Ask>,
    compared: bool,
    save_error: Option<String>,
    /// The values being edited (an admin): the file's text.
    pub(crate) editing: Option<String>,
    /// A cell being typed: (table, row, column), its text.
    cell: Option<([u32; 3], String)>,
    /// The plugin running the check, for the plugins in use.
    plugin: Option<Loaded>,
    /// The text of the values file chosen, as shown ([`KeptFile`]).
    file_text: KeptFile,
    /// The values shown as tables, for their text.
    tables: Option<(String, Result<Vec<ValueTable>, String>)>,
    pub(crate) values_error: Option<String>,
    /// The project's copy of a values file to keep (`Some` text) or
    /// remove (`None`), done by [`PhaseDistanceWindow::apply_values`]
    /// after the window (a logged change of the project).
    pub(crate) pending_values: Option<(String, Option<String>)>,
    /// The line's state against the saved report's, for this line version.
    since: Option<(u64, String, bool)>,
    pub(crate) job: Job<Report>,
    /// Under unequal wind, the run under way: how far it is.
    progress: Option<Arc<UnequalProgress>>,
    /// The results table's rows, for (the run, compared or not, the rows
    /// kept): built once, not every frame (2026-11-04).
    pub(crate) table: check_ui::CachedRows<(u64, bool, usize)>,
    /// The setup kept in the project ([`SETTING`]).
    kept: check_ui::Kept,
}

/// How far a run under unequal wind is (decided 2026-11-04: a progress bar,
/// not only the time since the start): the line solved at each wind
/// level, then the pairs measured.
#[derive(Debug, Default)]
struct UnequalProgress {
    /// The wind levels solved (each side), of `levels`.
    solved: std::sync::atomic::AtomicUsize,
    levels: usize,
    /// When the pairs started being measured.
    pairs_from: std::sync::Mutex<Option<std::time::Instant>>,
    /// The pairs measured, of how many.
    pairs: ohl_clearance::unequal_wind::PairProgress,
}

impl UnequalProgress {
    /// The footer's bar and words, `elapsed` since the start.
    fn shown(&self, elapsed: std::time::Duration) -> check_ui::Progress {
        use std::sync::atomic::Ordering::Relaxed;
        let from = *self.pairs_from.lock().expect("not poisoned");
        match from {
            None => {
                let done = self.solved.load(Relaxed);
                let mut p = check_ui::Progress::of(elapsed, done, self.levels);
                p.text = format!(
                    "step 1 of 2, the line solved at each wind: {done} of {} — {}",
                    self.levels, p.text
                );
                p
            }
            Some(t) => {
                let (done, total) = (
                    self.pairs.done.load(Relaxed),
                    self.pairs.total.load(Relaxed),
                );
                let mut p = check_ui::Progress::of(t.elapsed(), done, total);
                p.text = format!(
                    "step 2 of 2, the pairs measured: {done} of {total} — {:.0} s in all, {}",
                    elapsed.as_secs_f64(),
                    p.text
                );
                p
            }
        }
    }
}

impl Default for PhaseDistanceWindow {
    fn default() -> Self {
        Self::new(Kind::Span)
    }
}

impl PhaseDistanceWindow {
    /// The window of `kind`.
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            local: false,
            open: false,
            file: None,
            cases: BTreeSet::new(),
            circuits: None,
            scope: check_ui::Scope::default(),
            settings: PhaseDistanceSettings::default(),
            choices: Vec::new(),
            wind_step: DEFAULT_WIND_STEP,
            low_share: ohl_clearance::unequal_wind::UnequalWindSettings::default().low_share,
            calculation: None,
            picked: None,
            show_all: true,
            all_sent: None,
            values: None,
            loaded: None,
            save_name: String::new(),
            comparison: None,
            ask: None,
            compared: true,
            save_error: None,
            editing: None,
            cell: None,
            plugin: None,
            file_text: KeptFile::default(),
            tables: None,
            values_error: None,
            pending_values: None,
            since: None,
            job: Job::default(),
            progress: None,
            table: Default::default(),
            kept: Default::default(),
        }
    }
}

/// The check plugin, loaded for the plugins in use.
struct Loaded {
    /// The check plugins' directories it was looked for in.
    dirs: Vec<PathBuf>,
    /// The host, the check, an instance for the window's calls.
    check: Result<(Arc<WasmHost>, PluginCheck, WasmCheckPlugin), String>,
    /// The weather the plugin suggests for the check (its `check-weather`
    /// export), if any.
    weather: Option<ohl_plugins::WeatherHint>,
}

/// The project's weather case matching `hint`: the same temperature
/// (within 0.5 °C), wind (within 1 Pa) and ice (with or without); else
/// the windiest of that temperature and ice; `None` when none is.
fn case_for(cases: &[&ohl_weather::WeatherCase], hint: &ohl_plugins::WeatherHint) -> Option<usize> {
    let iced = |c: &ohl_weather::WeatherCase| {
        c.ice_thickness.si() > 0.0 || c.ice_load.is_some_and(|l| l.si() > 0.0)
    };
    let alike = |c: &ohl_weather::WeatherCase| {
        (c.temperature.celsius() - hint.temperature_c).abs() <= 0.5 && iced(c) == hint.ice
    };
    let found = || cases.iter().enumerate().filter(|(_, c)| alike(c));
    found()
        .find(|(_, c)| (c.wind_pressure.si() - hint.wind_pa).abs() <= 1.0)
        .or_else(|| {
            found()
                .filter(|(_, c)| c.wind_pressure.si() > 0.0)
                .max_by(|(i, a), (j, b)| {
                    a.wind_pressure
                        .si()
                        .total_cmp(&b.wind_pressure.si())
                        .then(j.cmp(i))
                })
        })
        .map(|(k, _)| k)
}

/// The plugins' check `id` (of the distance between conductors), loaded.
fn load_plugin(
    model: &Model,
    id: &str,
) -> Result<(Arc<WasmHost>, PluginCheck, WasmCheckPlugin), String> {
    let check = model
        .checks
        .iter()
        .find(|c| c.info.id == id)
        .cloned()
        .ok_or_else(|| {
            let mut why = "no check plugin in use runs it: install a plugin that does or turn it \
                           on (File › Plugins › Plugin manager)"
                .to_owned();
            if !model.check_problems.is_empty() {
                why.push_str(&format!(" ({})", model.check_problems.join("; ")));
            }
            why
        })?;
    let host = Arc::new(WasmHost::new().map_err(|e| e.to_string())?);
    let instance = host.load_check(&check.dir).map_err(|e| e.to_string())?;
    Ok((host, check, instance))
}

/// The name of the plugin's values file (`<plugin>.<extension>`).
fn values_name(check: &PluginCheck) -> String {
    let plugin = check.plugin.split(' ').next().unwrap_or_default();
    format!("{plugin}.{}", check.info.values_extension)
}

/// The plugin's circuit column (the insulation level) and its default
/// value (none set by the column: `high`).
fn level_column(model: &Model, check: &PluginCheck) -> (Option<String>, String) {
    let key = check.info.circuit_columns.first().cloned();
    let default = key
        .as_ref()
        .and_then(|k| model.plugin_columns.iter().find(|c| &c.key == k))
        .and_then(|c| c.default.clone())
        .unwrap_or_else(|| "high".into());
    (key, default)
}

/// The still-air cases at 10 °C (the LeV's f), else none.
fn still_air_10(model: &Model) -> BTreeSet<usize> {
    model
        .cases
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            let c = &c.case;
            (c.temperature.celsius() - 10.0).abs() < 0.01
                && c.wind_pressure.si() == 0.0
                && c.ice_thickness.si() == 0.0
                && c.ice_load.is_none_or(|l| l.si() == 0.0)
        })
        .map(|(k, _)| k)
        .collect()
}

/// The circuits of the line (names of its sections' circuits), sorted.
fn circuit_names(model: &Model) -> Vec<String> {
    let mut v: Vec<String> = model
        .line
        .sections
        .iter()
        .map(|s| s.circuit_name.clone())
        .collect();
    v.sort();
    v.dedup();
    v
}

/// The value of plugin column `key` each circuit is checked with: its
/// sections' (the Electrical circuits table's column), else `default`;
/// sections of a circuit set differently: the last value in order
/// (`high` over `low`).
fn levels(model: &Model, key: &str, default: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for s in &model.line.sections {
        let v = s
            .fields
            .get(key)
            .map(|v| v.trim().to_ascii_lowercase())
            .unwrap_or_else(|| default.to_owned());
        let e = out
            .entry(s.circuit_name.clone())
            .or_insert_with(|| v.clone());
        if v > *e {
            *e = v;
        }
    }
    out
}

/// Where the values come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// A saved report's.
    Report,
    /// The plugin's own.
    Plugin,
    /// The project's copy (an admin's edit).
    Project,
    /// A file.
    File,
}

/// The text of a values file as last read, for showing it (decided
/// 2026-11-10: the window read the file on every frame): read again when
/// another file is chosen or the file's time or length on disk changed.
/// A run reads the file itself ([`PhaseDistanceWindow::current_values`]).
#[derive(Debug, Default)]
struct KeptFile(Option<(FileStamp, Result<String, String>)>);

/// A file, its time and its length (none: not there).
type FileStamp = (PathBuf, Option<(std::time::SystemTime, u64)>);

#[cfg(test)]
thread_local! {
    /// How often this thread read a values file for showing it.
    static FILES_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl KeptFile {
    /// The text of `file`, or why it does not read.
    fn text(&mut self, file: &std::path::Path) -> &Result<String, String> {
        let stamp: FileStamp = (file.to_path_buf(), crate::revision::file_time(file));
        if !self.0.as_ref().is_some_and(|(s, _)| *s == stamp) {
            #[cfg(test)]
            FILES_READ.with(|n| n.set(n.get() + 1));
            let text =
                std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()));
            self.0 = Some((stamp, text));
        }
        &self.0.as_ref().expect("just set").1
    }
}

/// Kind of the project's library files holding edited values.
const VALUES_KIND: &str = "phase-distance";

/// The project's copy of the values file `name`, if an admin made one.
fn project_values(model: &Model, name: &str) -> Option<String> {
    // (A viewer's too: their session is kept apart.)
    let s = model.session()?;
    s.library_files(VALUES_KIND)
        .ok()?
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, t)| t)
}

/// The user is an admin of the project.
fn is_admin(model: &Model) -> bool {
    model.editing.as_ref().is_ok_and(|e| {
        e.session
            .role(&e.user)
            .is_ok_and(|r| r == Some(ohl_session::Role::Admin))
    })
}

/// Keeps `text` as the project's copy of values file `name` (admins),
/// headed by who edited it when.
fn save_values(model: &mut Model, name: &str, text: &str) -> Result<(), String> {
    if !is_admin(model) {
        return Err("only an admin of the project may change the values".into());
    }
    let e = model
        .editing
        .as_ref()
        .map_err(|e| format!("read-only: {e}"))?;
    let time = e.session.now().map_err(|e| e.to_string())?;
    let body: String = text
        .lines()
        .skip_while(|l| {
            // The header's former wording, from before OpenOHL.
            l.starts_with("# Edited in OHL-Design") || l.starts_with("# Edited in OLS CAD")
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let text = format!(
        "# Edited in OHL-Design by {} on {time} (the project's copy of {name}).\n{body}",
        e.user
    );
    let op = ohl_server::Op::PutLibrary {
        kind: VALUES_KIND.into(),
        name: name.into(),
        text,
    };
    values_op(model, op)
}

/// Removes the project's copy of values file `name` (admins).
fn reset_values(model: &mut Model, name: &str) -> Result<(), String> {
    if !is_admin(model) {
        return Err("only an admin of the project may change the values".into());
    }
    let op = ohl_server::Op::DeleteLibrary {
        kind: VALUES_KIND.into(),
        name: name.into(),
    };
    values_op(model, op)
}

/// The project's copy of a values file changed: through the server when
/// joined, as every change of the project.
fn values_op(model: &mut Model, op: ohl_server::Op) -> Result<(), String> {
    model
        .project_op("the phase distance values", op)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The values as the plugin shows them; typed in (a cell at a time,
/// through the plugin) when `edit`: the cell changed and its text.
fn value_tables_ui(
    ui: &mut egui::Ui,
    tables: &[ValueTable],
    edit: bool,
    cell: &mut Option<([u32; 3], String)>,
) -> Option<([u32; 3], String)> {
    let mut changed = None;
    // One table under the other, each across the window's width: its
    // columns spread over it (decided 2026-11-04: "the table stops way
    // before the window which makes for a huge unused space").
    ui.vertical(|ui| {
        for (ti, t) in tables.iter().enumerate() {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(&t.title).strong())
                    .on_hover_text(&t.note);
                let n = t.columns.len().max(1) as f32;
                let gap = help::GRID_SPACING[0];
                // Rounded down, a little short of the width: a grid as
                // wide as the space would widen the window it is in by
                // its margins every frame.
                let column = ((ui.available_width() - 8.0 - gap * (n - 1.0)) / n)
                    .floor()
                    .max(40.0);
                egui::Grid::new(("phase-distance-values", ti))
                    .striped(true)
                    .spacing(help::GRID_SPACING)
                    .min_col_width(column)
                    .show(ui, |ui| {
                        for h in &t.columns {
                            ui.label(egui::RichText::new(h).small().strong());
                        }
                        ui.end_row();
                        for (ri, row) in t.rows.iter().enumerate() {
                            for (ci, text) in row.iter().enumerate() {
                                let id = [ti as u32, ri as u32, ci as u32];
                                let editable = edit && t.editable.get(ci).copied().unwrap_or(false);
                                if !editable {
                                    ui.label(egui::RichText::new(text).monospace());
                                    continue;
                                }
                                let mut typed = match cell {
                                    Some((c, s)) if *c == id => s.clone(),
                                    _ => text.clone(),
                                };
                                let r = ui.add(
                                    egui::TextEdit::singleline(&mut typed)
                                        .desired_width(56.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                if r.changed() {
                                    *cell = Some((id, typed.clone()));
                                }
                                if r.lost_focus()
                                    && cell.as_ref().is_some_and(|(c, _)| *c == id)
                                    && let Some((c, s)) = cell.take()
                                    && s != *text
                                {
                                    changed = Some((c, s));
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
            if ti + 1 < tables.len() {
                ui.add_space(6.0);
            }
        }
    });
    changed
}

impl PhaseDistanceWindow {
    /// Keeps or removes the project's copy of the values chosen in the
    /// window (a change of the project, logged).
    pub fn apply_values(&mut self, model: &mut Model) {
        let Some((name, text)) = self.pending_values.take() else {
            return;
        };
        let saving = text.is_some();
        let result = match text {
            Some(t) => save_values(model, &name, &t),
            None => reset_values(model, &name),
        };
        match result {
            Ok(()) if saving => {
                self.editing = None;
                self.values = None;
                self.file = None;
                self.values_error = None;
            }
            Ok(()) => self.values_error = None,
            Err(e) => self.values_error = Some(e),
        }
    }

    /// Opens the window: the still-air 10 °C cases ticked when none is.
    pub fn show(&mut self, model: &Model) {
        self.open = true;
        self.ensure_plugin(model);
        self.cases.retain(|k| *k < model.cases.len());
        match self.kind {
            Kind::Span if self.cases.is_empty() => self.cases = still_air_10(model),
            Kind::UnequalWind if self.cases.len() != 1 => {
                // One case: the plugin's suggestion (decided 2026-10-27:
                // the LeV's 10 °C + 650 Pa) when the project has it, else
                // the first with the most wind.
                let suggested = self
                    .plugin
                    .as_ref()
                    .and_then(|p| p.weather.as_ref())
                    .and_then(|h| {
                        let cases: Vec<&ohl_weather::WeatherCase> =
                            model.cases.iter().map(|c| &c.case).collect();
                        case_for(&cases, h)
                    });
                let windiest = model
                    .cases
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.case.wind_pressure.si() > 0.0)
                    .max_by(|(i, a), (j, b)| {
                        a.case
                            .wind_pressure
                            .si()
                            .total_cmp(&b.case.wind_pressure.si())
                            .then(j.cmp(i))
                    })
                    .map(|(k, _)| k);
                let first = self.cases.first().copied();
                self.cases = first.or(suggested).or(windiest).into_iter().collect();
            }
            _ => {}
        }
    }

    /// Loads the check plugin when the plugins in use changed.
    pub(crate) fn ensure_plugin(&mut self, model: &Model) {
        if self
            .plugin
            .as_ref()
            .is_some_and(|p| p.dirs == model.check_plugins)
        {
            return;
        }
        let check = load_plugin(model, self.kind.check_id());
        let mut weather = None;
        if let Ok((host, c, _)) = &check {
            self.choices = c.info.choices.iter().map(|x| x.default).collect();
            weather = host
                .check_weather(&c.dir, self.kind.check_id())
                .ok()
                .flatten();
        }
        self.plugin = Some(Loaded {
            dirs: model.check_plugins.clone(),
            check,
            weather,
        });
        self.tables = None;
    }

    /// The check plugin, or why there is none.
    pub(crate) fn check(&self) -> Result<&PluginCheck, String> {
        match self.plugin.as_ref().map(|p| &p.check) {
            Some(Ok((_, c, _))) => Ok(c),
            Some(Err(e)) => Err(e.clone()),
            None => Err("the check plugin is not loaded yet".into()),
        }
    }

    /// The values of `text` as tables (the plugin's), kept for the text.
    pub(crate) fn tables_of(&mut self, text: &str) -> Result<Vec<ValueTable>, String> {
        if let Some((t, r)) = &self.tables
            && t == text
        {
            return r.clone();
        }
        let r = match self.plugin.as_mut().map(|p| &mut p.check) {
            Some(Ok((_, c, instance))) => instance
                .value_tables(&c.info.id, text)
                .map_err(|e| e.to_string())
                .and_then(|r| r),
            Some(Err(e)) => Err(e.clone()),
            None => Err("the check plugin is not loaded yet".into()),
        };
        self.tables = Some((text.to_owned(), r.clone()));
        r
    }

    /// `text` with a cell set, through the plugin.
    pub(crate) fn edit_cell(
        &mut self,
        text: &str,
        cell: [u32; 3],
        value: &str,
    ) -> Result<String, String> {
        match self.plugin.as_mut().map(|p| &mut p.check) {
            Some(Ok((_, c, instance))) => instance
                .edit_value(&c.info.id, text, cell, value)
                .map_err(|e| e.to_string())?,
            Some(Err(e)) => Err(e.clone()),
            None => Err("the check plugin is not loaded yet".into()),
        }
    }

    /// The last check's report, and whether one runs.
    #[cfg(test)]
    pub fn report(&self) -> (Option<&Result<Report, String>>, bool) {
        (self.job.result.as_ref(), self.job.running())
    }

    /// Starts the check in the background (cases not solved yet are
    /// solved there).
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        if self.cases.is_empty() {
            self.job.result = Some(Err("tick a weather case".into()));
            return;
        }
        if self.kind == Kind::UnequalWind && self.cases.len() != 1 {
            self.job.result = Some(Err("choose one weather case (its wind)".into()));
            return;
        }
        self.ensure_plugin(model);
        let (host, check) = match self.plugin.as_ref().map(|p| &p.check) {
            Some(Ok((h, c, _))) => (h.clone(), c.clone()),
            Some(Err(e)) => {
                self.job.result = Some(Err(e.clone()));
                return;
            }
            None => return,
        };
        self.picked = None;
        self.comparison = None;
        self.ask = None;
        self.compared = self.loaded.is_none();
        let (values_file, text) = match self.current_values(model) {
            Ok((name, text, _)) => (name, text),
            Err(e) => {
                self.job.result = Some(Err(e));
                return;
            }
        };
        let (key, default) = level_column(model, &check);
        let choices = self.choices.clone();
        let diagram_name = check
            .info
            .choices
            .first()
            .zip(choices.first())
            .and_then(|(c, k)| c.options.get(*k as usize).cloned())
            .unwrap_or_default();
        let mut params = Params {
            values_sha256: ohl_session::versions::hash(&text),
            values_file,
            values_text: text,
            diagram: choices.first().copied().unwrap_or(0) as usize,
            choices: choices.clone(),
            plugin: check.plugin.clone(),
            diagram_name: diagram_name.clone(),
            spacing: self.settings.spacing,
            nearby: self.settings.nearby,
            max_distance: self.settings.max_distance,
            circuits: self.circuits.as_ref().map(|c| c.iter().cloned().collect()),
            cases: self
                .cases
                .iter()
                .filter_map(|k| model.cases.get(*k))
                .map(|c| CaseParams {
                    name: c.case.name.clone(),
                    temperature_c: c.case.temperature.celsius(),
                    wind_pressure_pa: c.case.wind_pressure.si(),
                    ice_thickness_m: c.case.ice_thickness.si(),
                    ice_load_n_m: c.case.ice_load.map(|l| l.si()),
                })
                .collect(),
            levels: key
                .as_deref()
                .map(|k| levels(model, k, &default))
                .unwrap_or_default(),
            wind_step_pa: (self.kind == Kind::UnequalWind).then_some(self.wind_step),
            low_share: (self.kind == Kind::UnequalWind).then_some(self.low_share),
            calculation: self.calculation,
        };
        let state = model
            .editing
            .as_ref()
            .ok()
            .and_then(|e| e.session.check_state().ok());
        // The line with the local conditions when ticked (the wind for
        // clearances), by the calculation chosen (2026-11-01): every case
        // solved anew when either is taken.
        // On the scope's sections, with every wire that can be paired with
        // one of theirs.
        let reads = if self.settings.nearby {
            Reads::Within(self.settings.max_distance)
        } else {
            Reads::Structures
        };
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let (scope, ticked, calculation) = (self.scope.clone(), self.local, self.calculation);
        let library = model.library.clone();
        let cases: Vec<crate::off_thread::Shared<crate::model::Solved>> = (self.cases.iter())
            .filter_map(|k| model.cases.get(*k))
            .cloned()
            .collect();
        let mut settings = self.settings.clone();
        settings.circuits = self.circuits.clone();
        let kind = self.kind;
        let unequal = ohl_clearance::unequal_wind::UnequalWindSettings {
            pairs: settings.clone(),
            low_share: self.low_share,
        };
        let wind_step = self.wind_step;
        // How far it is: the levels the line is solved at (each wind on
        // both sides, still air once), then the pairs.
        let progress = (kind == Kind::UnequalWind).then(|| {
            let levels = cases
                .first()
                .and_then(|c| {
                    ohl_clearance::unequal_wind::levels(
                        c.case.wind_pressure.si(),
                        wind_step,
                        self.low_share,
                    )
                    .ok()
                })
                .map_or(0, |p| p.iter().map(|x| if *x > 0.0 { 2 } else { 1 }).sum());
            Arc::new(UnequalProgress {
                levels,
                ..Default::default()
            })
        });
        self.progress = progress.clone();
        // On a network's working set (phase 10): the plugin's reach (its
        // manifest's `[reach]`; none: the most conservative default) not
        // pulled in here — said, never passing on that account.
        let replica_note: Vec<String> = if model.network_replica() {
            let declared = ohl_plugins::Manifest::load(&check.dir)
                .ok()
                .and_then(|m| m.check_reach(kind.check_id()));
            let reach = ohl_scope::reach_of(&ohl_scope::CheckKind::Plugin { declared });
            // An offline working set's file (2026-11-23): its export's
            // neighbours named, not handed to the plugin.
            crate::offline_neighbours::plugin_notes(model, kind.check_id(), &reach).unwrap_or_else(
                || {
                    ohl_scope::reach::replica_note(
                        &format!("the plugin's check {}", kind.check_id()),
                        &reach,
                    )
                    .into_iter()
                    .collect()
                },
            )
        } else {
            Vec::new()
        };
        let cancel = self.job.cancel_token();
        let asked = self.asked(model);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let started = std::time::Instant::now();
            let on = RunOn::of(&copy, &scope, reads);
            let local = crate::local_solve::prepare(on.line(&copy.line), ticked, LOCAL.0);
            drop(copy);
            let line = ohl_clearance::calculation::line_for(local.line(), calculation).into_owned();
            let own = calculation.is_none() && !local.applied();
            let cases: Vec<(crate::model::Solved, bool)> = (cases.iter())
                .map(|c| {
                    (
                        crate::model::Solved::clone(c),
                        own && on.solved(c).is_some(),
                    )
                })
                .collect();
            let mut notes = on.notes();
            notes.extend(local.with_reference());
            let sections = on.looks_at(local.line());
            notes.extend(ohl_clearance::solve_notes::of(
                local.line(),
                Some(&library),
                [],
                ohl_clearance::solve_notes::Check {
                    sections: sections.as_ref(),
                    ..ohl_clearance::solve_notes::Check::own(
                        ohl_clearance::solve_notes::Own::ConductorDistance,
                    )
                },
            ));
            notes.extend(replica_note);
            let mut outside = None;
            let mut rows = Vec::new();
            let ends = SpanEnds::of(&line);
            if kind == Kind::UnequalWind
                && let Some((solved, _)) = cases.first()
            {
                let case = &solved.case;
                let (levels, n) = ohl_clearance::unequal_wind::solve_levels(
                    &line,
                    &library,
                    case,
                    wind_step,
                    unequal.low_share,
                    |c| {
                        let s = crate::model::Solved::new_memo(&line, &library, c.clone());
                        let s = on.exact_only(s);
                        if let Some(p) = &progress {
                            p.solved.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        }
                        (s.shapes, s.failed)
                    },
                )?;
                if let Some(p) = &progress {
                    *p.pairs_from.lock().expect("not poisoned") = Some(std::time::Instant::now());
                }
                notes.extend(n.into_iter().map(|n| format!("\"{}\" {n}", case.name)));
                outside = levels
                    .iter()
                    .find_map(|l| on.outside(l.conductors.iter().map(|c| &c.wire)));
                // Exit clause: the pairs of a 25 km line at about 20
                // levels in seconds.
                let budget = ohl_core::budget::Budget::new()
                    .time_limit(std::time::Duration::from_secs(600))
                    .cancel_token(cancel.clone());
                let pairs = ohl_io::checks::unequal_wind(
                    &host,
                    &check,
                    &params.values_text,
                    &choices,
                    &unequal,
                    &levels,
                    &budget,
                    progress.as_ref().map(|p| &p.pairs),
                )
                .map_err(|e| format!("{}: {e}", check.plugin))?;
                let cs = levels
                    .first()
                    .map(|l| &l.conductors[..])
                    .unwrap_or_default();
                for p in pairs {
                    let (a, b) = (&cs[p.a], &cs[p.b]);
                    // The plugin's numbers after z: C used, C from its
                    // table.
                    let (c, c_table) = plugin_c(&p.values, 0);
                    rows.push(Row {
                        case: case.name.clone(),
                        span: [
                            (a.wire.section.clone(), a.wire.span),
                            (b.wire.section.clone(), b.wire.span),
                        ],
                        structures: [
                            ends.of_span(&a.wire.section, a.wire.span),
                            ends.of_span(&b.wire.section, b.wire.span),
                        ],
                        what: [what(a), what(b)],
                        same_system: p.same_system,
                        same_span: p.same_span,
                        kv: p.kv,
                        distance: p.distance,
                        required: p.required,
                        length_below: 0.0,
                        at: p.at,
                        along: p.along,
                        at_clamp: false,
                        sag: [0.0; 2],
                        lk: [0.0; 2],
                        beta: {
                            let d = (0..3)
                                .map(|k| (p.at[0][k] - p.at[1][k]).powi(2))
                                .sum::<f64>()
                                .sqrt();
                            let dz = (p.at[0][2] - p.at[1][2]).abs();
                            if d > 0.0 {
                                (dz / d).clamp(0.0, 1.0).acos().to_degrees()
                            } else {
                                0.0
                            }
                        },
                        k: [f64::NAN; 2],
                        c: c.unwrap_or(p.required),
                        c_table,
                        altitude: p.altitude,
                        rule: p.rule.clone(),
                        pressure: Some(p.pressure),
                        side: Some(p.side.as_str().to_owned()),
                        // The wires the distance was measured between
                        // (a bundle's subconductor), each at its wind.
                        wires: p.wires.to_vec(),
                    });
                }
            }
            for (solved, ready) in cases.into_iter().filter(|_| kind == Kind::Span) {
                let solved = if ready {
                    solved
                } else {
                    crate::model::Solved::as_shown(&line, &library, solved.case.clone())
                };
                let solved = on.exact_only(solved);
                let name = solved.case.name.clone();
                notes.extend(
                    solved
                        .failed
                        .iter()
                        .map(|f| format!("\"{name}\": not solved: {f}")),
                );
                ohl_clearance::solve_notes::add(
                    &mut notes,
                    ohl_clearance::solve_notes::of_states([(name.as_str(), &solved.shapes[..])]),
                );
                let cs = conductors(&line, &solved.shapes, &library);
                outside = outside.or_else(|| on.outside(cs.iter().map(|c| &c.wire)));
                // Exit clause: about a second for a 25 km line.
                let budget = ohl_core::budget::Budget::new()
                    .time_limit(std::time::Duration::from_secs(300))
                    .cancel_token(cancel.clone());
                let pairs = ohl_io::checks::phase_distance(
                    &host,
                    &check,
                    &params.values_text,
                    &choices,
                    &settings,
                    &cs,
                    &budget,
                )
                .map_err(|e| format!("{}: {e}", check.plugin))?;
                let length = |c: &Conductor| {
                    c.wire
                        .points
                        .windows(2)
                        .map(|w| {
                            (0..3)
                                .map(|i| (w[1][i] - w[0][i]).powi(2))
                                .sum::<f64>()
                                .sqrt()
                        })
                        .sum::<f64>()
                };
                for p in pairs {
                    let (a, b) = (&cs[p.a], &cs[p.b]);
                    let w = &p.worst;
                    let near = |c: &Conductor, s: f64| s < NEAR_CLAMP || length(c) - s < NEAR_CLAMP;
                    // The plugin's numbers: k of each, C used, C from
                    // its table.
                    let v = |i: usize| w.values.get(i).copied().unwrap_or(f64::NAN);
                    let (c, c_table) = plugin_c(&w.values, 2);
                    // The wires measured, for the pairs a saved report
                    // keeps (2026-12-11): drawn as computed when clicked.
                    let wires = if w.distance - w.required < KEPT_WITHIN {
                        vec![measured_wire(a, w.at[0]), measured_wire(b, w.at[1])]
                    } else {
                        Vec::new()
                    };
                    rows.push(Row {
                        case: name.clone(),
                        span: [
                            (a.wire.section.clone(), a.wire.span),
                            (b.wire.section.clone(), b.wire.span),
                        ],
                        structures: [
                            ends.of_span(&a.wire.section, a.wire.span),
                            ends.of_span(&b.wire.section, b.wire.span),
                        ],
                        what: [what(a), what(b)],
                        same_system: p.same_system,
                        same_span: p.same_span,
                        kv: p.kv,
                        distance: w.distance,
                        required: w.required,
                        length_below: p.length_below,
                        at: w.at,
                        along: w.along,
                        at_clamp: near(a, w.along[0]) || near(b, w.along[1]),
                        sag: w.sag,
                        lk: w.lk,
                        beta: w.beta,
                        k: [v(0), v(1)],
                        c: c.unwrap_or(f64::NAN),
                        c_table,
                        altitude: p.altitude,
                        rule: p.rule.clone(),
                        pressure: None,
                        side: None,
                        wires,
                    });
                }
            }
            // The pairs with a span of the scope only.
            rows.retain(|r| r.span.iter().any(|(s, _)| on.checks(s)));
            notes.extend(outside);
            rows.sort_by(|a, b| a.margin().total_cmp(&b.margin()));
            params.diagram_name = diagram_name.clone();
            local.finish(LOCAL.1, started.elapsed());
            Ok(Report {
                code: params.plugin.clone(),
                diagram: diagram_name,
                notes,
                pairs: rows.len(),
                rows,
                params,
                state,
            })
        });
    }

    /// Shows saved report `r`: its parameters set (its values used until
    /// another file is chosen), its results shown; Check runs it again.
    pub fn load(&mut self, r: &CheckReport, model: &Model) -> Result<(), String> {
        if r.check != self.kind.check_id() {
            return Err(format!("{} is not a {} report", r.id, self.kind.title()));
        }
        let params: Params = serde_json::from_value(r.parameters.clone())
            .map_err(|e| format!("report {}: parameters: {e}", r.id))?;
        let saved: Saved = serde_json::from_value(r.results.clone())
            .map_err(|e| format!("report {}: results: {e}", r.id))?;
        let mut notes = saved.notes.clone();
        self.cases.clear();
        for c in &params.cases {
            match model.cases.iter().position(|m| m.case.name == c.name) {
                Some(k) => {
                    let m = &model.cases[k].case;
                    if (m.temperature.celsius() - c.temperature_c).abs() > 1e-9
                        || (m.wind_pressure.si() - c.wind_pressure_pa).abs() > 1e-9
                        || (m.ice_thickness.si() - c.ice_thickness_m).abs() > 1e-12
                    {
                        notes.push(format!(
                            "weather case \"{}\" has other values now than in the report",
                            c.name
                        ));
                    }
                    self.cases.insert(k);
                }
                None => notes.push(format!(
                    "weather case \"{}\" of the report is not in the model",
                    c.name
                )),
            }
        }
        self.choices = if params.choices.is_empty() {
            vec![params.diagram as u32]
        } else {
            params.choices.clone()
        };
        if let Some(step) = params.wind_step_pa {
            self.wind_step = step;
        }
        if let Some(share) = params.low_share {
            self.low_share = share;
        }
        self.calculation = params.calculation;
        self.settings.spacing = params.spacing;
        self.settings.nearby = params.nearby;
        self.settings.max_distance = params.max_distance;
        self.circuits = params.circuits.clone().map(|c| c.into_iter().collect());
        self.scope.circuits = params.circuits.clone();
        self.values = Some((params.values_file.clone(), params.values_text.clone()));
        self.save_name = r.id.clone();
        self.picked = None;
        self.comparison = None;
        self.ask = None;
        self.compared = true;
        // Its line's state is compared by itself ([`Self::since`]); from
        // now on it is followed as a run is, the window as well.
        let asked = self.asked(model);
        self.job.stamp.set(model.revision(), asked);
        self.all_sent = None;
        // A report saved before 2026-12-01 kept no structures: those of
        // its spans in the line now.
        let mut rows = saved.rows.clone();
        for row in rows.iter_mut().filter(|r| no_structures(&r.structures)) {
            row.structures = [0, 1].map(|k| {
                let (section, span) = &row.span[k];
                model.line.span_structures(section, *span)
            });
        }
        self.job.result = Some(Ok(Report {
            code: saved.code.clone(),
            diagram: params.diagram_name.clone(),
            notes,
            rows,
            pairs: saved.pairs,
            params,
            state: Some(r.state.clone()),
        }));
        // Shown on its Results tab (as a run that came), its line's
        // state since computed anew (another report may have been shown).
        self.job.generation += 1;
        self.since = None;
        self.save_error = None;
        self.loaded = Some(r.clone());
        self.open = true;
        Ok(())
    }

    /// The last run as a report named `name` (status draft; a report it
    /// replaces keeps its note).
    fn to_check_report(&self, model: &Model, name: &str) -> Result<CheckReport, String> {
        let Some(Ok(r)) = &self.job.result else {
            return Err("run the check first".into());
        };
        let editing = model
            .editing
            .as_ref()
            .map_err(|e| format!("read-only: {e}"))?;
        let state = r
            .state
            .clone()
            .ok_or("the run was not made on a project: open the project and run it again")?;
        let (below, length) = r.below();
        let saved = Saved {
            pairs: r.pairs,
            below,
            length_below_m: length,
            code: r.code.clone(),
            notes: r.notes.clone(),
            rows: r
                .rows
                .iter()
                .filter(|x| x.margin() < KEPT_WITHIN)
                .cloned()
                .collect(),
        };
        let note = editing
            .session
            .report(name)
            .map(|o| o.note)
            .unwrap_or_default();
        Ok(CheckReport {
            format: reports::REPORT_FILE_FORMAT.into(),
            version: reports::REPORT_FILE_VERSION,
            id: name.to_owned(),
            check: self.kind.check_id().into(),
            title: self
                .check()
                .map_or(self.kind.title().to_owned(), |c| c.info.title.clone()),
            time: editing.session.now().map_err(|e| e.to_string())?,
            user: editing.user.clone(),
            app: format!("OHL-Design {}", env!("CARGO_PKG_VERSION")),
            plugin: self.check().ok().map(|c| c.plugin.clone()),
            status: ReportStatus::Draft,
            note,
            state,
            summary: if self.kind == Kind::UnequalWind {
                format!("{} pairs, {below} below z (unequal wind)", r.pairs)
            } else {
                format!(
                    "{} pairs, {below} below z ({length:.0} m of conductor)",
                    r.pairs
                )
            } + &crate::run_on::after_summary(&r.notes),
            parameters: serde_json::to_value(&r.params).map_err(|e| e.to_string())?,
            results: serde_json::to_value(&saved).map_err(|e| e.to_string())?,
        })
    }

    /// Saves the last run as report `name` (asked first when one of that
    /// name exists and is not the one run again).
    fn save(
        &mut self,
        model: &Model,
        name: &str,
        confirmed: bool,
    ) -> Option<(String, ohl_session::Command)> {
        let name = name.trim();
        if name.is_empty() {
            self.ask = None;
            self.save_error = Some("give the report a name".into());
            return None;
        }
        let exists = model
            .editing
            .as_ref()
            .ok()
            .is_some_and(|e| e.session.report(name).is_some());
        if exists && !confirmed {
            self.ask = Some(Ask::Overwrite(name.to_owned()));
            return None;
        }
        match self.to_check_report(model, name) {
            Ok(r) => {
                self.ask = None;
                self.comparison = None;
                let what = format!("saved check report {name}");
                let command = r.put();
                // The run shown is the saved report now.
                if let Some(Ok(rep)) = &mut self.job.result {
                    rep.rows.retain(|x| x.margin() < KEPT_WITHIN);
                }
                self.loaded = Some(r);
                Some((what, command))
            }
            Err(e) => {
                self.ask = None;
                self.save_error = Some(e);
                None
            }
        }
    }

    /// The page (a dock page: floating first, it may be docked). Run in
    /// the footer at the bottom left, always visible (decided 2026-10-21);
    /// the rest scrolls above it.
    pub fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Out {
        let page = self.kind.page();
        self.job.poll();
        self.ensure_plugin(model);
        // A run again of a saved report: compared with it, then asked.
        if !self.compared
            && !self.job.running()
            && let (Some(Ok(new)), Some(old)) = (&self.job.result, &self.loaded)
        {
            self.compared = true;
            if let Ok(saved) = serde_json::from_value::<Saved>(old.results.clone()) {
                self.comparison = Some(Comparison::of(&new.rows, &saved.rows));
                self.ask = Some(Ask::Replace);
            }
        }
        let why = self.why_not_run(model);
        let findings = match &self.job.result {
            Some(Ok(r)) => Some(r.below().0),
            _ => None,
        };
        let mut out = Out::default();
        // Without its plugin: said once, at the top (and why Run is grey).
        if let Err(e) = self.check() {
            crate::menu::error_label(ui, e);
        }
        if let Some(what) = self.out_of_date(model)
            && crate::revision::banner(ui, &what, !self.job.running() && why.is_none())
        {
            self.start(model, ui.ctx());
        }
        // Two tabs (decided 2026-10-27): the setup scrolls, the results
        // fill theirs; Run in the footer, always visible.
        let tab = check_ui::tabs(
            ui,
            page,
            findings,
            self.job.generation,
            why.is_some() && !self.job.running(),
        );
        match tab {
            check_ui::Tab::Setup => {
                out = help::body(ui, page, |ui| self.body_ui(ui, model));
            }
            check_ui::Tab::Results => {
                check_ui::results_area(ui, page, |ui| {
                    out.guide = help::heading(ui, "Results", self.kind.guide_sections()[4]);
                    // The saved report shown, the questions, saving the
                    // run (Save in Performed checks).
                    self.library_ui(ui, model, &mut out);
                    self.results_ui(ui, &mut out);
                });
            }
        }
        // The line (with some routes worked on: the scope's sections and
        // those they can be paired with) solved in each case ticked; the
        // pairs of the scope's sections measured.
        let scope_words = check_ui::run_words(ui.ctx(), page, model, &self.scope, false, true);
        let plan = check_ui::scope_plan(model, &self.scope, self.cases.len());
        help::footer(ui, page, |ui| {
            // Under unequal wind: its two steps counted, Stop beside them.
            if let (Some(elapsed), Some(p)) = (self.job.elapsed(), &self.progress) {
                let f = check_ui::RunFooter {
                    running: Some(p.shown(elapsed)),
                    scope: Some(scope_words.clone()),
                    ..Default::default()
                };
                if check_ui::run_footer(ui, f, |_| {}) == check_ui::Action::Stop {
                    self.job.stop();
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
            let local = &mut self.local;
            if check_ui::job_footer(
                ui,
                &mut self.job,
                why.clone(),
                "Compute the distances between the conductors with the plugin's values",
                Some(scope_words),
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
            ) {
                self.start(model, ui.ctx());
            }
        });
        out
    }

    /// Why the check cannot run, if it cannot ("Before Run: …").
    pub fn why_not_run(&self, model: &Model) -> Option<String> {
        if let Err(e) = self.check() {
            return Some(format!("the check plugin: {e}"));
        }
        if !self.cases.iter().any(|&k| k < model.cases.len()) {
            return Some("tick a weather case (2 Scope)".into());
        }
        if self.circuits.as_ref().is_some_and(|c| c.is_empty()) {
            return Some("tick a circuit (2 Scope)".into());
        }
        if let Some(w) = self.scope.why_not_on(model) {
            return Some(w);
        }
        None
    }

    /// The setup as kept in the project (decided 2026-10-27): the cases
    /// by name, the circuits, the stations and nearby spans, the plugin's
    /// choices, the wind step and share (JSON).
    fn stored(&self, model: &Model) -> String {
        let cases = check_ui::names_of_cases(model, &self.cases);
        serde_json::json!({
            "cases": cases,
            "circuits": self.circuits,
            "scope": self.scope,
            "spacing": self.settings.spacing,
            "nearby": self.settings.nearby,
            "max_distance": self.settings.max_distance,
            "choices": self.choices,
            "wind_step": self.wind_step,
            "low_share": self.low_share,
            "calculation": self.calculation.map(|c| c.name()),
            "local": self.local,
        })
        .to_string()
    }

    /// Takes the setup kept in the project (what is missing: as it is).
    fn take_stored(&mut self, model: &Model, text: Option<&str>) {
        let Some(v) = text.and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok()) else {
            return;
        };
        let get = |k: &str| v.get(k).cloned().unwrap_or(serde_json::Value::Null);
        if let Ok(names) = serde_json::from_value::<Vec<String>>(get("cases")) {
            let found: BTreeSet<usize> = check_ui::cases_by_name(model, &names);
            if !found.is_empty() {
                self.cases = found;
            }
        }
        if let Ok(c) = serde_json::from_value(get("circuits")) {
            self.circuits = c;
        }
        // The scope (2026-10-28), else the circuits as kept before.
        self.scope = serde_json::from_value(get("scope")).unwrap_or_else(|_| check_ui::Scope {
            circuits: self.circuits.as_ref().map(|c| c.iter().cloned().collect()),
            ..Default::default()
        });
        if let Some(x) = get("spacing").as_f64() {
            self.settings.spacing = x;
        }
        if let Some(x) = get("nearby").as_bool() {
            self.settings.nearby = x;
        }
        if let Some(x) = get("max_distance").as_f64() {
            self.settings.max_distance = x;
        }
        if let Ok(c) = serde_json::from_value(get("choices")) {
            self.choices = c;
        }
        if let Some(x) = get("wind_step").as_f64() {
            self.wind_step = x;
        }
        if let Some(x) = get("low_share").as_f64() {
            self.low_share = x;
        }
        self.calculation = get("calculation")
            .as_str()
            .and_then(ohl_line::condition::Calculation::parse);
        // Use local conditions (2026-11-03; the old "overrides" ignored).
        self.local = get("local").as_bool().unwrap_or(false);
    }

    /// Reads the setup from the project when not read yet for the line
    /// worked on, and writes it into it when it changed (project setting
    /// `app.phase_distance.<line>`, `app.unequal_wind.<line>`).
    pub fn keep(&mut self, model: &mut Model, ctx: &egui::Context) {
        let setting = match self.kind {
            Kind::Span => SETTING,
            Kind::UnequalWind => UNEQUAL_WIND_SETTING,
        };
        check_ui::keep(
            self,
            |w| &mut w.kept,
            (setting, "distance between conductors settings"),
            model,
            ctx,
            Self::stored,
            Self::take_stored,
        );
    }

    /// The check plugin's own page on this check (2026-11-12): *the
    /// plugin's rule (its name) ↗*, when the plugin declares one
    /// ([`crate::plugin_help`]), beside OpenOHL's *how it is measured ↗*.
    fn plugin_guide(&self, ui: &mut egui::Ui) {
        if let Ok(c) = self.check() {
            let topic = ohl_plugins::HelpTopic::Check(&c.info.id);
            crate::plugin_help::button_labelled(
                ui,
                &c.dir,
                &c.plugin,
                topic,
                &format!("the plugin's rule ({}) ↗", c.plugin),
            );
        }
    }

    /// A numbered part of the setup: its number and title, its **(?)**
    /// (`help`: the grey lines it had), OpenOHL's user guide button
    /// (`ours`: its label, the page's section) and, with `plugin`, the
    /// plugin's page beside it — each labelled as whose it is. The section
    /// to open when OpenOHL's is clicked.
    fn section(
        &self,
        ui: &mut egui::Ui,
        number: usize,
        title: &str,
        help: Option<(&str, &str)>,
        ours: (&str, &'static str),
        plugin: bool,
    ) -> Option<&'static str> {
        ui.add_space(4.0);
        let mut out = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("{number}")).weak().strong());
            ui.strong(title);
            if let Some((short, long)) = help {
                help::question_both(ui, short, long);
            }
            if ui
                .small_button(ours.0)
                .on_hover_text(
                    "OpenOHL's user guide: what OpenOHL measures and how, every setting \
                     (Help › User guide › Distance between conductors)",
                )
                .clicked()
            {
                out = Some(ours.1);
            }
            if plugin {
                self.plugin_guide(ui);
            }
        });
        out
    }

    /// The Setup tab.
    fn body_ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Out {
        let mut out = Out::default();
        let anchors = self.kind.guide_sections();
        let mut guide = self.section(
            ui,
            1,
            "What it checks",
            None,
            ("how it is measured ↗", anchors[0]),
            true,
        );
        let (short, long) = self.kind.what_help();
        help::explain(ui, short, long);
        // How it computes and with which values: folded under 1.
        egui::CollapsingHeader::new("How it is computed")
            .id_salt((self.kind.page(), "how-computed"))
            .show(ui, |ui| {
                let plugin = self.check().ok().map(|c| c.info.explanation.clone());
                explanation(ui, plugin.as_deref(), self.kind);
            });
        ui.separator();
        guide = guide.or(self.section(
            ui,
            2,
            "Scope",
            Some(SCOPE_HELP),
            ("user guide ↗", anchors[1]),
            false,
        ));
        self.scope_ui(ui, model);
        ui.separator();
        guide = guide.or(self.section(
            ui,
            3,
            "Rules",
            Some(RULES_HELP),
            ("user guide ↗", anchors[2]),
            true,
        ));
        // The values file, the insulation levels of the circuits, then the
        // plugin's values (the distances z).
        self.values_file_ui(ui);
        self.levels_ui(ui, model, &mut out);
        self.values_ui(ui, model);
        ui.separator();
        // The modelling settings, folded (check pages' guidelines).
        if let Some(Some(a)) =
            check_ui::model_section(ui, self.kind.page(), 4, |ui| self.model_ui(ui, anchors[3]))
        {
            guide = guide.or(Some(a));
        }
        out.guide = guide;
        out
    }

    /// What a run is asked, besides the model
    /// ([`crate::revision::Asked`]). The row picked and **Show all not
    /// met** are shown only.
    fn asked(&self, model: &Model) -> crate::revision::Asked {
        // The values: a saved report's text, else the file chosen (as it
        // is on disk, no byte read), else the project's (the line's
        // library files) or the plugin's own.
        let file = match (&self.values, &self.file) {
            (None, Some(f)) => Some((f, crate::revision::file_time(f))),
            _ => None,
        };
        crate::revision::Asked::nothing()
            .the(
                "the weather cases",
                &crate::revision::case_names(model, self.cases.iter().copied()),
            )
            .the("the scope", &(&self.scope, &self.circuits))
            .the("the settings", &self.settings)
            .the("the choices of the plugin", &self.choices)
            .the("the plugins", &model.check_plugins)
            .the("the calculation", &self.calculation)
            .the("the tick Use local conditions", &self.local)
            .the("the values", &(self.values.as_ref().map(|v| &v.1), file))
            .the(
                "the wind steps",
                &(self.kind == Kind::UnequalWind).then_some((self.wind_step, self.low_share)),
            )
    }

    /// What the last run was computed from that changed since, or was
    /// asked otherwise than the window is set now, in words (`None`:
    /// nothing, or no run): the line, its cases and files
    /// ([`crate::revision`]). A saved report: since it was opened (since
    /// it was saved: said beside its name).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        self.job.out_of_date(model, USES, || self.asked(model))
    }

    /// Whether the pairs drawn are of a result out of date: a run
    /// ([`Self::out_of_date`]), or a saved report whose project changed since
    /// it was saved (said beside its name).
    pub(crate) fn pairs_out_of_date(&self, model: &Model) -> bool {
        let saved = self.loaded.is_some() && self.comparison.is_none();
        self.out_of_date(model).is_some() || (saved && self.since.as_ref().is_some_and(|s| !s.2))
    }

    /// The saved report shown (its line's state now), the questions, and
    /// saving the last run.
    fn library_ui(&mut self, ui: &mut egui::Ui, model: &Model, out: &mut Out) {
        let session = model.editing.as_ref().ok().map(|e| &e.session);
        if let Some(r) = &self.loaded {
            if self
                .since
                .as_ref()
                .is_none_or(|s| s.0 != model.line_version)
            {
                let now = session.and_then(|s| s.check_state().ok());
                self.since = Some(match now {
                    Some(now) => {
                        let c = reports::changed_since(&r.state, &now);
                        (model.line_version, c.summary(), c.is_empty())
                    }
                    None => (model.line_version, "not a project".into(), false),
                });
            }
            let (_, since, same) = self.since.clone().unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Saved report \"{}\" — {} by {}, {}:",
                        r.id,
                        r.time,
                        r.user,
                        r.status.as_str()
                    ))
                    .strong(),
                );
                let t = egui::RichText::new(if same {
                    since
                } else {
                    format!("stale — {since}")
                });
                ui.label(if same {
                    t.color(crate::menu::ok_color(ui))
                } else {
                    t.color(ui.visuals().warn_fg_color)
                });
                ui.label(
                    egui::RichText::new("Run runs it again with its parameters")
                        .small()
                        .weak(),
                );
            });
        }
        match self.ask.clone() {
            Some(Ask::Replace) => {
                let (name, summary) = (
                    self.loaded.as_ref().map_or(String::new(), |r| r.id.clone()),
                    self.comparison
                        .as_ref()
                        .map_or(String::new(), Comparison::summary),
                );
                crate::menu::message(
                    ui,
                    format!("Compared with the saved report: {summary}."),
                    Some(ui.visuals().warn_fg_color),
                );
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "Replace the saved report \"{name}\" with this run?"
                    ));
                    if ui.button("Replace").clicked() {
                        out.apply = self.save(model, &name, true);
                    }
                    if ui.button("Keep the saved one").clicked() {
                        self.ask = None;
                    }
                });
            }
            Some(Ask::Overwrite(name)) => {
                ui.horizontal(|ui| {
                    crate::menu::message(
                        ui,
                        format!("A report \"{name}\" exists: replace it with this run?"),
                        Some(ui.visuals().warn_fg_color),
                    );
                    if ui.button("Replace").clicked() {
                        out.apply = self.save(model, &name, true);
                    }
                    if ui.button("Cancel").clicked() {
                        self.ask = None;
                    }
                });
            }
            None => {}
        }
        let ran = matches!(self.job.result, Some(Ok(_))) && !self.job.running();
        ui.horizontal(|ui| {
            if self.save_name.is_empty() {
                self.save_name = self
                    .check()
                    .map_or(self.kind.title().to_owned(), |c| c.info.title.clone());
            }
            ui.label("Save in the library of performed checks as");
            ui.add(egui::TextEdit::singleline(&mut self.save_name).desired_width(240.0));
            let why = match (ran, session) {
                (false, _) => Some("run the check first"),
                (_, None) => Some("open a project to keep reports"),
                _ => None,
            };
            let r = ui.add_enabled(
                why.is_none() && self.ask.is_none(),
                egui::Button::new("Save"),
            );
            let r = match why {
                Some(w) => r.on_disabled_hover_text(w),
                None => r.on_hover_text(
                    "Kept with this line's branch: its parameters, the pairs below z and \
                     within 1 m of it, the state of the line",
                ),
            };
            if r.clicked() {
                let name = self.save_name.clone();
                out.apply = self.save(model, &name, false);
            }
        });
        if let Some(e) = &self.save_error {
            crate::menu::error_label(ui, e);
        }
        if out.apply.is_some() {
            self.save_error = None;
            self.since = None;
        }
    }

    /// The values used: a saved report's, else the file chosen, else the
    /// project's copy (edited by an admin), else the plugin's: (file
    /// name, text, where from).
    fn current_values(&self, model: &Model) -> Result<(String, String, Source), String> {
        if let Some((name, text)) = &self.values {
            return Ok((name.clone(), text.clone(), Source::Report));
        }
        if let Some(file) = &self.file {
            let name = file
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            return std::fs::read_to_string(file)
                .map(|t| (name, t, Source::File))
                .map_err(|e| format!("{}: {e}", file.display()));
        }
        let check = self.check()?;
        let name = values_name(check);
        if let Some(text) = project_values(model, &name) {
            return Ok((name, text, Source::Project));
        }
        Ok((name, check.info.values.clone(), Source::Plugin))
    }

    /// As [`Self::current_values`] for showing them: the file chosen as
    /// read last ([`KeptFile`]), not read on every frame.
    fn shown_values(&mut self, model: &Model) -> Result<(String, String, Source), String> {
        if self.values.is_none()
            && let Some(file) = &self.file
        {
            let name = file
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            return self
                .file_text
                .text(file)
                .clone()
                .map(|t| (name, t, Source::File));
        }
        self.current_values(model)
    }

    /// The values as tables (read only; an admin may edit them: kept in
    /// the project).
    fn values_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        // Without the check plugin (and no file chosen) there are no values:
        // said once, at the top and in the footer.
        if self.check().is_err() && self.file.is_none() && self.values.is_none() {
            return;
        }
        let current = self.shown_values(model);
        let admin = is_admin(model);
        egui::CollapsingHeader::new("Values used")
            .id_salt("phase-distance-values")
            .default_open(true)
            .show(ui, |ui| {
                let (name, text, source) = match current {
                    Ok(c) => c,
                    Err(e) => {
                        crate::menu::error_label(ui, e);
                        return;
                    }
                };
                let editing = self.editing.is_some();
                let shown: std::borrow::Cow<'_, str> = match &self.editing {
                    Some(e) => e.clone().into(),
                    None => text.as_str().into(),
                };
                let tables = match self.tables_of(&shown) {
                    Ok(t) => t,
                    Err(e) => {
                        crate::menu::error_label(ui, format!("{name}: {e}"));
                        return;
                    }
                };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{name}, {}",
                            match source {
                                Source::Report => "as saved in the report",
                                Source::Project => "the project's copy (edited by an admin)",
                                Source::File => "the file chosen",
                                Source::Plugin => "the plugin's",
                            }
                        ))
                        .small(),
                    );
                    if !editing {
                        let b = ui.add_enabled(admin, egui::Button::new("Edit values"));
                        let b = if admin {
                            b.on_hover_text(
                                "Change the values; saved as the project's copy, used by every \
                                 run on this project",
                            )
                        } else {
                            b.on_disabled_hover_text(
                                "Locked: only an admin of the project may edit them",
                            )
                        };
                        if b.clicked() {
                            self.editing = Some(text.clone());
                            self.values_error = None;
                        }
                        if admin
                            && source == Source::Project
                            && ui
                                .button("Back to the plugin's")
                                .on_hover_text(
                                    "Remove the project's copy: the plugin's values again",
                                )
                                .clicked()
                        {
                            self.pending_values = Some((name.clone(), None));
                        }
                    }
                });
                if editing {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Editing the values (admin):")
                                .color(ui.visuals().warn_fg_color),
                        );
                        if ui.button("Save in the project").clicked() {
                            let edited = self.editing.clone().unwrap_or_default();
                            self.pending_values = Some((name.clone(), Some(edited)));
                        }
                        if ui.button("Cancel").clicked() {
                            self.editing = None;
                            self.cell = None;
                            self.values_error = None;
                        }
                    });
                }
                let mut cell = self.cell.take();
                let changed = value_tables_ui(ui, &tables, editing, &mut cell);
                self.cell = cell;
                if let Some((c, value)) = changed {
                    match self.edit_cell(&shown, c, &value) {
                        Ok(new) => {
                            self.editing = Some(new);
                            self.values_error = None;
                        }
                        Err(e) => self.values_error = Some(e),
                    }
                }
                if let Some(e) = &self.values_error {
                    crate::menu::error_label(ui, e);
                }
            });
    }

    /// *2 Scope*: the weather cases (Distance between conductors: several,
    /// each checked on its own, the shared tick menu's title; Under unequal
    /// wind: one, the shared case combo), the circuits and routes. Wrapped:
    /// nothing scrolls sideways.
    fn scope_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let names: Vec<String> = model.cases.iter().map(|c| c.case.name.clone()).collect();
        if self.kind == Kind::UnequalWind {
            // One case: the combo the other single-case windows use, each
            // case with its wind.
            let with_wind: Vec<String> = model
                .cases
                .iter()
                .map(|c| format!("{} ({:.0} Pa)", c.case.name, c.case.wind_pressure.si()))
                .collect();
            let mut k = self
                .cases
                .first()
                .copied()
                .unwrap_or(0)
                .min(names.len().saturating_sub(1));
            check_ui::ScopePicker::new(self.kind.page(), &model.line)
                .cases(check_ui::Cases::One(&with_wind, &mut k))
                .ui(ui);
            if !names.is_empty() && self.cases.first() != Some(&k) {
                self.cases = BTreeSet::from([k]);
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                // Several cases, each checked on its own: the tick menu
                // (titled as the shared one), with the case groups.
                let n = self.cases.iter().filter(|&&k| k < names.len()).count();
                let title = format!("Weather cases: {n} of {}", names.len());
                crate::menu::options_menu(ui, &title, |ui| {
                    let mut ticked: Vec<usize> = self.cases.iter().copied().collect();
                    let groups = crate::case_groups::groups(model);
                    if crate::case_groups::pick_indices(ui, model, &groups, &mut ticked) {
                        self.cases = ticked.into_iter().collect();
                    }
                    help::list(
                        ui,
                        "phase-distance-list-2",
                        420.0,
                        egui::ScrollArea::vertical(),
                        |ui| {
                            for (k, n) in names.iter().enumerate() {
                                let mut on = self.cases.contains(&k);
                                if ui.checkbox(&mut on, n).changed() {
                                    if on {
                                        self.cases.insert(k);
                                    } else {
                                        self.cases.remove(&k);
                                    }
                                }
                            }
                        },
                    );
                });
                help::question(
                    ui,
                    "Each case ticked is checked on its own: both conductors of a pair from the \
                     same case, one row per pair and case. More cases: more rows, one solve and \
                     one measuring of the line each. None chosen yet: the still-air cases at \
                     10 °C.",
                );
            });
        }
        // The circuits and routes (decided 2026-10-28: the scope of every
        // check window, the shared picker).
        // How the wires are solved (decided 2026-11-01).
        ui.horizontal(|ui| {
            ui.label("Wires by").on_hover_text(
                "How every wire is solved for this check: each section's own calculation, or \
                 one condition and method for all (e.g. the final sag after creep): the sags \
                 and swings measured change with it. Finite elements take longer than the \
                 ruling span.",
            );
            crate::rule_table::calculation_combo(
                ui,
                "phase-distance-calculation",
                &mut self.calculation,
            );
        });
        if check_ui::ScopePicker::new(self.kind.page(), &model.line)
            .route_of(model, check_ui::Others::Ticked)
            .wires(&mut self.scope, false)
            .ui(ui)
        {
            self.circuits = self
                .scope
                .circuits
                .as_ref()
                .map(|c| c.iter().cloned().collect());
        }
    }

    /// The values file (in *3 Rules*, before the values used): another
    /// file instead of the project's copy or the plugin's, and the
    /// plugin's own choices.
    fn values_file_ui(&mut self, ui: &mut egui::Ui) {
        let choices = self
            .check()
            .map(|c| c.info.choices.clone())
            .unwrap_or_default();
        let ext = self
            .check()
            .map_or(PHASE_DISTANCE_FILE_EXTENSION.to_owned(), |c| {
                c.info.values_extension.clone()
            });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Choose a values file…")
                .on_hover_text("Another values file instead of the values used")
                .clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("Values", &[&ext])
                    .pick_file()
            {
                self.file = Some(p);
                self.values = None;
            }
            if self.file.is_some()
                && ui
                    .small_button("Forget the file")
                    .on_hover_text("The project's copy, else the plugin's values")
                    .clicked()
            {
                self.file = None;
            }
            self.choices.resize(choices.len(), 0);
            for (k, c) in choices.iter().enumerate() {
                ui.label(&c.title).on_hover_text(&c.help);
                let shown = c
                    .options
                    .get(self.choices[k] as usize)
                    .cloned()
                    .unwrap_or_else(|| "—".into());
                egui::ComboBox::from_id_salt(("phase-distance-choice", k))
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (i, o) in c.options.iter().enumerate() {
                            ui.selectable_value(&mut self.choices[k], i as u32, o);
                        }
                    });
            }
        });
    }

    /// *4 Model*: how the wires are solved and measured — the wind steps
    /// and the other conductor's share (under unequal wind), the stations
    /// along a span, the nearby spans; a labelled row each (its unit in
    /// the label), what it changes in its hover and its (?) (the grey
    /// lines it had, 2026-11-12). The section of the user guide to open
    /// when its *user guide ↗* (`anchor`) is clicked.
    fn model_ui(&mut self, ui: &mut egui::Ui, anchor: &'static str) -> Option<&'static str> {
        let mut out = None;
        if ui
            .small_button("user guide ↗")
            .on_hover_text("OpenOHL's user guide: the Model settings, their defaults and time")
            .clicked()
        {
            out = Some(anchor);
        }
        let row = |ui: &mut egui::Ui, label: &str, hover: &str, long: &str| {
            ui.horizontal(|ui| {
                ui.label(label).on_hover_text(hover);
                help::question(ui, long);
            });
        };
        egui::Grid::new((self.kind.page(), "model"))
            .num_columns(2)
            .spacing(help::GRID_SPACING)
            .show(ui, |ui| {
                if self.kind == Kind::UnequalWind {
                    row(
                        ui,
                        "Wind step [Pa]",
                        "The wind on one conductor from none to the case's, in these steps",
                        "The line is solved at each step from no wind to the weather case's \
                         (always included), and at the share of each step. Smaller: more levels, \
                         a closest approach between two steps less likely missed, a longer run — \
                         each level is a solve of the line, and the combinations measured grow \
                         with the square of the levels. Between two steps nothing is measured: \
                         not on the safe side.",
                    );
                    crate::style::field(
                        ui,
                        egui::DragValue::new(&mut self.wind_step)
                            .range(1.0..=1000.0)
                            .speed(1.0),
                    )
                    .on_hover_text("50 Pa by default");
                    ui.end_row();
                    row(
                        ui,
                        "Other conductor's wind from [%]",
                        "The other conductor at this share of the first's wind, up to the same",
                        "One conductor at a wind p, the other at every level from this share of \
                         p up to p, both ways round. Lower: more unequal swings, closer \
                         approaches found, a little longer run. 60 % by default; a design code \
                         may set it (its plugin's page says).",
                    );
                    let mut share = self.low_share * 100.0;
                    if ui
                        .add(
                            egui::DragValue::new(&mut share)
                                .range(0.0..=100.0)
                                .speed(1.0),
                        )
                        .on_hover_text("60 % by default")
                        .changed()
                    {
                        self.low_share = share / 100.0;
                    }
                    ui.end_row();
                } else {
                    // Under unequal wind the closest approach is exact: no
                    // stations.
                    row(
                        ui,
                        "Stations every [m]",
                        "Where along each conductor the distance is measured",
                        "The distance to the other conductor is measured at stations this far \
                         apart along each conductor (the other's closest point searched \
                         continuously). Smaller: the closest point found more exactly, more \
                         measurements — half the spacing, about twice the time. Between two \
                         stations nothing is measured: not on the safe side (a closer approach \
                         there can be missed; a smaller spacing finds it). 0.1 m by default.",
                    );
                    crate::style::field(
                        ui,
                        egui::DragValue::new(&mut self.settings.spacing)
                            .range(0.1..=50.0)
                            .speed(0.1),
                    )
                    .on_hover_text("0.1 m by default");
                    ui.end_row();
                }
                row(
                    ui,
                    "Nearby spans, within [m]",
                    "Also conductors not between the same two structures",
                    "Ticked: also pairs of conductors not between the same two structures \
                     (another line's span, the next span), measured where closer than this \
                     distance (20 m by default). Keep it above the largest z of the values used. \
                     Unticked, those pairs are not checked. More pairs: a longer run.",
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.settings.nearby, "")
                        .on_hover_text("Off by default: only the pairs of the same span");
                    ui.add_enabled(
                        self.settings.nearby,
                        egui::DragValue::new(&mut self.settings.max_distance)
                            .range(1.0..=200.0)
                            .speed(0.5),
                    );
                });
                ui.end_row();
            });
        // Always visible (check pages' guidelines §6).
        ui.colored_label(
            ui.visuals().error_fg_color,
            egui::RichText::new(match self.kind {
                Kind::Span => {
                    "NOT ON THE SAFE SIDE (a simplification): nothing is measured between two \
                     stations; the smaller the spacing, the smaller what may be missed."
                }
                Kind::UnequalWind => {
                    "NOT ON THE SAFE SIDE (a simplification): nothing is measured between two \
                     wind steps; the smaller the step, the smaller what may be missed."
                }
            })
            .small(),
        );
        if !self.settings.nearby {
            ui.colored_label(
                ui.visuals().error_fg_color,
                egui::RichText::new(
                    "NOT CHECKED: pairs not between the same two structures (Nearby spans off).",
                )
                .small(),
            );
        }
        out
    }

    /// The circuits ticked with their voltage and the plugin's circuit
    /// column (the insulation level), set here (on all the circuit's
    /// sections: the Electrical circuits table's column).
    fn levels_ui(&mut self, ui: &mut egui::Ui, model: &Model, out: &mut Out) {
        let editable = model.can_edit().is_ok();
        let Ok(check) = self.check() else {
            return;
        };
        let (Some(key), default) = level_column(model, check) else {
            return;
        };
        let column = model.plugin_columns.iter().find(|c| c.key == key).cloned();
        let title = column.as_ref().map_or(key.clone(), |c| c.title.clone());
        egui::CollapsingHeader::new(format!("Circuits checked and their {title}"))
            .id_salt("phase-distance-levels")
            .default_open(true)
            .show(ui, |ui| {
                // Its grey line in a (?) (2026-11-12).
                if let Some(c) = &column {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{title}: set per circuit, all its sections"
                            ))
                            .small(),
                        );
                        help::question(
                            ui,
                            &format!(
                                "{} The same as the Electrical circuits table's column ({}).",
                                c.help, c.plugin
                            ),
                        );
                    });
                }
                let options: Vec<String> =
                    column.as_ref().map_or_else(Vec::new, |c| c.values.clone());
                let line = &model.line;
                let ticked = |n: &String| self.circuits.as_ref().is_none_or(|s| s.contains(n));
                help::list(
                    ui,
                    "phase-distance-list-4",
                    220.0,
                    egui::ScrollArea::vertical().id_salt("phase-distance-levels-rows"),
                    |ui| {
                        egui::Grid::new("phase-distance-levels-grid")
                            .striped(true)
                            .spacing(help::GRID_SPACING)
                            .show(ui, |ui| {
                                for h in ["circuit", "kV", title.as_str()] {
                                    ui.label(egui::RichText::new(h).small().strong());
                                }
                                ui.end_row();
                                for name in circuit_names(model).iter().filter(|n| ticked(n)) {
                                    let sections: Vec<&ohl_line::Section> = line
                                        .sections
                                        .iter()
                                        .filter(|s| &s.circuit_name == name)
                                        .collect();
                                    let kv = sections
                                        .iter()
                                        .filter_map(|s| s.system.as_deref())
                                        .filter_map(|id| line.systems.iter().find(|x| x.id == id))
                                        .map(|x| x.voltage_kv)
                                        .fold(None, |m: Option<f64>, v| {
                                            Some(m.map_or(v, |m| m.max(v)))
                                        });
                                    ui.label(if name.is_empty() {
                                        "(no circuit name)"
                                    } else {
                                        name.as_str()
                                    });
                                    let Some(kv) = kv else {
                                        ui.label("—");
                                        ui.label(
                                            egui::RichText::new("earthed (by the phase's)")
                                                .small()
                                                .weak(),
                                        );
                                        ui.end_row();
                                        continue;
                                    };
                                    ui.label(format!("{kv:.0}"));
                                    let mut set: Vec<&str> = sections
                                        .iter()
                                        .map(|s| s.fields.get(&key).map_or("", String::as_str))
                                        .collect();
                                    set.sort_unstable();
                                    set.dedup();
                                    let shown = match set.as_slice() {
                                        [""] => format!("{default} (not set)"),
                                        [one] => (*one).to_owned(),
                                        _ => "mixed".to_owned(),
                                    };
                                    let mut chosen: Option<String> = None;
                                    ui.add_enabled_ui(editable, |ui| {
                                        egui::ComboBox::from_id_salt((
                                            "phase-distance-level",
                                            name,
                                        ))
                                        .selected_text(shown)
                                        .width(120.0)
                                        .show_ui(
                                            ui,
                                            |ui| {
                                                for v in &options {
                                                    if ui
                                                        .selectable_label(set == [v.as_str()], v)
                                                        .clicked()
                                                    {
                                                        chosen = Some(v.clone());
                                                    }
                                                }
                                            },
                                        );
                                    });
                                    if let Some(v) = chosen
                                        && set != [v.as_str()]
                                    {
                                        let commands = sections
                                            .iter()
                                            .map(|s| {
                                                let mut s = (*s).clone();
                                                s.fields.insert(key.clone(), v.clone());
                                                ohl_session::Command::Put {
                                                    kind: ohl_session::Kind::Section,
                                                    id: s.id.clone(),
                                                    value: serde_json::to_value(&s)
                                                        .expect("serialises"),
                                                    ord: None,
                                                }
                                            })
                                            .collect();
                                        out.apply = Some((
                                            format!("{name}: {title} {v}"),
                                            ohl_session::Command::Batch { commands },
                                        ));
                                    }
                                    ui.end_row();
                                }
                            });
                    },
                );
            });
    }

    /// The results table's rows of `report` (built once per run, kept in
    /// `table`).
    fn table_rows(
        kind: Kind,
        comparison: Option<&Comparison>,
        report: &Report,
    ) -> Vec<check_ui::Row> {
        use check_ui::Cell;
        let unequal = kind == Kind::UnequalWind;
        report
            .rows
            .iter()
            .map(|r| {
                // A number not given (a plugin or a report from before):
                // "—".
                let or_dash = |v: f64, digits: usize| {
                    if v.is_finite() {
                        Cell::sorted(format!("{v:.digits$}"), v)
                    } else {
                        Cell::sorted("—", f64::INFINITY)
                    }
                };
                let structure = |s: &String| Cell::text(if s.is_empty() { "—" } else { s });
                let [[from, to], [other_from, other_to]] = &r.structures;
                let other = if other_from.is_empty() && other_to.is_empty() {
                    "—".to_owned()
                } else {
                    format!("{other_from} – {other_to}")
                };
                let d = ohl_clearance::written::decimals(r.distance, r.required, 2);
                let mut cells = vec![
                    Cell::text(&r.case),
                    Cell::span(&r.span[0].0, r.span[0].1),
                    structure(from),
                    structure(to),
                    Cell::text(&r.what[0]),
                    Cell::span(&r.span[1].0, r.span[1].1),
                    Cell::text(other),
                    Cell::text(&r.what[1]),
                    Cell::text(match (unequal, r.same_system) {
                        (false, true) => "C₁",
                        (false, false) => "C₂",
                        (true, true) => "C₃",
                        (true, false) => "C₄",
                    }),
                    Cell::sorted(format!("{:.0}", r.kv), r.kv),
                    Cell::num(Some(r.distance), d).bad(r.margin() < 0.0),
                    Cell::num(Some(r.required), d),
                    Cell::num(Some(r.margin()), d).bad(r.margin() < 0.0),
                ];
                if unequal {
                    let [pa, pb] = r.pressure.unwrap_or([f64::NAN; 2]);
                    cells.extend([
                        Cell::sorted(format!("{pa:.0} / {pb:.0}"), pa),
                        Cell::text(r.side.as_deref().unwrap_or("—")),
                        Cell::sorted(format!("{:.0}", r.beta), r.beta),
                        or_dash(r.c_table, 2),
                        or_dash(r.c, 2),
                        or_dash(r.altitude, 0),
                    ]);
                } else {
                    cells.extend([
                        Cell::sorted(format!("{:.0}", r.length_below), r.length_below),
                        Cell::sorted(format!("{:.2} / {:.2}", r.sag[0], r.sag[1]), r.sag[0]),
                        Cell::sorted(format!("{:.2} / {:.2}", r.lk[0], r.lk[1]), r.lk[0]),
                        Cell::sorted(format!("{:.0}", r.beta), r.beta),
                        Cell::sorted(format!("{:.2} / {:.2}", r.k[0], r.k[1]), r.k[0]),
                        or_dash(r.c_table, 2),
                        or_dash(r.c, 2),
                        or_dash(r.altitude, 0),
                    ]);
                }
                let mut note = Vec::new();
                if r.at_clamp {
                    note.push("at a clamp (f ≈ 0)");
                }
                if !r.same_span {
                    note.push("nearby span");
                }
                cells.extend([Cell::text(&r.rule), Cell::text(note.join(", "))]);
                if let Some(c) = comparison {
                    let change = c.changes.get(&r.key()).copied();
                    cells.push(
                        Cell::text(change.map_or("", Change::text))
                            .bad(matches!(change, Some(Change::New | Change::Worse))),
                    );
                }
                check_ui::Row::new(cells, r.margin() < 0.0)
            })
            .collect()
    }

    fn results_ui(&mut self, ui: &mut egui::Ui, out: &mut Out) {
        let Some(report) = check_ui::found(ui, &self.job.result) else {
            return;
        };
        let (below, length) = report.below();
        // Never "-0 m of conductor".
        let length = if length > 0.0 { length } else { 0.0 };
        let kept = report.rows.len() < report.pairs;
        let unequal = self.kind == Kind::UnequalWind;
        let worst = report
            .rows
            .iter()
            .min_by(|a, b| a.margin().total_cmp(&b.margin()));
        let k = worst.map_or(2, |r| {
            ohl_clearance::written::decimals(r.distance, r.required, 2)
        });
        let text = match worst {
            Some(r) if r.margin() < 0.0 => format!(
                "✖ {below} pair{} below z — worst d − z {:+.k$} m: {} span {} – {} span {}, case {}",
                if below == 1 { "" } else { "s" },
                r.margin(),
                r.span[0].0,
                r.span[0].1 + 1,
                r.span[1].0,
                r.span[1].1 + 1,
                r.case
            ),
            None if report.pairs == 0 => "No pair of conductors to compare".to_owned(),
            _ => format!("✔ Every pair at z or more ({} pairs)", report.pairs),
        };
        let mut clicked = None;
        let found = check_ui::Found::of(below > 0, report.pairs > 0);
        if check_ui::verdict(ui, found, &text, below > 0, &report.notes)
            && let Some(k) = worst.and_then(|w| report.rows.iter().position(|r| std::ptr::eq(r, w)))
        {
            clicked = Some((k, 0));
        }
        let id = format!("{}-rows", self.kind.page());
        check_ui::notes_in_sight(ui, &id, &report.notes);
        if below > 0 {
            ui.checkbox(&mut self.show_all, "Show all not met")
                .on_hover_text(SHOW_ALL_HELP);
        }
        // Every pair below z drawn at once, given to the views when the
        // run, its rows or the tick change.
        let on = self.show_all && below > 0;
        let sent = (self.job.generation, report.rows.len(), on);
        if self.all_sent != Some(sent) {
            self.all_sent = Some(sent);
            out.all = Some(Arc::new(if on {
                report
                    .rows
                    .iter()
                    .filter(|r| r.margin() < 0.0)
                    .map(|r| r.drawn(true))
                    .collect()
            } else {
                Vec::new()
            }));
        }
        let how = if unequal {
            format!(
                "{}: {} pairs, {below} below z (z = C₃ within a system, C₄ between)",
                report.code, report.pairs
            )
        } else {
            format!(
                "{} — {}: {} pairs, {below} below z ({length:.0} m of conductor)",
                report.code, report.diagram, report.pairs
            )
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{how}{}",
                    if kept {
                        format!("; {} kept (within {KEPT_WITHIN} m of z)", report.rows.len())
                    } else {
                        String::new()
                    }
                ))
                .small()
                .weak(),
            );
        });
        use check_ui::Col;
        let c_table_tip = "C as read from the plugin's values, before the height correction \
                           (— : the plugin does not give it, or a report saved before)";
        let c_tip = "C used: after the height correction at the span's mean conductor height \
                     (Mean height)";
        let height_tip = "The span's mean conductor height, m above sea level: the height \
                          correction of C is taken at it";
        let mut cols = vec![
            Col::text("Case"),
            Col::text("Span"),
            Col::text("From structure").tip("The span's first structure, in the line's direction"),
            Col::text("To structure").tip("The span's last structure, in the line's direction"),
            Col::text("Circuit"),
            Col::text("Other span"),
            Col::text("Other structures").tip(
                "The other conductor's span: its first – last structure, in the line's \
                 direction (in the same span: From – To)",
            ),
            Col::text("Other circuit"),
            Col::text("C"),
            Col::num("Voltage [kV]"),
            Col::num("d [m]").tip("The distance found"),
            Col::num("z [m]").tip("The distance required"),
            Col::num("d − z [m]"),
        ];
        if unequal {
            cols.extend([
                Col::text("Wind [Pa]").tip(
                    "The wind pressure on the first and on the other conductor at the closest \
                     approach",
                ),
                Col::text("Wind from"),
                Col::num("β [°]"),
                Col::num("C table [m]").tip(c_table_tip),
                Col::num("C [m]").tip(c_tip),
                Col::num("Mean height [m]").tip(height_tip),
            ]);
        } else {
            cols.extend([
                Col::num("Below [m]"),
                Col::text("f [m]"),
                Col::text("l_k [m]"),
                Col::num("β [°]"),
                Col::text("k"),
                Col::num("C table [m]").tip(c_table_tip),
                Col::num("C [m]").tip(c_tip),
                Col::num("Mean height [m]").tip(height_tip),
            ]);
        }
        // Grouped by case, span and rule.
        let rule_column = cols.len();
        cols.extend([Col::text("Rule"), Col::text("Note")]);
        if self.comparison.is_some() {
            cols.push(Col::text("vs saved"));
        }
        // The table's rows built once per run (and comparison, and save):
        // thousands of pairs made again every frame cost 30 ms a frame
        // on a long line (2026-11-04).
        let key = (
            self.job.generation,
            self.comparison.is_some(),
            report.rows.len(),
        );
        let (kind, comparison) = (self.kind, self.comparison.as_ref());
        let rows = self
            .table
            .get_or_build(key, || Self::table_rows(kind, comparison, report));
        let csv_name = if unequal {
            "unequal-wind-table.csv"
        } else {
            "phase-distance-table.csv"
        };
        if let Some(k) = check_ui::ResultTable::new(&id, cols)
            .rows_kept(rows)
            .group_by(&[0, 1, rule_column])
            .csv(csv_name)
            .full_csv(
                if unequal {
                    "unequal-wind.csv"
                } else {
                    "phase-distance.csv"
                },
                "Every pair kept with every value (the spans' structures, the sags, k, C \
                 before and after the height correction, the mean height, the winds, the \
                 points' coordinates) and whether it holds",
                || csv(report),
            )
            .below(check_ui::FOLDS_BELOW)
            .ui(ui)
        {
            clicked = Some((k, 0));
        }
        check_ui::rest_fold(ui, &id, &report.notes);
        if let Some((i, k)) = clicked {
            let r = &report.rows[i];
            self.picked = Some(i);
            // The pair drawn in its case (under unequal wind, also each
            // conductor at its own wind, below).
            out.case = Some(r.case.clone());
            for (section, _) in &r.span {
                if !out.sections.contains(section) {
                    out.sections.push(section.clone());
                }
            }
            out.go = Some(Selection::Span {
                section: r.span[k].0.clone(),
                span: r.span[k].1,
            });
            // The pair as measured (in its case; under unequal wind each
            // at its wind): nothing solved, the case shown kept. A pair
            // whose wires were not kept (more than KEPT_WITHIN above z, a
            // report saved before): its line only.
            let drawn = r.drawn(false);
            out.measure = Some(drawn.measure);
            out.wires = Some(drawn.wires);
            if let Some(p) = r.pressure {
                let side = r.side.as_deref().unwrap_or("right");
                out.wind = Some(format!(
                    "{} Pa from the {side}",
                    p.iter()
                        .map(|x| format!("{x:.0}"))
                        .collect::<Vec<_>>()
                        .join(" and ")
                ));
            }
        }
    }
}

/// A conductor's circuit and phase, in words.
fn what(c: &Conductor) -> String {
    if c.wire.potential.is_none() {
        format!("{} (earth wire)", c.wire.circuit)
    } else {
        format!("{} {}", c.wire.circuit, c.wire.phase)
    }
}

/// How the check computes, in brief (always shown at the top): the
/// measuring (OpenOHL's), then the rules (the plugin's).
fn explanation(ui: &mut egui::Ui, rules: Option<&str>, kind: Kind) {
    // Shown inside the window's own "How it is computed" fold (before
    // 2026-11-04 a second fold of that name inside it: shown twice).
    let body = |ui: &mut egui::Ui| {
        let small = |ui: &mut egui::Ui, t: &str| {
            ui.label(egui::RichText::new(t).small());
        };
        for p in rules
            .unwrap_or_default()
            .split("\n\n")
            .filter(|p| !p.trim().is_empty())
        {
            small(ui, &p.replace('\n', " "));
        }
        if kind == Kind::UnequalWind {
            small(
                ui,
                "Measured by OpenOHL — pairs as for the distance in the span (in still \
                     air; nearby spans where they come within the distance at any wind). The \
                     line is solved in the weather case (its temperature and ice) with its \
                     wind every step from none to the case's, from each side, and at the \
                     share of each step (so the largest difference is always among them).",
            );
            small(
                ui,
                "For each pair, one conductor at a wind p, the other at every level from \
                     the share of p to p, both ways, on each side: the shortest distance \
                     between their axes (a bundle by its subconductors), exact — segment \
                     against segment, not at stations. Kept: the closest, with the winds and \
                     the side. Required: the plugin's distance (asked with no sag and no \
                     string).",
            );
            return;
        }
        small(
            ui,
            "Measured by OpenOHL — pairs: the conductors between the same two structures \
                 (and, ticked, nearby spans within the distance); not two earth wires, one \
                 circuit's same phase, or two sharing a clamp; a bundle by its subconductors.",
        );
        small(
            ui,
            "Stations every Δs along each conductor in turn; at each, the closest point \
                 of the other: d their distance, β the angle of the line joining them from \
                 the vertical.",
        );
        small(
            ui,
            "f: the local sag there, below the chord between the clamps (0 at the \
                 clamps). l_k: the suspension string's length at each end (one string: its \
                 length; two strings to one wire point, tension or clamped: 0; a string \
                 below two: that string; two tension strings from a string: that string; \
                 a section's first or last point: always 0), linear between the ends. \
                 Conductors joined by \
                 interphase spacers in the span: each one's largest sag between its spacer \
                 clamps (and the span's clamps).",
        );
        small(
            ui,
            "Per pair: the worst station (smallest d − z) and the length of conductor \
                 below z. A worst station at a clamp has f ≈ 0: z there is C plus the string \
                 term.",
        );
    };
    body(ui);
}

pub(crate) fn csv(r: &Report) -> String {
    use ohl_core::text::csv_field as q;
    use std::fmt::Write as _;
    // A value not given (under unequal wind: no sag term, no k): blank,
    // not "NaN".
    let n = |v: f64, d: usize| {
        if v.is_finite() {
            format!("{v:.d$}")
        } else {
            String::new()
        }
    };
    let mut out = String::from(
        "case,section,span,from_structure,to_structure,circuit,other_section,other_span,\
         other_from_structure,other_to_structure,other_circuit,c,kv,distance_m,\
         required_m,margin_m,length_below_m,sag_m,other_sag_m,lk_m,other_lk_m,beta_deg,k,\
         other_k,c_table_m,c_m,mean_height_m,at_clamp,same_span,along_m,other_along_m,x,y,z,\
         other_x,other_y,other_z,wind_pa,other_wind_pa,wind_from,status\n",
    );
    let all = ohl_clearance::not_checked::left_out(&r.notes) == 0;
    for row in &r.rows {
        let [distance, required, margin] =
            ohl_clearance::written::cells(row.distance, Some(row.required));
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{distance},{required},{margin},{:.1},{},{},{},{},{},\
             {},{},{},{},{},{},{},{:.1},{:.1},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{}",
            q(&row.case),
            q(&row.span[0].0),
            row.span[0].1 + 1,
            q(&row.structures[0][0]),
            q(&row.structures[0][1]),
            q(&row.what[0]),
            q(&row.span[1].0),
            row.span[1].1 + 1,
            q(&row.structures[1][0]),
            q(&row.structures[1][1]),
            q(&row.what[1]),
            if row.same_system { "C1" } else { "C2" },
            row.kv,
            row.length_below,
            n(row.sag[0], 3),
            n(row.sag[1], 3),
            n(row.lk[0], 3),
            n(row.lk[1], 3),
            n(row.beta, 1),
            n(row.k[0], 3),
            n(row.k[1], 3),
            n(row.c_table, 3),
            n(row.c, 3),
            n(row.altitude, 1),
            row.at_clamp,
            row.same_span,
            row.along[0],
            row.along[1],
            row.at[0][0],
            row.at[0][1],
            row.at[0][2],
            row.at[1][0],
            row.at[1][1],
            row.at[1][2],
            row.pressure
                .map_or(String::new(), |p| format!("{:.1}", p[0])),
            row.pressure
                .map_or(String::new(), |p| format!("{:.1}", p[1])),
            row.side.as_deref().unwrap_or_default(),
            ohl_clearance::written::status(row.distance, Some(row.required), all),
        );
    }
    out
}

#[cfg(test)]
mod check_weather_tests {
    use super::case_for;
    use ohl_core::units::{Stress, Temperature};
    use ohl_weather::WeatherCase;

    /// The plugin's suggested weather (10 °C, 650 Pa, no ice; decided
    /// 2026-10-27) picks that case; without it, the windiest at 10 °C
    /// without ice; none at that temperature: none.
    #[test]
    fn the_suggested_weather_picks_its_case() {
        let case = |name: &str, t: f64, pa: f64| {
            let mut c = WeatherCase::still(name, Temperature::from_celsius(t));
            c.wind_pressure = Stress::from_pascals(pa);
            c
        };
        let hint = ohl_plugins::WeatherHint {
            temperature_c: 10.0,
            wind_pa: 650.0,
            ice: false,
        };
        let all = [
            case("hot", 80.0, 0.0),
            case("storm", 15.0, 1000.0),
            case("10 °C + 500 Pa", 10.0, 500.0),
            case("10 °C + 650 Pa", 10.0, 650.0),
        ];
        let refs: Vec<&WeatherCase> = all.iter().collect();
        assert_eq!(case_for(&refs, &hint), Some(3));
        assert_eq!(case_for(&refs[..3], &hint), Some(2));
        assert_eq!(case_for(&refs[..2], &hint), None);
    }
}

#[cfg(test)]
mod kept_file_tests {
    use super::{FILES_READ, KeptFile};

    /// The values file shown is read once, and again when it changed on
    /// disk (its time or length), when another is chosen and when it
    /// comes to be; what it gives is what reading it gives.
    #[test]
    fn a_values_file_is_read_when_it_changed() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-values-kept-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.values"), dir.join("b.values"));
        let read = || FILES_READ.with(std::cell::Cell::get);
        let direct = |p: &std::path::Path| {
            std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
        };
        let mut kept = KeptFile::default();
        let before = read();
        // Not there: the error of reading it, asked once.
        assert_eq!(*kept.text(&a), direct(&a));
        assert!(kept.text(&a).is_err());
        assert_eq!(read(), before + 1);
        std::fs::write(&a, "one").unwrap();
        for _ in 0..4 {
            assert_eq!(kept.text(&a).as_deref(), Ok("one"));
        }
        assert_eq!(read(), before + 2);
        // Changed (another length: seen whatever the clock's step).
        std::fs::write(&a, "three").unwrap();
        assert_eq!(*kept.text(&a), direct(&a));
        assert_eq!(kept.text(&a).as_deref(), Ok("three"));
        assert_eq!(read(), before + 3);
        // Another file, and back.
        std::fs::write(&b, "other").unwrap();
        assert_eq!(kept.text(&b).as_deref(), Ok("other"));
        assert_eq!(kept.text(&a).as_deref(), Ok("three"));
        assert_eq!(read(), before + 5);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod guide_tests {
    use super::{GUIDE, Kind};

    /// Every section the windows' OpenOHL **user guide ↗** buttons open
    /// (both kinds) is a heading of their own page (mdBook's anchors:
    /// lower case, spaces as `-`, punctuation dropped), the page in the
    /// book's summary.
    #[test]
    fn the_user_guide_buttons_open_the_pages_sections() {
        let root = crate::tests::root();
        let text = std::fs::read_to_string(root.join("docs").join(format!("{GUIDE}.md"))).unwrap();
        let anchors: Vec<String> = text
            .lines()
            .filter_map(|l| l.strip_prefix('#'))
            .map(|h| {
                h.trim_start_matches('#')
                    .trim()
                    .to_lowercase()
                    .chars()
                    .filter_map(|c| match c {
                        ' ' => Some('-'),
                        c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        for kind in [Kind::Span, Kind::UnequalWind] {
            for s in kind.guide_sections() {
                assert!(anchors.iter().any(|x| x == s), "{s}: {anchors:?}");
            }
        }
        let summary = std::fs::read_to_string(root.join("docs/SUMMARY.md")).unwrap();
        assert!(summary.contains(&format!("({GUIDE}.md)")), "{summary}");
    }
}

#[cfg(test)]
pub(crate) mod column_tests {
    use super::{Kind, PhaseDistanceWindow, Report, Row, csv, plugin_c};

    pub(crate) fn row() -> Row {
        Row {
            case: "10".into(),
            span: [("A".into(), 0), ("B".into(), 1)],
            structures: [["1".into(), "2".into()], ["2".into(), "3".into()]],
            what: ["c1 L1".into(), "c2 L1".into()],
            same_system: false,
            same_span: false,
            kv: 380.0,
            distance: 5.0,
            required: 6.0,
            length_below: 10.0,
            at: [[0.0; 3]; 2],
            along: [1.0, 2.0],
            at_clamp: false,
            sag: [3.0, 3.0],
            lk: [0.0, 0.0],
            beta: 90.0,
            k: [0.6, 0.6],
            c: 3.306,
            c_table: 2.9,
            altitude: 2000.0,
            rule: "2.2.1".into(),
            pressure: None,
            side: None,
            wires: Vec::new(),
        }
    }

    /// The plugin's C after z: with the height correction, then from its
    /// table; a plugin from before sends none from the table (NaN).
    #[test]
    fn c_with_and_without_the_height_correction() {
        // In the span: k of each, C used, C from the table.
        assert_eq!(plugin_c(&[0.7, 0.7, 3.306, 2.9], 2), (Some(3.306), 2.9));
        let (c, t) = plugin_c(&[0.7, 0.7, 3.306], 2);
        assert_eq!(c, Some(3.306));
        assert!(t.is_nan());
        // Under unequal wind: C used, C from the table.
        assert_eq!(plugin_c(&[2.66, 2.33], 0), (Some(2.66), 2.33));
        let (c, t) = plugin_c(&[2.66], 0);
        assert_eq!(c, Some(2.66));
        assert!(t.is_nan());
        assert_eq!(plugin_c(&[], 0).0, None);
    }

    /// A row saved before 2026-12-01 (no structures, no C from the table,
    /// no mean height) is read: none, NaN; shown "—"; written back as
    /// read.
    #[test]
    fn an_older_saved_row_is_read() {
        let mut v = serde_json::to_value(row()).unwrap();
        let o = v.as_object_mut().unwrap();
        for k in ["structures", "c_table", "altitude"] {
            assert!(o.remove(k).is_some(), "{k}");
        }
        let old: Row = serde_json::from_value(v).unwrap();
        assert!(old.structures.iter().flatten().all(String::is_empty));
        assert!(old.c_table.is_nan() && old.altitude.is_nan());
        assert_eq!(old.c, 3.306);
        let again = serde_json::to_value(&old).unwrap();
        assert!(again.get("structures").is_none());
        assert!(again["c_table"].is_null());
        // Its winds (an unequal wind pair's).
        let mut old = old;
        old.pressure = Some([500.0, 300.0]);
        old.side = Some("left".into());
        let report = Report {
            rows: vec![old],
            ..Report::default()
        };
        for kind in [Kind::Span, Kind::UnequalWind] {
            let cells = &PhaseDistanceWindow::table_rows(kind, None, &report)[0].cells;
            let texts: Vec<&str> = cells.iter().map(|c| c.text.as_str()).collect();
            // From, To, Other structures.
            assert_eq!(&texts[2..4], &["—", "—"]);
            assert_eq!(texts[6], "—");
            assert!(!texts.iter().any(|t| t.contains("NaN")), "{texts:?}");
        }
        // A new row round trip keeps every field.
        let new = row();
        let back: Row = serde_json::from_value(serde_json::to_value(&new).unwrap()).unwrap();
        assert_eq!(back, new);
    }

    /// The table: the structures of each span and C before and after the
    /// height correction, with the mean height; the full CSV too.
    #[test]
    fn the_columns_of_the_table_and_the_csv() {
        let report = Report {
            rows: vec![row()],
            ..Report::default()
        };
        let cells = &PhaseDistanceWindow::table_rows(Kind::Span, None, &report)[0].cells;
        let texts: Vec<&str> = cells.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(&texts[2..4], &["1", "2"]);
        assert_eq!(texts[6], "2 – 3");
        assert_eq!(&texts[18..21], &["2.90", "3.31", "2000"]);
        let mut unequal = row();
        unequal.pressure = Some([500.0, 300.0]);
        unequal.side = Some("left".into());
        let report_wind = Report {
            rows: vec![unequal],
            ..Report::default()
        };
        let cells =
            &PhaseDistanceWindow::table_rows(Kind::UnequalWind, None, &report_wind)[0].cells;
        let texts: Vec<&str> = cells.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(&texts[16..19], &["2.90", "3.31", "2000"]);
        let text = csv(&report);
        let mut lines = text.lines();
        let head: Vec<&str> = lines.next().unwrap().split(',').collect();
        let line: Vec<&str> = lines.next().unwrap().split(',').collect();
        assert_eq!(head.len(), line.len());
        let at = |k: &str| line[head.iter().position(|h| *h == k).unwrap()];
        assert_eq!(at("from_structure"), "1");
        assert_eq!(at("to_structure"), "2");
        assert_eq!(at("other_from_structure"), "2");
        assert_eq!(at("other_to_structure"), "3");
        assert_eq!(at("c_table_m"), "2.900");
        assert_eq!(at("c_m"), "3.306");
        assert_eq!(at("mean_height_m"), "2000.0");
        assert_eq!(at("distance_m"), "5.000");
        assert_eq!((head.last(), line.last()), (Some(&"status"), Some(&"fail")));
    }
}
