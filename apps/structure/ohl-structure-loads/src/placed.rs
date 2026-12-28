// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A placed structure's values, handed from the line application to the
//! structure application: the line-values file (JSON) and where the files
//! of a placed structure lie beside its structure file.
//!
//! ```json
//! {
//!   "format": "ohl-structure-line-values",
//!   "version": 7,
//!   "structure": "T2",
//!   "line": "synthetic-line-typed",
//!   "structure_type": "type-02",
//!   "cases": ["everyday", "wind", "ice"],
//!   "sources": ["load_case", "load_case", "load_case"],
//!   "values": {
//!     "points": [...], "values": [...],
//!     "structure_wind": [
//!       { "case": "wind", "pressure": 600.0, "factor": 1.4, "towards": "-x" }
//!     ]
//!   },
//!   "others": [{ "structure": "T5", "values": {...} }],
//!   "note": null,
//!   "missing": [
//!     { "case": "ice", "kind": "section", "id": "S3", "reason": "…" }
//!   ]
//! }
//! ```
//!
//! Version 2 added `sources` (the source of each case, in the order of
//! `cases`); a version 1 file has none: every case a load case. Version 3
//! added `missing` (also on each of `others`): per case, the sections and
//! jumpers at the structure that did not solve — the values of that case
//! lack their forces (incomplete); older files have none. Version 4 added
//! `structure_wind` in `values` (and in each of `others`): per line case
//! the wind on the structure's own body — pressure (Pa), factor, where it
//! blows, and `origin` when the case gives its own values for the
//! structures; older files have none (a recipe taking it gets "no line
//! value"). Version 5 (decided 2026-11-03: "The library's cases") added
//! `library_cases`: the placed structure's set of the line's load case
//! library as load cases of the structure (each its line forces with the
//! case's factors, its self weight, its wind on the body from the case's
//! direction — any angle, `from` in degrees — its ice and snow on the
//! members, its strength factor), and `from_deg` on a structure wind
//! from an angle; older files have none: the structure's own recipes as
//! before. Version 6 (decided 2026-11-10) added four quantities among the
//! `values` of each point and case: the horizontal pull of its back spans
//! and of its ahead spans, along each span, in the structure's axes,
//! unfactored — `pull_back_transverse`, `pull_back_longitudinal`,
//! `pull_ahead_transverse`, `pull_ahead_longitudinal` (N; "back": the
//! span before the point in its section's order of points, "ahead": the
//! span after it; a side without a span: 0). They are shares of
//! `transverse` and `longitudinal`, not forces added to them: a structure
//! load case's line forces scale them (`back`, `ahead`, percent). Older
//! files have none: such line forces then get "no line value". Version 7
//! (2026-11-11, roadmap O22 item 7) adds, at a point holding more than
//! one wire set, each set's part of those four quantities: values with
//! both `point` and `set`. They let a structure load case scale the pulls
//! of some sets only at such a point (`sets` with `back` / `ahead`); an
//! older file has none and such line forces get "no line value" there. A
//! file is written at version 7 only when it holds such values, else at 6
//! ([`PlacedValues::needed_version`]).
//!
//! Version 9 (decided 2026-11-15: "2 two apps should communicate with
//! each other when attachment points are linked to a joint or moved")
//! adds `links`: the placed structure's own links of its attachment
//! points where they differ from its type's (a relink or a move made in
//! OHL-Design: `label`, `joint`, `offset` in the structure's axes, m, or
//! `unlinked`). OHL-Structure says what changed when the file is read
//! again and solves the placed structure with them (the line's link wins
//! over the type's, as in the line's structure check). A file is written
//! at 9 only when it holds links.
//!
//! Version 10 (2026-11-16, calculation level 3 in the structure loads)
//! adds `levels`: the calculation level each case was solved at, in the
//! order of `cases` (2 rigid, 3 the structures as a linear stiffness at
//! their points, 4 the structures' full models — since 2026-11-16, the
//! same version); at level 3 or 4 a case comes twice, `<case> (rigid)`
//! and `<case> (level 3)` (or `(level 4)`), each with its level. Written
//! only when a case is not at 2; an older file has none: every case
//! rigid.
//!
//! Version 11 (decided 2026-11-16: "the tower should not be initially
//! built from a scan but from plans then adjusted based on the movement
//! of the feet") adds `feet`: the placed structure's measured foot
//! movements ([`PlacedFeet`]: source, date, per foot its joint — a
//! support joint of the model, `base` for a pole, `all` for every foot
//! alike — its translation in the structure's axes, m, and its tilt,
//! degrees). OHL-Structure shows them and solves the placed structure on
//! its moved feet (each member's larger usage of with and without them).
//! Written only when the structure has some; an older file has none.
//!
//! Version 13 (2026-12-22, load cases made from the wires at a structure)
//! adds `wire_ends` ([`WireEnd`]): one entry per wire and side — its
//! section, set, points, place, side (`back` or `ahead`), next structure,
//! direction in plan from its own wire points, how it is held, whether it
//! is an earth wire, its system, phase, type and subconductors, its span
//! and its section's length, the way the wind from the right blows on it,
//! and its pull per case (unfactored, a part of the points' forces, not
//! added to them) or why there is none. A line that branches has more
//! than two directions: `back` and `ahead` cannot say them. And
//! `string_areas` ([`StringArea`]): the area the wind blows on of the
//! strings on each point; `local_wind`: the placed structure's local wind
//! factor for strength; `extension`: the height extension it stands on.
//! An older file has none of them.
//!
//! `foundation` ([`PlacedFoundation`], version 14): what the line says the
//! structure stands on — ids of a foundation's and a ground's file, no value
//! of the structure's loads. Its `surface` ([`PlacedSurface`], version 15):
//! how the line's terrain falls there; `right_deg` and the surface's `up`
//! (version 16): the way the structure looks and how high the terrain lies in
//! its middle, for boreholes with coordinates. Its `terrain`
//! ([`PlacedTerrain`], version 18, since 19 with where nothing was
//! measured): the heights of the line's terrain round
//! the structure, for the slope as a whole.
//!
//! Version 20 (2026-12-28) adds `strings_alone` in `values` (and in each of
//! `others`): per line case and point the part of its forces that is no
//! wire's — its strings', counterweights' and posts' own weight and the wind
//! on them ([`crate::StringsAlone`]). A load case that names none of the wires
//! at a point (a circuit not strung yet) takes it alone; from an older file it
//! says that they are left out.
//!
//! Since 2026-11-15 (decided: Line › Criteria › Loads for structures is
//! gone) the line sends the placed structure's library cases only, each
//! `load_case`; a case of source `weather_case` (an unfactored weather case
//! sent on its own) is found in older files only. The format is unchanged.

use std::path::{Path, PathBuf};

use ohl_structures::placed_files::{
    LOADS_SUFFIX, MADE_CASES_SUFFIX, file_part, older_file_part, set_aside_part,
};
use serde::{Deserialize, Serialize};

use crate::recipe::{LineQuantity, LoadCaseRecipe};
use crate::table::LineValues;
use crate::terrain::PlacedTerrain;

/// `format` of a line-values file.
pub const LINE_VALUES_FILE_FORMAT: &str = "ohl-structure-line-values";
/// `version` of a line-values file (2: `sources`; 3: `missing`; 4:
/// `structure_wind` in the values; 5: `library_cases`; 6: the spans'
/// pulls among the values; 7: each set's part of the pulls at a point
/// holding several sets; 8: the moments at points — a fixed post
/// insulator's, 2026-11-14; 9: the placed structure's own links of its
/// attachment points, 2026-11-15; 10: the calculation level of each
/// case, 2026-11-16; 11: the placed structure's foot movements,
/// 2026-11-16; 12: the placed structure's legs chosen one by one,
/// 2026-12-13; 13: the wire ends, 2026-12-22; 14: what the placed
/// structure stands on, 2026-12-23; 15: how the terrain falls there,
/// 2026-12-23; 16: the way it looks, 2026-12-23; 17: the structures
/// whose files were named alike, 2026-12-24; 18: the terrain round the
/// structure, 2026-12-25; 19: where nothing was
/// measured in it, 2026-12-26; 20: what hangs at each point without the
/// wires, and whose jumpers are there, 2026-12-28; older files are read too).
/// The newest version read; a file is written at the lowest its values
/// need ([`PlacedValues::needed_version`]).
pub const LINE_VALUES_FILE_VERSION: u32 = 20;
/// The version before the strings without the wires
/// ([`LineValues::strings_alone`]; what a file without them is written as at
/// most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_STRINGS_ALONE: u32 = 19;
/// The version before the terrain round the placed structure (what a file
/// without it is written as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_TERRAIN: u32 = 17;
/// The version of a file that names no structure whose files were named
/// alike ([`PlacedValues::named_alike`]).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_ALIKE: u32 = 16;
/// The version before the way the placed structure looks (what a file without
/// it is written as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_DIRECTION: u32 = 15;
/// The version before how the terrain falls (what a file without it is
/// written as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_SURFACE: u32 = 14;
/// The version before what the structure stands on (what a file without it
/// is written as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_FOUNDATION: u32 = 13;
/// The version before the wire ends (what a file without them is written
/// as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_WIRE_ENDS: u32 = 12;
/// The version before the legs chosen one by one (what a file without
/// them is written as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_LEGS: u32 = 11;
/// The version before the foot movements (what a file without them is
/// written as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_FEET: u32 = 10;
/// The version before the calculation level per case (what a file of
/// rigid cases only is written as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_LEVELS: u32 = 9;
/// The version before the placed structure's own links (what a file
/// without links is written as at most).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_LINKS: u32 = 8;
/// The version before the moments at points (what a line without fixed
/// posts is written as).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_MOMENTS: u32 = 7;
/// The version of a line-values file without a set's part of a point's
/// value (what an older program still reads).
pub const LINE_VALUES_FILE_VERSION_WITHOUT_SET_PARTS: u32 = 6;

/// How the note of a line-values file without values begins when the
/// project has no load case library: the structure application then says
/// plainly that the project has no load cases and where to add them.
pub const NO_LOAD_CASE_FILE: &str = "no load case file";

/// A section or jumper at the placed structure that did not solve in one
/// of the line's cases: the values of that case lack its forces.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MissingWire {
    /// The line's case.
    pub case: String,
    /// `section` or `jumper`.
    #[serde(default = "section_kind")]
    pub kind: String,
    /// Its id in the line.
    pub id: String,
    /// Why it did not solve.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

fn section_kind() -> String {
    "section".into()
}

impl MissingWire {
    /// `S12 not solved` (a jumper: `jumper J1 not solved`).
    pub fn short(&self) -> String {
        if self.kind == "section" {
            format!("{} not solved", self.id)
        } else {
            format!("{} {} not solved", self.kind, self.id)
        }
    }

    /// `section S12 not solved (reason)`.
    pub fn describe(&self) -> String {
        if self.reason.is_empty() {
            format!("{} {} not solved", self.kind, self.id)
        } else {
            format!("{} {} not solved ({})", self.kind, self.id, self.reason)
        }
    }
}

/// The text of the wires missing in case `case` of `missing`:
/// `incomplete: S12 not solved, …` (none: complete).
pub fn incomplete_text(missing: &[MissingWire], case: &str) -> Option<String> {
    let here: Vec<String> = missing
        .iter()
        .filter(|m| m.case == case)
        .map(MissingWire::short)
        .collect();
    (!here.is_empty()).then(|| format!("incomplete: {}", here.join(", ")))
}

/// Where a case of the line comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseSource {
    /// A load case of the line (`.ohllc`, from a file or a design code):
    /// a weather case, a wire condition and factors.
    #[default]
    LoadCase,
    /// A weather case of the line on its own, all factors 1 (Criteria ›
    /// Loads for structures in the line application, until 2026-11-15):
    /// in older files only, no longer sent.
    WeatherCase,
}

impl CaseSource {
    /// In words, for tables.
    pub fn label(self) -> &'static str {
        match self {
            Self::LoadCase => "load case",
            Self::WeatherCase => "weather case",
        }
    }
}

/// A placed structure's own link of one of its attachment points, where
/// it differs from its structure type's (version 9; made in OHL-Design:
/// a relink, a move, an unlink).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedLink {
    /// The attachment point's label (a point of the type).
    pub label: String,
    /// The joint of the type it is linked to (none: unlinked).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<String>,
    /// From the joint to the point, in the structure's axes, m.
    #[serde(default)]
    pub offset: [f64; 3],
    /// Linked to no joint: its strings are not attached to the 3D
    /// structure.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unlinked: bool,
}

impl PlacedLink {
    /// In words: `A1 → joint 42Y (offset 0.000, 0.300, 0.000 m)`, `A1
    /// unlinked`.
    pub fn describe(&self) -> String {
        match (&self.joint, self.unlinked) {
            (Some(j), false) if self.offset == [0.0; 3] => {
                format!("point {} linked to joint {j}", self.label)
            }
            (Some(j), false) => format!(
                "point {} linked to joint {j} (offset {:.3}, {:.3}, {:.3} m)",
                self.label, self.offset[0], self.offset[1], self.offset[2]
            ),
            _ => format!("point {} unlinked", self.label),
        }
    }
}

/// What changed from links `before` to links `now` of placed structure
/// `structure`, in words, one line per point (`T7: point A1 linked to
/// joint 42Y`; a link gone: back to its type's).
pub fn links_changed(structure: &str, before: &[PlacedLink], now: &[PlacedLink]) -> Vec<String> {
    let mut out = Vec::new();
    for l in now {
        if !before.contains(l) {
            out.push(format!("{structure}: {}", l.describe()));
        }
    }
    for b in before {
        if !now.iter().any(|l| l.label == b.label) {
            out.push(format!(
                "{structure}: point {} linked as its type links it again",
                b.label
            ));
        }
    }
    out
}

/// What the line says a placed structure stands on (version 14; the line's
/// `foundation`): files of the project named by the `id` they say. Nothing
/// of the structure's loads.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedFoundation {
    /// The `id` of the foundation type's file (none: not said).
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub foundation_type: Option<String>,
    /// The `id` of the ground's file (none: not said).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<String>,
    /// The ground was confirmed for this structure where it stands.
    #[serde(default)]
    pub confirmed: bool,
    /// Where the structure stands, in the line's coordinates, m.
    pub at: [f64; 3],
    /// The line's coordinate system (none: not said).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crs: Option<String>,
    /// The way the structure's right points, degrees from east, counter-
    /// clockwise seen from above (version 16; none: an older file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_deg: Option<f64>,
    /// How the line's terrain falls there (version 15; none: no terrain
    /// there, or an older file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<PlacedSurface>,
    /// The line's terrain round it (version 18; none: no terrain under it, or
    /// an older file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<PlacedTerrain>,
}

/// The plane nearest to the line's terrain round a placed structure.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedSurface {
    /// Its slope, degrees (0: level).
    pub slope_deg: f64,
    /// The way it falls to, degrees from the line ahead, clockwise seen from
    /// above.
    pub falls_to_deg: f64,
    /// How far from the structure's middle the terrain was looked at, m.
    pub within: f64,
    /// How far the terrain lies off the plane there at the most, m.
    pub off: f64,
    /// How much higher than `at` the terrain lies in the structure's middle,
    /// m (version 16).
    #[serde(default, skip_serializing_if = "is_level")]
    pub up: f64,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // (Asked for by serde.)
fn is_level(up: &f64) -> bool {
    *up == 0.0
}

impl PlacedSurface {
    /// The plane nearest to `points`: right of the line, ahead, up, m, from
    /// the structure's middle. None: they say no plane.
    pub fn through(points: &[[f64; 3]]) -> Option<Self> {
        #[allow(clippy::cast_precision_loss)]
        let n = points.len() as f64;
        let mean = |i: usize| points.iter().map(|p| p[i]).sum::<f64>() / n;
        let middle = [mean(0), mean(1), mean(2)];
        let sum = |i: usize, j: usize| {
            (points.iter())
                .map(|p| (p[i] - middle[i]) * (p[j] - middle[j]))
                .sum::<f64>()
        };
        let (xx, xy, yy) = (sum(0, 0), sum(0, 1), sum(1, 1));
        let (xz, yz) = (sum(0, 2), sum(1, 2));
        let of = xx * yy - xy * xy;
        // (On one line, or one point.)
        if of.is_nan() || of <= 1e-9 * (xx + yy).powi(2) {
            return None;
        }
        let right = (xz * yy - yz * xy) / of;
        let ahead = (yz * xx - xz * xy) / of;
        let off = |p: &[f64; 3]| {
            let on = right * (p[0] - middle[0]) + ahead * (p[1] - middle[1]);
            (p[2] - middle[2] - on).abs()
        };
        let falls = (-right).atan2(-ahead).to_degrees().rem_euclid(360.0);
        let steep = right.hypot(ahead);
        steep.is_finite().then(|| Self {
            slope_deg: steep.atan().to_degrees(),
            falls_to_deg: if steep > 0.0 { falls } else { 0.0 },
            within: (points.iter().map(|p| p[0].hypot(p[1]))).fold(0.0, f64::max),
            off: points.iter().map(off).fold(0.0, f64::max),
            up: 0.0,
        })
    }
}

/// A placed structure's measured foot movements (version 11; made in
/// OHL-Design, the line's `foot_movements`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedFeet {
    /// Where they come from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// When they were measured.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// Per foot.
    #[serde(default)]
    pub feet: Vec<PlacedFoot>,
}

/// One foot's measured movement from the design.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedFoot {
    /// A support joint of the model, `base` (a pole) or `all` (every foot
    /// alike: the structure moved as one body).
    pub joint: String,
    /// Its translation, structure axes (x right of the line, y ahead, z
    /// up), m.
    #[serde(default)]
    pub translation: [f64; 3],
    /// Its tilt, degrees: the axis leaning to the right of the line and
    /// ahead (a rotation about y, and about −x).
    #[serde(default)]
    pub tilt_deg: [f64; 2],
}

impl PlacedFeet {
    /// In words, on one line: "The structure on its moved feet, as measured
    /// (levelling, 2025-05-04): F2: across …"; empty where no foot moved.
    pub fn words(&self) -> String {
        if self.feet.is_empty() {
            return String::new();
        }
        let feet: Vec<String> = self.feet.iter().map(PlacedFoot::describe).collect();
        let from: Vec<&str> = [self.source.as_str(), self.date.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        let from = if from.is_empty() {
            String::new()
        } else {
            format!(" ({})", from.join(", "))
        };
        format!(
            "The structure on its moved feet, as measured{from}: {}",
            feet.join("; ")
        )
    }
}

impl PlacedFoot {
    /// Its six displacements (translations m, rotations rad).
    pub fn displacement(&self) -> [f64; 6] {
        let [tx, ty] = self.tilt_deg.map(f64::to_radians);
        let t = self.translation;
        [t[0], t[1], t[2], -ty, tx, 0.0]
    }

    /// In words: `F2: across 0.0, ahead 0.0, up −12.0 mm, tilt 0.100° to
    /// the right, 0.000° ahead`.
    pub fn describe(&self) -> String {
        format!(
            "{}: across {:.1}, ahead {:.1}, up {:.1} mm{}",
            self.joint,
            self.translation[0] * 1e3,
            self.translation[1] * 1e3,
            self.translation[2] * 1e3,
            if self.tilt_deg == [0.0; 2] {
                String::new()
            } else {
                format!(
                    ", tilt {:.3}° to the right, {:.3}° ahead",
                    self.tilt_deg[0], self.tilt_deg[1]
                )
            }
        )
    }
}

impl PlacedFeet {
    /// In words for a heading: `3 feet (survey, 2026-05-12)`.
    pub fn summary(&self) -> String {
        let n = self.feet.len();
        let what = if n == 1 {
            "1 foot".to_owned()
        } else {
            format!("{n} feet")
        };
        let about: Vec<&str> = [self.source.as_str(), self.date.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        if about.is_empty() {
            what
        } else {
            format!("{what} ({})", about.join(", "))
        }
    }
}

/// Which side of its wire point a wire leaves on, by the order of its
/// section's points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpanSide {
    /// Towards the point before: what a line force's `back` scales.
    Back,
    /// Towards the point after: what `ahead` scales.
    Ahead,
}

impl SpanSide {
    /// `back` or `ahead`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Back => "back",
            Self::Ahead => "ahead",
        }
    }
}

/// How a wire is held at the structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireAttachment {
    /// It passes: its section goes on to the other side.
    Suspended,
    /// Its section ends here, and another wire goes on from the same wire
    /// point or over a jumper of the structure.
    DeadEnded,
    /// Its section ends here and no wire goes on: its pull stays on the
    /// structure for good.
    Ending,
}

/// The pull of a wire end in one of the line's cases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndPull {
    /// The line's case.
    pub case: String,
    /// The horizontal pull along the span, unfactored, the whole
    /// bundle's: right of the line, ahead, N. Part of the point's force
    /// (as `pull_back_*` and `pull_ahead_*`), not added to it.
    pub pull: [f64; 2],
}

/// A wire end at the placed structure (version 13): one wire on one side.
/// A wire that passes has two.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireEnd {
    /// The section it belongs to.
    pub section: String,
    /// Its wire set at the structure (a load case's `sets`).
    pub set: u32,
    /// The structure's attachment points holding it.
    pub points: Vec<String>,
    /// Its wire point from the structure's place, in the structure's axes
    /// (right, ahead, up), m.
    pub at: [f64; 3],
    /// Its side: which of `back` and `ahead` scales its pull.
    pub side: SpanSide,
    /// The next structure on this side.
    pub to: String,
    /// The direction it leaves in, in plan, a unit vector in the
    /// structure's axes (right, ahead), from the wire points at rest —
    /// not from the route.
    pub direction: [f64; 2],
    /// The way a weather case's wind from the right of the line (the
    /// across rule) blows on it, in plan, a unit vector in the structure's
    /// axes: square to the wire. A wind from the left blows the other way.
    /// A branch drawn towards the structure has it on its own route's
    /// side, which may be the main line's left.
    pub wind_from_right: [f64; 2],
    /// The span to the next structure, in plan, m.
    pub span: f64,
    /// Its section's length in plan, dead end to dead end, m.
    pub section_length: f64,
    /// How it is held here.
    pub attachment: WireAttachment,
    /// An earth wire: no electrical system on its whole conductor path.
    pub earth: bool,
    /// Its electrical system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Its circuit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub circuit: String,
    /// Its phase label.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub phase: String,
    /// Its wire type.
    pub wire_type: String,
    /// Its subconductors (1: a single wire).
    pub subconductors: u32,
    /// Its pull in each of the file's cases; a case its section did not
    /// solve in is left out. A case solved without the structures' pulls
    /// (the ruling span) gives 0: no pull, not a slack wire.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pulls: Vec<EndPull>,
    /// Why there are no pulls, when there are none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_pulls: Option<String>,
}

impl WireEnd {
    /// Its pull in case `case` along the wire, N, positive away from the
    /// structure (none: the line gives none).
    pub fn pull(&self, case: &str) -> Option<f64> {
        self.pulls
            .iter()
            .find(|p| p.case == case)
            .map(|p| p.pull[0] * self.direction[0] + p.pull[1] * self.direction[1])
    }
}

/// The area the wind blows on of the strings on one structure point
/// (version 13).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StringArea {
    /// The structure point.
    pub point: String,
    /// The area, m² (its wind is in the point's forces, at the pressure
    /// of the case's wind on the wires).
    pub area: f64,
}

/// Another placed structure using the same structure file, with its
/// values (for the envelope over the places, a reporting option only).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherPlace {
    /// The placed structure's id.
    pub structure: String,
    /// Its values.
    #[serde(default)]
    pub values: LineValues,
    /// The wires missing from its values, per case (version 3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<MissingWire>,
}

/// The values the line gives at one placed structure, as a file: which
/// structure, in which line, the line's load cases and the values; the
/// other places of the same structure file; why there are none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedValues {
    /// [`LINE_VALUES_FILE_FORMAT`].
    pub format: String,
    /// [`LINE_VALUES_FILE_VERSION`].
    pub version: u32,
    /// The placed structure's id.
    pub structure: String,
    /// The line (project line, or the line file's name).
    #[serde(default)]
    pub line: String,
    /// The structure type (file) it uses.
    #[serde(default)]
    pub structure_type: String,
    /// The line's cases, in order: its load cases, then the weather
    /// cases sent on their own.
    #[serde(default)]
    pub cases: Vec<String>,
    /// Where each of `cases` comes from, in their order (version 2;
    /// missing ones: a load case).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<CaseSource>,
    /// The values at this placed structure.
    #[serde(default)]
    pub values: LineValues,
    /// The other places of the same structure file.
    #[serde(default)]
    pub others: Vec<OtherPlace>,
    /// Why there are no values (yet): being computed, no load case file, …
    #[serde(default)]
    pub note: Option<String>,
    /// Per case, the sections and jumpers at this structure that did not
    /// solve: that case's values lack their forces (version 3; older
    /// files: none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<MissingWire>,
    /// The placed structure's load cases from the line's load case
    /// library (version 5; decided 2026-11-03: "The library's cases"): its
    /// set (`ohl_line::Line::load_cases_for`) as load cases of the
    /// structure, each taking its line case's forces with the case's
    /// factors and the loads on the structure itself the case gives. The
    /// structure's own recipes come after them, as extra cases; none
    /// (older files, a line without a library): the own recipes only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub library_cases: Vec<LoadCaseRecipe>,
    /// The placed structure's own links of its attachment points, where
    /// they differ from its type's (version 9; [`PlacedLink`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<PlacedLink>,
    /// The calculation level each of `cases` was solved at, in their
    /// order (version 10, 2026-11-16): 2 the structures rigid, 3 each
    /// structure a linear stiffness at its points (the line's coupled
    /// solve). Empty (older files, or every case rigid): every case at 2
    /// ([`PlacedValues::level_of`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<u8>,
    /// The placed structure's measured foot movements (version 11,
    /// 2026-11-16; [`PlacedFeet`]): solved on its moved feet. None: as
    /// designed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feet: Option<PlacedFeet>,
    /// The placed structure's legs chosen one by one (version 12,
    /// 2026-12-13; leg `A`–`D` or a joint id → the name of a leg extension
    /// of its type): said with the results; a run models them
    /// ([`PlacedValues::legs_note`]).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub legs: std::collections::BTreeMap<String, String>,
    /// The wire ends at the placed structure (version 13, 2026-12-22;
    /// [`WireEnd`]); older files: none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wire_ends: Vec<WireEnd>,
    /// The area the wind blows on of the strings, per structure point
    /// (version 13; [`StringArea`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub string_areas: Vec<StringArea>,
    /// The placed structure's local wind factor for strength (version 13;
    /// none: 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_wind: Option<f64>,
    /// The height extension it stands on in the line (version 13; none: as
    /// written, or an older file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    /// What the line says it stands on (version 14; none: not said, or an
    /// older file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foundation: Option<PlacedFoundation>,
    /// The other structures of its file in the line whose files beside it
    /// had this one's name before 2026-12-24 (version 17; [`crate::named_alike`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named_alike: Vec<String>,
}

impl PlacedValues {
    /// Whether `other` gives the same loads: the same but for what the
    /// structure stands on (and the version that takes).
    pub fn same_loads(&self, other: &Self) -> bool {
        let bare = |v: &Self| {
            Self {
                foundation: None,
                ..v.clone()
            }
            .at_needed_version()
        };
        bare(self) == bare(other)
    }

    /// The placed structure's legs chosen one by one in words ("leg A
    /// +1.5, leg C +0.5"); none: none chosen.
    pub fn legs_note(&self) -> Option<String> {
        (!self.legs.is_empty()).then(|| {
            self.legs
                .iter()
                .map(|(l, n)| format!("leg {l} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        })
    }

    /// No values yet, saying why.
    pub fn pending(structure: &str, line: &str, structure_type: &str, note: &str) -> Self {
        Self {
            format: LINE_VALUES_FILE_FORMAT.into(),
            version: LINE_VALUES_FILE_VERSION_WITHOUT_SET_PARTS,
            structure: structure.into(),
            line: line.into(),
            structure_type: structure_type.into(),
            cases: Vec::new(),
            sources: Vec::new(),
            values: LineValues::default(),
            others: Vec::new(),
            note: Some(note.into()),
            missing: Vec::new(),
            library_cases: Vec::new(),
            links: Vec::new(),
            levels: Vec::new(),
            feet: None,
            legs: Default::default(),
            wire_ends: Vec::new(),
            string_areas: Vec::new(),
            local_wind: None,
            extension: None,
            foundation: None,
            named_alike: Vec::new(),
        }
    }

    /// The calculation level case `case` was solved at (2: rigid; a case
    /// not listed, or a file without levels: 2).
    pub fn level_of(&self, case: &str) -> u8 {
        self.cases
            .iter()
            .position(|c| c == case)
            .and_then(|k| self.levels.get(k).copied())
            .unwrap_or(2)
    }

    /// The version a file of these values is written at: 7 when the
    /// values (this place's or another's) hold a set's part of a point's
    /// value ([`LineValues::has_set_parts`]), else 6 — an older program
    /// still reads a file that uses nothing newer.
    pub fn needed_version(&self) -> u32 {
        let set_parts =
            self.values.has_set_parts() || self.others.iter().any(|o| o.values.has_set_parts());
        let moments = !self.values.moments.is_empty()
            || self.others.iter().any(|o| !o.values.moments.is_empty());
        let newest = |v: &LineValues| {
            !v.strings_alone.is_empty() || v.points.iter().any(|p| !p.jumpers.is_empty())
        };
        let alone = newest(&self.values) || self.others.iter().any(|o| newest(&o.values));
        let stands = self.foundation.as_ref();
        if alone {
            LINE_VALUES_FILE_VERSION
        } else if stands.is_some_and(|f| f.terrain.is_some()) {
            LINE_VALUES_FILE_VERSION_WITHOUT_STRINGS_ALONE
        } else if !self.named_alike.is_empty() {
            LINE_VALUES_FILE_VERSION_WITHOUT_TERRAIN
        } else if stands
            .is_some_and(|f| f.right_deg.is_some() || f.surface.is_some_and(|s| s.up != 0.0))
        {
            LINE_VALUES_FILE_VERSION_WITHOUT_ALIKE
        } else if stands.is_some_and(|f| f.surface.is_some()) {
            LINE_VALUES_FILE_VERSION_WITHOUT_DIRECTION
        } else if self.foundation.is_some() {
            LINE_VALUES_FILE_VERSION_WITHOUT_SURFACE
        } else if !self.wire_ends.is_empty()
            || !self.string_areas.is_empty()
            || self.local_wind.is_some()
            || self.extension.is_some()
        {
            LINE_VALUES_FILE_VERSION_WITHOUT_FOUNDATION
        } else if !self.legs.is_empty() {
            LINE_VALUES_FILE_VERSION_WITHOUT_WIRE_ENDS
        } else if self.feet.is_some() {
            LINE_VALUES_FILE_VERSION_WITHOUT_LEGS
        } else if !self.levels.is_empty() {
            LINE_VALUES_FILE_VERSION_WITHOUT_FEET
        } else if !self.links.is_empty() {
            LINE_VALUES_FILE_VERSION_WITHOUT_LEVELS
        } else if moments {
            LINE_VALUES_FILE_VERSION_WITHOUT_LINKS
        } else if set_parts {
            LINE_VALUES_FILE_VERSION_WITHOUT_MOMENTS
        } else {
            LINE_VALUES_FILE_VERSION_WITHOUT_SET_PARTS
        }
    }

    /// The same values at the version they need
    /// ([`PlacedValues::needed_version`]).
    pub fn at_needed_version(mut self) -> Self {
        self.version = self.needed_version();
        self
    }

    /// The wires missing from the values of case `case`.
    pub fn missing_in<'a>(&'a self, case: &'a str) -> impl Iterator<Item = &'a MissingWire> {
        self.missing.iter().filter(move |m| m.case == case)
    }

    /// `incomplete: S12 not solved, …` for case `case` (none: its values
    /// are complete).
    pub fn incomplete(&self, case: &str) -> Option<String> {
        incomplete_text(&self.missing, case)
    }

    /// The line's cases with wires missing, in their order.
    pub fn incomplete_cases(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for c in self
            .cases
            .iter()
            .map(String::as_str)
            .chain(self.missing.iter().map(|m| m.case.as_str()))
        {
            if !out.contains(&c) && self.missing_in(c).next().is_some() {
                out.push(c);
            }
        }
        out
    }

    /// Where case `case` comes from (a case not listed, or of a version 1
    /// file: a load case).
    pub fn source(&self, case: &str) -> CaseSource {
        self.cases
            .iter()
            .position(|c| c == case)
            .and_then(|k| self.sources.get(k).copied())
            .unwrap_or_default()
    }

    /// Reads a file's text (its format and version checked).
    pub fn parse(text: &str) -> Result<Self, String> {
        let v: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if v.format != LINE_VALUES_FILE_FORMAT {
            return Err(format!(
                "format \"{}\": not a line-values file ({LINE_VALUES_FILE_FORMAT})",
                v.format
            ));
        }
        if v.version > LINE_VALUES_FILE_VERSION {
            return Err(format!(
                "version {} is newer than this program reads ({LINE_VALUES_FILE_VERSION})",
                v.version
            ));
        }
        Ok(v)
    }

    /// Reads a file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The file's text.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data")
    }

    /// Writes the file (through a file beside it, so a reader never sees
    /// half of it).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("json.part");
        std::fs::write(&tmp, self.to_json()).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The largest factored value of one direction at a point over the line's
/// cases.
#[derive(Debug, Clone, PartialEq)]
pub struct Governing {
    /// The point.
    pub point: String,
    /// Per direction (transverse, longitudinal, vertical down): the value
    /// largest in size, N, and its case.
    pub largest: [Option<(f64, String)>; 3],
}

impl LineValues {
    /// Per point, the factored value largest in size per direction over
    /// the cases, with its case.
    pub fn governing(&self) -> Vec<Governing> {
        let quantities = [
            LineQuantity::TransverseFactored,
            LineQuantity::LongitudinalFactored,
            LineQuantity::VerticalFactored,
        ];
        self.points
            .iter()
            .map(|p| {
                let largest = quantities.map(|q| {
                    self.values
                        .iter()
                        .filter(|v| v.quantity == q && v.point.as_deref() == Some(&p.label))
                        .max_by(|a, b| a.value.abs().total_cmp(&b.value.abs()))
                        .map(|v| (v.value, v.case.clone()))
                });
                Governing {
                    point: p.label.clone(),
                    largest,
                }
            })
            .collect()
    }
}

fn beside(structure_file: &Path, suffix: &str) -> PathBuf {
    let stem = structure_file
        .file_stem()
        .map_or("structure".into(), |s| s.to_string_lossy().into_owned());
    structure_file.with_file_name(format!("{stem}{suffix}"))
}

/// Where the load cases a design-code plugin made for placed structure
/// `placed` are kept, beside the structure file:
/// `<stem>.<placed structure>.made-cases.toml` ([`file_part`]).
pub fn made_cases_path(structure_file: &Path, placed: &str) -> PathBuf {
    let part = file_part(placed);
    beside(structure_file, &format!(".{part}{MADE_CASES_SUFFIX}"))
}

/// Where they were kept before 2026-12-24; none: at the same place.
pub fn older_made_cases_path(structure_file: &Path, placed: &str) -> Option<PathBuf> {
    let part = older_file_part(placed);
    let at = beside(structure_file, &format!(".{part}{MADE_CASES_SUFFIX}"));
    (part != file_part(placed)).then_some(at)
}

/// Where what OHL-Foundations chose for a structure to stand on is handed
/// over, beside the structure file:
/// `<stem>.<placed structure>.foundation-choice.toml`, of a structure on its
/// own `<stem>.foundation-choice.toml`.
pub fn foundation_choice_path(structure_file: &Path, placed: Option<&str>) -> PathBuf {
    let placed = placed.map_or(String::new(), |p| format!(".{}", file_part(p)));
    beside(structure_file, &format!("{placed}.foundation-choice.toml"))
}

/// Where the values typed over the load table are kept, beside the
/// structure file: `<stem>.loads.csv` for the structure on its own,
/// `<stem>.<placed structure>.loads.csv` for one placed structure
/// ([`file_part`]).
pub fn overrides_path(structure_file: &Path, placed: Option<&str>) -> PathBuf {
    match placed {
        None => beside(structure_file, LOADS_SUFFIX),
        Some(id) => beside(structure_file, &format!(".{}{LOADS_SUFFIX}", file_part(id))),
    }
}

/// Where they were kept before 2026-12-24 for placed structure `placed`;
/// none: at the same place.
pub fn older_overrides_path(structure_file: &Path, placed: &str) -> Option<PathBuf> {
    let part = older_file_part(placed);
    let at = beside(structure_file, &format!(".{part}{LOADS_SUFFIX}"));
    (part != file_part(placed)).then_some(at)
}

/// Where a file at [`overrides_path`] goes that could be of two structures,
/// before one of them writes its own there.
pub fn set_aside_path(structure_file: &Path, placed: &str) -> PathBuf {
    beside(
        structure_file,
        &format!(".{}{LOADS_SUFFIX}", set_aside_part(placed)),
    )
}

/// Where the line application writes a placed structure's line values,
/// beside the structure file: `<stem>.<placed structure>.line-values.json`.
pub fn line_values_path(structure_file: &Path, placed: &str) -> PathBuf {
    beside(
        structure_file,
        &format!(".{}.line-values.json", file_part(placed)),
    )
}

#[cfg(test)]
mod surface_tests {
    use super::PlacedSurface;

    /// 3 in 100 down to the right and 4 in 100 up ahead: 5 in 100 towards
    /// the right and behind, 143.13° from ahead.
    #[test]
    fn a_plane_through_points_by_hand() {
        let z = |x: f64, y: f64| 2.0 - 0.03 * x + 0.04 * y;
        let mut points: Vec<[f64; 3]> =
            [[0.0, 0.0], [5.0, 0.0], [0.0, 5.0], [-5.0, 0.0], [0.0, -5.0]]
                .map(|[x, y]| [x, y, z(x, y)])
                .to_vec();
        let s = PlacedSurface::through(&points).unwrap();
        assert!((s.slope_deg - 0.05_f64.atan().to_degrees()).abs() < 1e-9);
        assert!((s.falls_to_deg - 143.130_102).abs() < 1e-5, "{s:?}");
        assert!(s.off < 1e-9 && (s.within - 5.0).abs() < 1e-12);
        // A knoll in the middle, 0.5 m: a fifth of it lifts the plane.
        points[0][2] += 0.5;
        let k = PlacedSurface::through(&points).unwrap();
        assert!((k.slope_deg - s.slope_deg).abs() < 1e-9 && (k.off - 0.4).abs() < 1e-9);
        // On one line there is no plane; level ground falls nowhere.
        assert_eq!(PlacedSurface::through(&points[..2]), None);
        assert_eq!(PlacedSurface::through(&[]), None);
        let level = points.iter().map(|p| [p[0], p[1], 7.0]);
        let l = PlacedSurface::through(&level.collect::<Vec<_>>()).unwrap();
        assert_eq!((l.slope_deg, l.falls_to_deg), (0.0, 0.0));
    }
}
