// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plan and profile views of a route.
//!
//! Everything is placed by **station** along the route's centreline (its
//! alignment, or its structures) and **offset** from it (right positive):
//!
//! - **Profile**: ground along the centreline (exact TIN profile, a point
//!   at every triangle edge crossed) and optional side profiles at given
//!   offsets, the required-clearance line (ground + clearance), structures,
//!   the route's wires (spans between consecutive structures of the route
//!   along its alignment, spans to a structure of the route away from the
//!   alignment — projected —, and jumpers at its structures) coloured by
//!   phase, and markers.
//! - **Plan**: straightened along the route (station × offset, true
//!   scale), so it lines up with the profile: centreline, corridor edges,
//!   structures, wires; on request each structure's elevation beside the
//!   line ([`Elevations`]).
//!
//! [`build`] collects the drawing data. The layout makes format-free
//! [`model::Drawing`]s from it: [`drawing`] the whole route (or a station
//! range) as one continuous drawing; [`sheets`] split **at structures**
//! on the line (or free alignment points), clear of every other
//! structure drawn ([`sheet_layout`]: where, without drawing them), over
//! sheets of a standard format (A0–A4 or custom) with a title block and
//! logos; what is drawn along the line is limited by the line width
//! ([`RouteDrawing::shown`]); [`profile_model`] and [`plan_model`] in model space. Writers:
//! SVG ([`model::Drawing::svg`]), [`dxf`], [`pdf`], [`png`]; the numbers
//! as CSV and XML ([`profile_csv`], [`profile_xml`]). [`export`] writes a
//! route's files in the formats chosen. Scales: horizontal (along the
//! route, plan and profile), vertical (profile) and plan across the line,
//! each set separately.
//!
//! The sheets follow a **sheet template** ([`template::SheetTemplate`],
//! `.ohlsheet`): page, frame, panels, pens, band rows, title block,
//! revisions, notes, legend, key map, scale bars, north arrows, the styles
//! of the line's kinds and of its versions; the built-in one draws them as
//! before templates. Several versions of the line may be drawn on one
//! sheet, each in its role ([`RouteDrawing::add_version`]); lines below
//! the lowest conductor by the project's ground clearance rules
//! ([`curves::conductor_clearances`]).

use ohl_line::jumper::JumperShape;
use ohl_line::route::project;
use ohl_line::solve::SectionShape;
use ohl_line::{AlignmentView, Line, Point, Station};
use ohl_terrain::Terrain;

pub mod annotation;
pub mod background;
pub mod curves;
pub mod detail;
pub mod dxf;
pub mod export;
mod furniture;
pub mod inset;
mod layout;
pub mod materials;
pub mod model;
mod outline;
pub mod pages;
pub mod paper;
pub mod pdf;
pub mod plan_set;
pub mod plans;
pub mod png;
pub mod side_lines;
pub mod style;
mod table;
pub mod template;
pub mod true_plan;

#[cfg(test)]
mod annotation_tests;
#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod detail_tests;
#[cfg(test)]
mod inset_tests;
#[cfg(test)]
mod sheet_tests;
#[cfg(test)]
mod side_line_tests;
#[cfg(test)]
mod true_plan_tests;

pub use curves::ConductorClearance;
pub use layout::{
    ElevationDrawing, Sheet, SheetLayout, elevations, plan_model, profile_model, sheet,
    sheet_layout, sheets,
};
pub use side_lines::{ProfileLines, SideLine};
pub use table::{profile_csv, profile_xml};
pub use template::{Revision, SheetFields, SheetTemplate};

use std::sync::Arc;

/// Drawing options.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// Horizontal scale denominator (2000 for 1:2000).
    pub horizontal_scale: f64,
    /// Vertical scale denominator of the profile (200 for 1:200).
    pub vertical_scale: f64,
    /// Offsets of side ground profiles, m (right positive).
    pub side_offsets: Vec<f64>,
    /// Required vertical clearance drawn above the ground, m.
    pub clearance: Option<f64>,
    /// Half width of the plan view, m: the **line width** of the drawings
    /// (`--plan-width`, in the desktop app the one line width of the
    /// profile and the drawings). It decides what is drawn along the line
    /// ([`RouteDrawing::shown`]): a structure beside the line (away from
    /// the alignment) is drawn only within it, wires are cut at it. Where
    /// sheets may break does not depend on it (see [`sheet_layout`]).
    pub plan_half_width: f64,
    /// Title lines (line name, weather case…).
    pub title: Vec<String>,
    /// Scale denominator of the plan across the line (default: the
    /// horizontal scale; along the line the plan always uses the horizontal
    /// scale to stay aligned with the profile).
    pub plan_offset_scale: Option<f64>,
    /// Logos for the title block of paged sheets.
    pub logos: Vec<Logo>,
    /// Station range drawn and exported, m, as shown (the alignment's
    /// start station and equations: [`station_range`] turns it into
    /// distances along a drawing; default: the whole route).
    pub stations: Option<[f64; 2]>,
    /// Further station ranges after [`Options::stations`] (ignored
    /// without it), as shown: each its own series of sheets in the same
    /// set, numbered on after the one before, in station order
    /// ([`Options::station_ranges`]; [`check_station_ranges`] refuses
    /// ranges that overlap). One continuous drawing, the profile's CSV and
    /// XML and the model space run from the first range's start to the
    /// last range's end.
    pub more_stations: Vec<[f64; 2]>,
    /// Draw the plan above the profile (else the profile alone).
    pub plan: bool,
    /// The plan straightened along the route or the true plan (none: the
    /// template's `[layout] plan_view`): [`Options::plan_view`].
    pub plan_view: Option<template::PlanView>,
    /// Clearance on paper, mm, between a sheet break and what is drawn of
    /// every other structure (its station, attachments and stick
    /// drawing): 0 to [`MAX_BREAK_CLEARANCE_MM`], default
    /// [`BREAK_CLEARANCE_MM`] (see [`check_break_clearance`]).
    pub break_clearance: f64,
    /// Structures' elevations on the plan (off by default).
    pub elevations: Elevations,
    /// The sheet template (the built-in one by default).
    pub template: Arc<SheetTemplate>,
    /// What the user gives the template's fields, and the revisions.
    pub fields: SheetFields,
    /// The computed fields the drawing data does not hold (project, line,
    /// date, cases …).
    pub info: SheetInfo,
    /// The role of the line drawn ("project", "existing" …: its style in
    /// the template's `[roles]`); none: drawn as it is.
    pub role: Option<String>,
    /// The corridor's half width, m: its edges drawn in the plan (and the
    /// key map), the plan at least that wide (none: the template's, else
    /// none).
    pub corridor: Option<f64>,
    /// Where the profile's two side terrain lines run (none: the
    /// template's `[corridor] profile_lines`, the corridor's edges unless
    /// it says otherwise): see [`Options::profile_line_mode`].
    pub profile_lines: Option<ProfileLines>,
    /// The circuits whose wires the side lines under the lowest arm may
    /// follow, by name (none: the template's `[corridor]
    /// profile_circuits`, else every circuit with a system).
    pub profile_circuits: Option<Vec<String>>,
    /// Lines below the lowest conductor of each circuit, lowered by its
    /// ground clearance ([`curves::conductor_clearances`]).
    pub conductor_clearance: Vec<ConductorClearance>,
    /// The template's band rows drawn (the export window may switch them
    /// off).
    pub bands: bool,
    /// The LiDAR classes drawn (none: the template's `[lidar] classes`).
    pub lidar_classes: Option<Vec<u8>>,
    /// The LiDAR classes' names and colours (the class scheme's), by code:
    /// the legend's names, the dots' colours unless the template gives
    /// them.
    pub class_names: std::collections::BTreeMap<u8, (String, Option<[u8; 3]>)>,
    /// The project's drawings under the plan switched on or off (none:
    /// the template's `[plan_background] drawings`; on: the drawings it
    /// names, else every one).
    pub background_drawings: Option<bool>,
    /// The project's orthophotos under the plan switched on or off (none:
    /// the template's `[plan_background] orthophoto`; on: the layers it
    /// names, else every one).
    pub background_photo: Option<bool>,
    /// The orthophoto's resolution on paper, dpi (none: the template's;
    /// the sheet preview draws it coarser).
    pub background_dpi: Option<f64>,
    /// The project's drawings under the key map switched on or off (none:
    /// the template's `[key_map] drawings`).
    pub key_map_drawings: Option<bool>,
    /// The project's orthophotos under the key map switched on or off
    /// (none: the template's `[key_map] orthophoto`).
    pub key_map_photo: Option<bool>,
    /// The annotations drawn by hand on the sheets (every route's: each
    /// sheet draws its route's, [`annotation`]).
    pub annotations: Arc<Vec<annotation::SheetAnnotation>>,
    /// The tables placed on the sheets by their source ([`inset`]): made
    /// by the program drawing them, for the sources the annotations take.
    pub tables: Arc<inset::Tables>,
    /// The structures' material lists ([`materials`]), made by the program
    /// drawing the sheets from the line as saved when the template's
    /// `[structure_materials]` shows them (none: not made — said on the
    /// sheets when the template asks for them).
    pub materials: Option<Arc<materials::Materials>>,
}

impl Options {
    /// The station ranges drawn, as shown, each from its lower to its
    /// higher station, in station order: [`Options::stations`] and
    /// [`Options::more_stations`] (none: the whole route).
    pub fn station_ranges(&self) -> Vec<[f64; 2]> {
        let Some(first) = self.stations else {
            return Vec::new();
        };
        let mut all: Vec<[f64; 2]> = std::iter::once(first)
            .chain(self.more_stations.iter().copied())
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        all
    }

    /// The options with station range `r` alone (the layout of one of
    /// several ranges).
    pub(crate) fn one_range(&self, r: [f64; 2]) -> Options {
        Options {
            stations: Some(r),
            more_stations: Vec::new(),
            ..self.clone()
        }
    }

    /// How the plan shows the ground: the export's choice over the
    /// template's (`[layout] plan_view`).
    pub fn plan_view(&self) -> template::PlanView {
        self.plan_view.unwrap_or(self.template.layout.plan_view)
    }

    /// The project's drawings drawn under the plan: the export's switch
    /// over the template's choice.
    pub fn plan_drawings(&self) -> template::Choice {
        let t = &self.template.plan_background.drawings;
        self.background_drawings
            .map_or_else(|| t.clone(), |on| t.switched(on))
    }

    /// The project's orthophotos (image layers) drawn under the plan: the
    /// export's switch over the template's choice.
    pub fn plan_photos(&self) -> template::Choice {
        let t = &self.template.plan_background.orthophoto;
        self.background_photo
            .map_or_else(|| t.clone(), |on| t.switched(on))
    }

    /// Whether the key map shows the project's drawings.
    pub fn key_map_drawings_on(&self) -> bool {
        self.key_map_drawings
            .unwrap_or(self.template.key_map.drawings)
    }

    /// Whether the key map shows the project's orthophotos.
    pub fn key_map_photo_on(&self) -> bool {
        self.key_map_photo
            .unwrap_or(self.template.key_map.orthophoto)
    }

    /// The half width the project's drawings are taken within, m:
    /// [`BACKGROUND_REACH`] times the line width or the corridor's half
    /// width, whichever is wider (the plan panel may be taller than the
    /// line width: the elevations' room, a fixed height); each sheet
    /// clips them to its panel.
    pub fn background_half_width(&self) -> f64 {
        BACKGROUND_REACH * self.plan_half_width.max(self.corridor.unwrap_or(0.0))
    }

    /// The LiDAR classes drawn: the export's, else the template's.
    pub fn lidar_class_list(&self) -> Vec<u8> {
        self.lidar_classes
            .clone()
            .unwrap_or_else(|| self.template.lidar.classes.clone())
    }

    /// Whether LiDAR points are drawn at all (in the profile or the plan,
    /// some class chosen).
    pub fn draws_lidar(&self) -> bool {
        let l = &self.template.lidar;
        (l.profile || l.plan) && !self.lidar_class_list().is_empty()
    }

    /// Where the profile's two side terrain lines run: the export's
    /// choice over the template's (`[corridor] profile_lines`).
    pub fn profile_line_mode(&self) -> ProfileLines {
        self.profile_lines
            .unwrap_or_else(|| self.template.corridor.profile_line_mode())
    }

    /// The circuits counted for the side lines under the lowest arm: the
    /// export's over the template's (none: every circuit with a system).
    pub fn profile_circuits(&self) -> Option<&[String]> {
        self.profile_circuits
            .as_deref()
            .or(self.template.corridor.profile_circuits.as_deref())
    }

    /// The half width LiDAR points are taken within, m: the corridor's,
    /// else the line width.
    pub fn lidar_half_width(&self) -> f64 {
        self.corridor
            .filter(|w| *w > 0.0)
            .unwrap_or(self.plan_half_width)
    }
}

/// The heights' datum a coordinate system names: the vertical part of a
/// compound EPSG code (`EPSG:2056+5728` → `EPSG:5728`) or a proj4 geoid
/// (`+geoidgrids=…`); empty when it names none (the sheets then write the
/// template's `[if_empty] height_datum`, else "unknown datum").
pub fn height_datum_of(crs: &str) -> String {
    let t = crs.trim();
    if let Some(code) = t.strip_prefix("EPSG:").or_else(|| t.strip_prefix("epsg:"))
        && let Some((_, v)) = code.split_once('+')
        && !v.trim().is_empty()
        && v.trim().chars().all(|c| c.is_ascii_digit())
    {
        return format!("EPSG:{}", v.trim());
    }
    if let Some(at) = t.find("+geoidgrids=") {
        let g = t[at + 12..].split_whitespace().next().unwrap_or("");
        if !g.is_empty() {
            return format!("geoid {g}");
        }
    }
    String::new()
}

/// Computed fields of the sheets the drawing data does not hold.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SheetInfo {
    /// The project's name (`{project}`).
    pub project: String,
    /// The project line's name (`{line}`).
    pub line: String,
    /// The coordinate system (`{crs}`).
    pub crs: String,
    /// The export's date, `YYYY-MM-DD` (`{date}`; empty: today).
    pub date: String,
    /// The weather cases drawn, in words (`{cases}`).
    pub cases: String,
    /// The heights' datum (`{height_datum}`).
    pub height_datum: String,
}

/// Today's date, `YYYY-MM-DD` (UTC).
pub fn today() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    let (y, m, d) = ohl_core::time::civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// How far beside the axis the project's drawings are taken, in line
/// widths ([`Options::background_half_width`]).
pub const BACKGROUND_REACH: f64 = 3.0;

/// Default clearance on paper, mm, between a sheet break and the drawing
/// of any other structure ([`Options::break_clearance`]).
pub const BREAK_CLEARANCE_MM: f64 = 2.0;

/// Largest sheet break clearance accepted, mm on paper (under a tenth of
/// an A4 sheet's 263 mm of drawing width: more would leave few structures
/// free to break at).
pub const MAX_BREAK_CLEARANCE_MM: f64 = 20.0;

/// The sheet break clearance `mm` (on paper) if it is a number from 0 to
/// [`MAX_BREAK_CLEARANCE_MM`], else why not.
pub fn check_break_clearance(mm: f64) -> Result<f64, String> {
    if (0.0..=MAX_BREAK_CLEARANCE_MM).contains(&mm) {
        Ok(mm)
    } else {
        Err(format!(
            "sheet break clearance {mm} mm: give 0 to {MAX_BREAK_CLEARANCE_MM} mm on paper"
        ))
    }
}

/// Where the structures' elevations are drawn on the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ElevationPlace {
    /// Not drawn (the default).
    #[default]
    Off,
    /// Above the line (left of it, looking ahead).
    Above,
    /// Below the line (right of it).
    Below,
}

impl ElevationPlace {
    /// Every place, in menu order.
    pub const ALL: [Self; 3] = [Self::Off, Self::Above, Self::Below];

    /// As written (CLI, settings): `off`, `above`, `below`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Above => "above",
            Self::Below => "below",
        }
    }

    /// From its key (any case).
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.key().eq_ignore_ascii_case(text.trim()))
    }
}

/// The structures' elevations on the plan: each structure seen along the
/// line (its members, its pole's outline, else its stick drawing), true
/// shape at the horizontal scale (or a scale of their own), its base
/// `offset_mm` on paper from the line, standing at `rotation_deg` to the
/// line (90°: perpendicular to it), its top away from the line; a thin
/// leader from where it stands; labels on request. Display only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elevations {
    /// Off, above or below the line.
    pub place: ElevationPlace,
    /// From the line to the elevation's base, mm on paper.
    pub offset_mm: f64,
    /// Angle between the line and the elevation's height, degrees (90:
    /// standing perpendicular to the line).
    pub rotation_deg: f64,
    /// Scale denominator of the elevations (none: the horizontal scale).
    pub scale: Option<f64>,
    /// What is written at each elevation.
    pub labels: ElevationLabels,
    /// Size of the labels, mm.
    pub text_size: f64,
    /// A schematic stick figure (the mast from base to top, an arm out to
    /// each point, the strings) instead of the members, the pole's
    /// outline or the stick drawing (which may hold a whole lattice):
    /// easier to read at a small scale.
    pub stick: bool,
}

/// What is written at each elevation: its number above its top, its type,
/// its height, the length of each vertical (suspension) string, the
/// heights from its base to its first arm, between its arms and to its top
/// (a chain of dimensions on one side), and each arm's height above its
/// base (on the other side). Placed clear of the structure and of each
/// other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ElevationLabels {
    /// The structure's number (id).
    pub number: bool,
    /// Its type (and extension).
    pub type_name: bool,
    /// Its height: the highest point above its base, m.
    pub height: bool,
    /// The length of each vertical (suspension) string, m (the model's
    /// strings; strain strings, lying along the line, are not written).
    pub string_length: bool,
    /// The chain of heights: base to the first arm, between the arms,
    /// the last arm to the top, m.
    pub dimensions: bool,
    /// Each arm's height above the base, m (the arms: the levels the
    /// strings hang from).
    pub arm_heights: bool,
}

impl ElevationLabels {
    /// The names accepted.
    pub const NAMES: [&'static str; 6] = [
        "number",
        "type",
        "height",
        "string_length",
        "dimensions",
        "arm_heights",
    ];

    /// From the names `number`, `type`, `height`, `string_length`,
    /// `dimensions`, `arm_heights`.
    pub fn parse(names: &[impl AsRef<str>]) -> Result<Self, String> {
        let mut l = Self::default();
        for n in names {
            match n.as_ref().trim() {
                "number" => l.number = true,
                "type" => l.type_name = true,
                "height" => l.height = true,
                "string_length" => l.string_length = true,
                "dimensions" => l.dimensions = true,
                "arm_heights" => l.arm_heights = true,
                "" => {}
                other => {
                    return Err(format!(
                        "elevation label \"{other}\": give number, type, height, string_length, \
                         dimensions or arm_heights"
                    ));
                }
            }
        }
        Ok(l)
    }

    /// The names of those on.
    pub fn names(&self) -> Vec<&'static str> {
        [
            (self.number, "number"),
            (self.type_name, "type"),
            (self.height, "height"),
            (self.string_length, "string_length"),
            (self.dimensions, "dimensions"),
            (self.arm_heights, "arm_heights"),
        ]
        .into_iter()
        .filter_map(|(on, n)| on.then_some(n))
        .collect()
    }
}

impl Default for Elevations {
    fn default() -> Self {
        Self {
            place: ElevationPlace::Off,
            offset_mm: 10.0,
            rotation_deg: 90.0,
            scale: None,
            labels: ElevationLabels::default(),
            text_size: 2.0,
            stick: false,
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            horizontal_scale: 2000.0,
            vertical_scale: 200.0,
            side_offsets: Vec::new(),
            clearance: None,
            plan_half_width: 40.0,
            title: Vec::new(),
            plan_offset_scale: None,
            logos: Vec::new(),
            stations: None,
            more_stations: Vec::new(),
            plan: true,
            plan_view: None,
            break_clearance: BREAK_CLEARANCE_MM,
            elevations: Elevations::default(),
            template: Arc::new(SheetTemplate::builtin()),
            fields: SheetFields::default(),
            info: SheetInfo::default(),
            role: None,
            corridor: None,
            profile_lines: None,
            profile_circuits: None,
            conductor_clearance: Vec::new(),
            bands: true,
            lidar_classes: None,
            class_names: std::collections::BTreeMap::new(),
            background_drawings: None,
            background_photo: None,
            background_dpi: None,
            key_map_drawings: None,
            key_map_photo: None,
            annotations: Arc::new(Vec::new()),
            tables: Arc::new(inset::Tables::new()),
            materials: None,
        }
    }
}

impl Options {
    /// The options with what template `t` sets and they leave at their
    /// defaults: the elevations (when off here), the corridor (when none
    /// here). The export's own choices win.
    pub fn with_template(mut self, t: Arc<SheetTemplate>) -> Self {
        let e = &t.elevations;
        if self.elevations.place == ElevationPlace::Off
            && let Some(p) = e.place.as_deref().and_then(ElevationPlace::parse)
        {
            self.elevations.place = p;
            if let Some(o) = e.offset {
                self.elevations.offset_mm = o.0;
            }
            if let Some(r) = e.rotation {
                self.elevations.rotation_deg = r;
            }
        }
        if e.scale.is_some() && self.elevations.scale.is_none() {
            self.elevations.scale = e.scale;
        }
        if let Some(labels) = &e.labels
            && self.elevations.labels == ElevationLabels::default()
        {
            self.elevations.labels = ElevationLabels::parse(labels).unwrap_or_default();
        }
        if let Some(s) = e.size {
            self.elevations.text_size = s.0;
        }
        if e.stick == Some(true) {
            self.elevations.stick = true;
        }
        if self.corridor.is_none() {
            self.corridor = t.corridor.width.map(|w| w.0);
        }
        self.template = t;
        self
    }
}

/// A wire along the route: (station, offset, z) points.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trace {
    /// Label (section and span, or jumper).
    pub label: String,
    /// Colour `#rrggbb`.
    pub color: String,
    /// Points: station, offset, z.
    pub points: Vec<[f64; 3]>,
    /// The same points in project coordinates (x, y).
    pub xy: Vec<[f64; 2]>,
    /// Dash pattern (SVG `stroke-dasharray`) for other weather cases;
    /// `None`: solid.
    pub dash: Option<String>,
    /// The weather case it is drawn in ("": the case drawn solid, before
    /// the caller names it).
    pub case: String,
    /// Its circuit's name (sections; a jumper: its section's).
    pub circuit: String,
    /// Its phase label.
    pub phase: String,
    /// Its system's nominal voltage, kV (none: earthed or no system).
    pub voltage_kv: Option<f64>,
    /// Its section's fields (`plugin.column` → value): the template may
    /// read its kind and construction from them.
    pub fields: ohl_line::Fields,
}

const DASHES: [(&str, &str); 4] = [
    ("3 1.5", "dashed"),
    ("0.8 0.8", "dotted"),
    ("4 1 1 1", "dash-dot"),
    ("6 2", "long dashes"),
];

/// Colour of the isoclearance line at `level` m of lines up to `top` m:
/// red at 0 through amber to green at the top.
pub fn isoclearance_color(level: f64, top: f64) -> String {
    let t = if top > 0.0 {
        (level / top).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let (r, g, b) = if t < 0.5 {
        let u = t / 0.5;
        (0xd0, (0x30 as f64 + u * (0xa0 - 0x30) as f64) as u8, 0x30)
    } else {
        let u = (t - 0.5) / 0.5;
        (
            (0xd0 as f64 - u * (0xd0 - 0x2a) as f64) as u8,
            (0xa0 as f64 - u * (0xa0 - 0x9d) as f64) as u8,
            (0x30 as f64 + u * (0x8f - 0x30) as f64) as u8,
        )
    };
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Isoclearance lines on their own, in model space (project coordinates,
/// m): each line on [`model::Layer::Isoclearance`] in its colour, its
/// clearance written at its middle (2.5 mm at `scale`, e.g. 2000).
pub fn isoclearance_model(lines: &[(f64, Vec<Point>)], top: f64, scale: f64) -> model::Drawing {
    use model::{Anchor, Item, Layer, Path, Pen, Text};
    let k = scale / 1000.0;
    let mut items = Vec::new();
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for (level, points) in lines {
        let color = model::Color::hex_or_black(&isoclearance_color(*level, top));
        for p in points {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
        items.push(Item::Path(Path {
            layer: Layer::Isoclearance,
            points: points.iter().map(|p| [p[0], p[1]]).collect(),
            closed: false,
            pen: Pen::new(color, 0.18),
            title: Some(format!("{level} m")),
        }));
        if let Some(m) = points.get(points.len() / 2) {
            items.push(Item::Text(Text {
                layer: Layer::Isoclearance,
                at: [m[0], m[1]],
                text: format!("{level}"),
                size: 2.5 * k,
                anchor: Anchor::Middle,
                bold: false,
                color,
            }));
        }
    }
    model::Drawing {
        space: model::Space::Model,
        width: (hi[0] - lo[0]).max(0.0),
        height: (hi[1] - lo[1]).max(0.0),
        line_scale: k,
        items,
    }
}

/// Dash pattern of the `k`-th weather case (k ≥ 1; case 0 is solid).
pub fn case_dash(k: usize) -> String {
    DASHES[(k.max(1) - 1) % DASHES.len()].0.to_owned()
}

/// Name of the dash pattern of the `k`-th weather case.
pub fn case_dash_name(k: usize) -> &'static str {
    DASHES[(k.max(1) - 1) % DASHES.len()].1
}

/// A string of a structure, along the route: its top and its wire point
/// (station, offset, z), its length, and whether it is a suspension
/// string (not a strain one).
#[derive(Debug, Clone, PartialEq)]
pub struct StringMark {
    /// Its label.
    pub label: String,
    /// Where it hangs from.
    pub top: [f64; 3],
    /// Its wire point.
    pub bottom: [f64; 3],
    /// Its length, m (the model's).
    pub length: f64,
    /// A suspension string.
    pub suspension: bool,
}

/// A structure along the route.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mark {
    /// Structure id.
    pub id: String,
    /// Station and offset of its position.
    pub station: f64,
    /// Offset.
    pub offset: f64,
    /// Away from the alignment (not on the run along it, such as a
    /// connection beside the line; the route's rule,
    /// `AlignmentView::away`): a sheet never ends at it, and it is drawn
    /// only within the line width ([`Options::plan_half_width`]).
    pub away: bool,
    /// Not on the route at all: a structure of the line standing within
    /// the line width beside it ([`build`]; also [`Self::away`]), such as
    /// another circuit's tower under a span. Drawn, but no span of the
    /// route's sags ends at it.
    pub beside: bool,
    /// Position in project coordinates (x, y).
    pub xy: [f64; 2],
    /// Ground (base) height.
    pub base: f64,
    /// Highest attachment height.
    pub top: f64,
    /// Attachment points: station, offset, z.
    pub attachments: Vec<[f64; 3]>,
    /// Stick drawing: polylines of (station, offset, z).
    pub sticks: Vec<Vec<[f64; 3]>>,
    /// The same stick drawing in project coordinates (x, y): the true
    /// plan's ([`template::PlanView::True`]).
    pub sticks_xy: Vec<Vec<[f64; 2]>>,
    /// Members of a type at level 2 or 3 ([`RouteDrawing::set_members`]):
    /// polylines of (station, offset, z), drawn on their own layer instead
    /// of the symbol and the stick drawing; empty at level 1 (the symbol).
    pub members: Vec<Vec<[f64; 3]>>,
    /// The same members in project coordinates (x, y).
    pub members_xy: Vec<Vec<[f64; 2]>>,
    /// The outline of a pole at level 2 or 3 ([`RouteDrawing::set_poles`]):
    /// its outer outline at each of its heights, bottom to top, closed
    /// polylines of (station, offset, z); empty without one.
    pub pole: Vec<Vec<[f64; 3]>>,
    /// The same outlines in project coordinates (x, y).
    pub pole_xy: Vec<Vec<[f64; 2]>>,
    /// Its type (and extension), if typed.
    pub type_name: Option<String>,
    /// Its type's id alone, if typed.
    pub type_id: Option<String>,
    /// Its extension, if any.
    pub extension: Option<String>,
    /// Its strings.
    pub strings: Vec<StringMark>,
}

impl Mark {
    /// Whether it is drawn with its members or its pole's outline (levels
    /// 2 and 3) instead of the symbol.
    pub fn has_body(&self) -> bool {
        !self.members.is_empty() || !self.pole.is_empty()
    }
}

/// A point of the route's alignment, by station.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentMark {
    /// Point id, e.g. `P3`.
    pub id: String,
    /// Station along the alignment, m.
    pub station: f64,
    /// The structure tied to it; `None`: a free point (an angle point
    /// without a structure), where a sheet may end too.
    pub structure: Option<String>,
}

/// Ground profile runs: (station, z) points; a run ends where there is no
/// ground.
pub type Profile = Vec<Vec<[f64; 2]>>;

/// Another version of the line drawn with the route (a project line, a
/// line file), in its role: its structures and wires near the route, along
/// the route's centreline ([`RouteDrawing::add_version`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VersionDrawing {
    /// Its name (a project line's, a line file's).
    pub name: String,
    /// Its role: a key of the template's `[roles]` (`existing`,
    /// `project`, `removal`, `decommissioned`, `other` …).
    pub role: String,
    /// Its label (legend, plan): `{name}`, `{voltage}` filled.
    pub label: String,
    /// Its structures near the route (within the line width).
    pub structures: Vec<Mark>,
    /// Its wires near the route, cut at the line width.
    pub wires: Vec<Trace>,
}

/// The stringing tension of one tension section (between two strain
/// structures) along a route: each circuit's conductors and the earth
/// wires, in the stringing weather case.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stringing {
    /// Where it starts and ends, stations, m.
    pub from: f64,
    /// Its end.
    pub to: f64,
    /// The structures at its start and its end (ids).
    pub from_structure: String,
    /// The structure at its end.
    pub to_structure: String,
    /// Per circuit (its key, [`circuit_keys`]; `None`: the earth wires):
    /// the lowest and highest horizontal tension of its wires' spans, N per
    /// subconductor.
    pub tensions: Vec<(Option<String>, f64, f64)>,
    /// The same per phase of each circuit (its phase label; the earth
    /// wires': theirs, maybe empty): (circuit, phase, lowest N, highest
    /// N), by circuit as `tensions`, then by phase.
    pub phases: Vec<(Option<String>, String, f64, f64)>,
    /// The weather case.
    pub case: String,
}

/// The circuit key of each section of `line`, by section id, as the
/// sheets' sag and stringing bands and their weather cases per circuit
/// take it: its system's name; a section without a system on a conductor
/// path that has one (a branch jumpered to a circuit) its circuit's name,
/// else the path's system; `None` for the earth wires — no system on
/// their whole conductor path, as the electrical model takes them
/// ([`Line::section_phases`]; a line whose systems do not resolve: every
/// section without a system). Before (2026-12-09, the help review's
/// fix round 9), the bands keyed every section without a system of its
/// own as the earth wires.
pub fn circuit_keys(line: &Line) -> std::collections::HashMap<String, Option<String>> {
    let phases = line.section_phases().unwrap_or_default();
    line.sections
        .iter()
        .map(|s| {
            let key = match &s.system {
                Some(system) => Some(system.clone()),
                None => phases
                    .get(&s.id)
                    .copied()
                    .flatten()
                    .and_then(|(k, _)| line.systems.get(k))
                    .map(|system| {
                        if s.circuit_name.is_empty() {
                            system.id.clone()
                        } else {
                            s.circuit_name.clone()
                        }
                    }),
            };
            (s.id.clone(), key)
        })
        .collect()
}

/// The sag of one span along a route: per circuit (its system's name, or
/// a branch's circuit: [`circuit_keys`]; `None`: the earth wires) the
/// largest sag of its wires in the span and
/// where its lowest wire is at mid-span, in the cases the wires are drawn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpanSag {
    /// Where the span starts and ends, stations, m.
    pub from: f64,
    /// Its end.
    pub to: f64,
    /// Per circuit: the largest sag, m, and the lowest mid-span point of
    /// its wires (station, z), m.
    pub sags: Vec<(Option<String>, f64, [f64; 2])>,
}

/// A circuit of the line, as the phase plan's table lists it: its
/// name (what the wires' `circuit` gives) and its system's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CircuitInfo {
    /// The circuit's name.
    pub name: String,
    /// Its system's owner (empty: not given).
    pub owner: String,
    /// Its system's number (empty: not given).
    pub number: String,
    /// Its system's nominal voltage, kV (none: earthed or no system).
    pub voltage_kv: Option<f64>,
    /// Its conductors: phases × subconductors × cable, as its first
    /// section gives them (e.g. `3×2×Aldrey 600`).
    pub conductor: String,
}

/// Drawing data of one route.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RouteDrawing {
    /// Route id.
    pub route: String,
    /// Route name.
    pub name: String,
    /// Length of the centreline, m.
    pub length: f64,
    /// The centreline in project coordinates.
    pub centreline: Vec<Point>,
    /// Structures' stationing.
    pub stations: Vec<Station>,
    /// How the stations are shown (roadmap O35): from each distance along
    /// the drawing on, the start station and equations of the alignment
    /// that begins there (one alignment: one, at 0; the profile's
    /// alignments one after the other: one each). Every station on the
    /// drawing is a distance along it; [`RouteDrawing::station_text`]
    /// writes the station shown.
    pub stationings: Vec<(f64, ohl_line::Stationing)>,
    /// Structures.
    pub structures: Vec<Mark>,
    /// Ground along the centreline.
    pub ground: Profile,
    /// Ground along side lines: offset and profile.
    pub sides: Vec<(f64, Profile)>,
    /// Wires.
    pub wires: Vec<Trace>,
    /// The line's circuits (in the order of its sections), with their
    /// systems' owner and number.
    pub circuits: Vec<CircuitInfo>,
    /// Isoclearance lines on the ground (each labelled with its
    /// clearance, coloured by it): [`RouteDrawing::set_isoclearance`].
    pub isoclearance: Vec<Trace>,
    /// Markers: station, offset, z, label.
    pub markers: Vec<([f64; 3], String)>,
    /// The alignment's points, in station order.
    pub alignment: Vec<AlignmentMark>,
    /// Other versions of the line drawn with it, each in its role.
    pub versions: Vec<VersionDrawing>,
    /// Ground clearances found by a clearance check: station, clearance m
    /// (the band row `ground_clearance`; none: empty).
    pub clearances: Vec<(f64, f64)>,
    /// Ground along the corridor's edges (offset ± its half width, right
    /// positive): drawn in the profile, each edge in its pen.
    pub corridor_ground: Vec<(f64, Profile)>,
    /// The profile's side lines when they do not run along the corridor's
    /// edges ([`Options::profile_line_mode`]): where each runs in plan and
    /// the ground under it, the template's near side first. At a distance
    /// from the axis: made by [`build`]; under the lowest arm:
    /// [`RouteDrawing::set_lowest_arm_lines`].
    pub profile_lines: Vec<SideLine>,
    /// What to say on the sheets about [`Self::profile_lines`] (no
    /// still-air case solved, no conductor counted).
    pub profile_line_notes: Vec<String>,
    /// LiDAR points within the corridor ([`RouteDrawing::set_lidar`]):
    /// (station, offset, z), class; by station.
    pub lidar: Vec<([f64; 3], u8)>,
    /// The stringing tension of each tension section along the route
    /// ([`RouteDrawing::set_stringing`]), by station.
    pub stringing: Vec<Stringing>,
    /// The sag of each span, per circuit ([`RouteDrawing::set_sags`]).
    pub sags: Vec<SpanSag>,
    /// The project's drawings near the route, straightened along it
    /// ([`RouteDrawing::add_background_drawing`]): drawn under the plan
    /// when the options ask ([`Options::plan_drawings`]).
    pub background: Arc<Vec<background::PlanDrawing>>,
    /// The project's drawings around the route for the key map, north up
    /// ([`RouteDrawing::add_key_map_drawing`]).
    pub key_background: Arc<Vec<background::KeyMapDrawing>>,
    /// The project's drawings around the route for the route and
    /// situation plans ([`RouteDrawing::add_map_drawing`]): north up, in
    /// full detail within a band along the route.
    pub map_background: Arc<Vec<background::KeyMapDrawing>>,
    /// The project's orthophotos, resampled along the route on each sheet
    /// ([`RouteDrawing::set_photo`]) when the options ask
    /// ([`Options::plan_photos`]).
    pub photo: Option<background::PlanPhoto>,
}

impl RouteDrawing {
    /// Keeps the LiDAR `points` (x, y, z, class) of `classes` within
    /// `half_width` of the route's centreline (beside it, not beyond its
    /// ends) as (station, offset, z), class, sorted by station. Nothing is
    /// thinned here: the sheets draw one dot per paper cell.
    pub fn set_lidar(
        &mut self,
        points: impl IntoIterator<Item = ([f64; 3], u8)>,
        classes: &[u8],
        half_width: f64,
    ) {
        let mut wanted = [false; 256];
        for &c in classes {
            wanted[c as usize] = true;
        }
        let centre = &self.centreline;
        if centre.len() < 2 || half_width <= 0.0 {
            self.lidar.clear();
            return;
        }
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in centre {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k] - half_width);
                hi[k] = hi[k].max(p[k] + half_width);
            }
        }
        let mut out: Vec<([f64; 3], u8)> = points
            .into_iter()
            .filter(|(p, c)| {
                wanted[*c as usize]
                    && p[0] >= lo[0]
                    && p[0] <= hi[0]
                    && p[1] >= lo[1]
                    && p[1] <= hi[1]
            })
            .filter_map(|(p, c)| {
                let (s, o) = project(centre, p);
                let back = ohl_line::route::point_at(centre, s, o);
                let beside = (back[0] - p[0]).hypot(back[1] - p[1]) < 0.01 * half_width.max(1.0);
                (o.abs() <= half_width && beside).then_some(([s, o, p[2]], c))
            })
            .collect();
        out.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        self.lidar = out;
    }
}

fn polyline_length(p: &[Point]) -> f64 {
    p.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// Ground profile along the line at `offset` from the centreline.
fn ground_profile(centre: &[Point], offset: f64, terrain: &Terrain) -> Profile {
    let mut runs: Profile = Vec::new();
    let mut start = 0.0;
    let mut last_end: Option<f64> = None;
    for w in centre.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if len == 0.0 {
            continue;
        }
        // The segment shifted sideways (right positive); at bends the side
        // lines are not joined, the station stays the centreline's.
        let (ux, uy) = ((w[1][0] - w[0][0]) / len, (w[1][1] - w[0][1]) / len);
        let shift = |p: &Point| [p[0] + uy * offset, p[1] - ux * offset];
        let (a, b) = (shift(&w[0]), shift(&w[1]));
        for run in terrain.profile(a, b) {
            let pts: Vec<[f64; 2]> = run
                .iter()
                .map(|g| [start + g.t * len, g.point[2]])
                .collect();
            let joins =
                matches!((last_end, pts.first()), (Some(e), Some(p)) if (p[0] - e).abs() < 1e-6);
            match runs.last_mut() {
                Some(r) if joins => r.extend(pts.into_iter().skip(1)),
                _ => runs.push(pts),
            }
            last_end = runs.last().and_then(|r| r.last()).map(|p| p[0]);
        }
        start += len;
    }
    runs
}

/// Structure `s` of `line` along `centre`.
fn mark_of(s: &ohl_line::Structure, centre: &[Point], away: bool) -> Mark {
    let to_route = |p: &Point| {
        let (st, o) = project(centre, *p);
        [st, o, p[2]]
    };
    let (station, offset) = project(centre, s.position);
    let position = |label: &str| {
        s.point(label)
            .map(|p| p.position)
            .or_else(|| s.wire(label).map(|w| w.position))
    };
    let strings = s
        .strings
        .iter()
        .filter_map(|st| {
            Some(StringMark {
                label: st.label.clone(),
                top: to_route(&position(&st.top)?),
                bottom: to_route(&s.wire(&st.wire)?.position),
                length: st.length,
                suspension: !st.strain,
            })
        })
        .collect();
    Mark {
        id: s.id.clone(),
        station,
        offset,
        away,
        xy: [s.position[0], s.position[1]],
        base: s.position[2],
        top: s
            .points
            .iter()
            .map(|p| p.position[2])
            .fold(s.position[2], f64::max),
        attachments: s.points.iter().map(|p| to_route(&p.position)).collect(),
        sticks: s
            .members
            .iter()
            .map(|m| m.iter().map(to_route).collect())
            .collect(),
        sticks_xy: s
            .members
            .iter()
            .map(|m| m.iter().map(|p| [p[0], p[1]]).collect())
            .collect(),
        type_name: s.structure_type.as_ref().map(|t| match &s.extension {
            Some(e) => format!("{t} {e}"),
            None => t.clone(),
        }),
        type_id: s.structure_type.clone(),
        extension: s.extension.clone(),
        strings,
        ..Mark::default()
    }
}

/// The wire of `section`'s span `points` (or a jumper's) along `centre`:
/// colour, circuit, phase, voltage and fields from the section.
fn trace_of(
    section: Option<&ohl_line::Section>,
    potentials: &std::collections::BTreeMap<String, Option<ohl_line::electrical::Potential>>,
    label: String,
    color: String,
    points: &[Point],
    centre: &[Point],
) -> Trace {
    Trace {
        label,
        color,
        points: points
            .iter()
            .map(|p| {
                let (s, o) = project(centre, *p);
                [s, o, p[2]]
            })
            .collect(),
        xy: points.iter().map(|p| [p[0], p[1]]).collect(),
        dash: None,
        case: String::new(),
        circuit: section.map_or(String::new(), |s| s.circuit_name.clone()),
        phase: section.map_or(String::new(), |s| s.phase_label.clone()),
        voltage_kv: section
            .and_then(|s| potentials.get(&s.id).cloned().flatten())
            .map(|p| p.nominal_kv),
        fields: section.map_or_else(Default::default, |s| s.fields.clone()),
    }
}

/// Collects the drawing data of `route`: structures, wires of its spans
/// and jumpers (from solved `shapes` and `jumpers`), ground profiles from
/// `terrain`, and `markers` (3D points with labels) near the route.
pub fn build(
    line: &Line,
    route: &AlignmentView,
    shapes: &[SectionShape],
    jumpers: &[JumperShape],
    terrain: Option<&Terrain>,
    markers: &[(Point, String)],
    options: &Options,
) -> Result<RouteDrawing, String> {
    let centre = route.centreline(line);
    let stations = route.stations(line).map_err(|e| e.to_string())?;
    let to_route = |p: &Point| {
        let (s, o) = project(&centre, *p);
        [s, o, p[2]]
    };
    // Within the line width beside the centreline (not beyond its ends).
    let width = options.plan_half_width;
    let within = |p: &Point| {
        let (s, o) = project(&centre, *p);
        let back = ohl_line::route::point_at(&centre, s, o);
        o.abs() <= width && (back[0] - p[0]).hypot(back[1] - p[1]) < 0.01 * width.max(1.0)
    };
    let mut structures: Vec<Mark> = route
        .structures
        .iter()
        .filter_map(|id| line.structure(id))
        .map(|s| mark_of(s, &centre, route.is_away(&s.id)))
        .collect();
    // The line's other structures within the line width: drawn too.
    structures.extend(
        line.structures
            .iter()
            .filter(|s| !route.structures.contains(&s.id) && within(&s.position))
            .map(|s| Mark {
                beside: true,
                ..mark_of(s, &centre, true)
            }),
    );
    // (Voltages are for the styles only: a line whose systems do not read
    // is drawn without them.)
    let potentials = line.potentials().unwrap_or_default();
    // Spans of the route: along its run on the alignment (consecutive,
    // or over another line's structure standing under the span), and
    // those to a structure of the route away from it (a connection beside
    // the line: projected), which do not break the run.
    let on = |s: &str| route.structures.iter().any(|x| x == s);
    let consecutive = |a: &str, b: &str| {
        route.along(line, a, b) || (on(a) && on(b) && (route.is_away(a) || route.is_away(b)))
    };
    let mut wires = Vec::new();
    for shape in shapes {
        let Some(section) = line.sections.iter().find(|s| s.id == shape.section) else {
            continue;
        };
        let color = line.section_color(section);
        for (k, span) in shape.spans.iter().enumerate() {
            let (a, b) = (
                &section.points[k].structure,
                &section.points[k + 1].structure,
            );
            // Along the route, or another span passing within the line
            // width (a crossing or a connection: cut there when shown).
            if consecutive(a, b) || span.points.iter().any(within) {
                wires.push(trace_of(
                    Some(section),
                    &potentials,
                    format!(
                        "{} span {k} ({} {})",
                        section.id, section.circuit_name, section.phase_label
                    ),
                    color.clone(),
                    &span.points,
                    &centre,
                ));
            }
        }
    }
    for j in jumpers {
        let Some(def) = line.jumpers.iter().find(|d| d.id == j.jumper) else {
            continue;
        };
        if [&def.from, &def.to]
            .into_iter()
            .flat_map(|e| line.end_structures(e))
            .any(|s| route.structures.contains(&s))
            || j.points.iter().any(within)
        {
            let section = line.jumper_section(def);
            let color = def.color.clone().unwrap_or_else(|| {
                section.map_or(ohl_line::NEUTRAL_COLOR.to_owned(), |s| {
                    line.section_color(s)
                })
            });
            wires.push(trace_of(
                section,
                &potentials,
                format!("jumper {}", j.jumper),
                color,
                &j.points,
                &centre,
            ));
        }
    }
    let ground = terrain.map_or_else(Vec::new, |t| ground_profile(&centre, 0.0, t));
    let sides = terrain.map_or_else(Vec::new, |t| {
        options
            .side_offsets
            .iter()
            .map(|&o| (o, ground_profile(&centre, o, t)))
            .collect()
    });
    // The ground along the corridor's edges: near side first.
    let mode = options.profile_line_mode();
    let corridor_ground = match (terrain, options.corridor.filter(|w| *w > 0.0)) {
        (Some(t), Some(w))
            if options.template.corridor.profile && mode == ProfileLines::Corridor =>
        {
            let near = options.template.corridor.near_offset(w);
            [near, -near]
                .into_iter()
                .map(|o| (o, ground_profile(&centre, o, t)))
                .collect()
        }
        _ => Vec::new(),
    };
    // The side lines at a distance from the axis (those under the lowest
    // arm need the wires in still air: `set_lowest_arm_lines`).
    let profile_lines = match mode {
        ProfileLines::Distance(w) if options.template.corridor.profile => {
            side_lines::at_distance(options, w, polyline_length(&centre), |o| {
                terrain.map_or_else(Vec::new, |t| ground_profile(&centre, o, t))
            })
        }
        _ => Vec::new(),
    };
    let markers = markers
        .iter()
        .map(|(p, label)| (to_route(p), label.clone()))
        .filter(|(q, _)| q[1].abs() <= options.plan_half_width.max(100.0))
        .collect();
    let mut alignment: Vec<AlignmentMark> = route
        .alignment
        .iter()
        .map(|p| AlignmentMark {
            id: p.id.clone(),
            station: project(&centre, p.position).0,
            structure: p.structure.clone(),
        })
        .collect();
    alignment.sort_by(|a, b| a.station.total_cmp(&b.station));
    let mut circuits: Vec<CircuitInfo> = Vec::new();
    // C3's question 24: each section's wire as its route's library set
    // reads it.
    let route_wires = line.route_wires();
    for (s, wire) in line.sections.iter().zip(&route_wires.sections) {
        if s.circuit_name.is_empty() || circuits.iter().any(|c| c.name == s.circuit_name) {
            continue;
        }
        let system = s
            .system
            .as_deref()
            .and_then(|id| line.systems.iter().find(|x| x.id == id));
        let mut phases: Vec<&str> = line
            .sections
            .iter()
            .filter(|x| x.circuit_name == s.circuit_name)
            .map(|x| x.phase_label.as_str())
            .collect();
        phases.sort_unstable();
        phases.dedup();
        circuits.push(CircuitInfo {
            conductor: format!("{}×{}×{}", phases.len(), s.bundle.max(1), wire),
            name: s.circuit_name.clone(),
            owner: system.map_or_else(String::new, |x| x.owner.clone()),
            number: system.map_or_else(String::new, |x| x.number.clone()),
            voltage_kv: system.map(|x| x.voltage_kv),
        });
    }
    Ok(RouteDrawing {
        route: route.id.clone(),
        name: route.name.clone(),
        length: polyline_length(&centre),
        alignment,
        centreline: centre,
        stations,
        stationings: vec![(0.0, route.stationing.clone())],
        structures,
        ground,
        sides,
        wires,
        circuits,
        isoclearance: Vec::new(),
        markers,
        versions: Vec::new(),
        clearances: Vec::new(),
        corridor_ground,
        profile_lines,
        profile_line_notes: Vec::new(),
        lidar: Vec::new(),
        stringing: Vec::new(),
        sags: Vec::new(),
        background: Arc::default(),
        key_background: Arc::default(),
        map_background: Arc::default(),
        photo: None,
    })
}

/// The highest nominal voltage of `line`'s systems, in words ("220 kV";
/// none: "").
pub fn voltage_words(line: &Line) -> String {
    let kv = line
        .systems
        .iter()
        .map(|s| s.voltage_kv)
        .fold(0.0, f64::max);
    if kv > 0.0 {
        format!("{} kV", template::format_number(kv, ""))
    } else {
        String::new()
    }
}

/// How near a version's structure or wire end must be to the project's to
/// count as the same ([`RouteDrawing::split_removed`]), m.
pub const SAME_WITHIN: f64 = 1.0;

/// The ends of wire `w` in project coordinates and height: (x, y, z) of
/// its first and last points.
fn trace_ends(w: &Trace) -> Option<[[f64; 3]; 2]> {
    let (a, b) = (w.xy.first()?, w.xy.last()?);
    let (za, zb) = (w.points.first()?[2], w.points.last()?[2]);
    Some([[a[0], a[1], za], [b[0], b[1], zb]])
}

impl RouteDrawing {
    /// Adds another version of the line (a project line, a line file)
    /// solved in `shapes` and `jumpers` — in the role `role` (a key of the
    /// template's `[roles]`), labelled `label` (`{name}` and `{voltage}`
    /// filled) — with its structures and wires within `width` m of this
    /// route's centreline (wires cut there), along it. Its weather case:
    /// `case` (its wires dashed as `dash` says, none: solid).
    #[allow(clippy::too_many_arguments)]
    pub fn add_version(
        &mut self,
        line: &Line,
        shapes: &[SectionShape],
        jumpers: &[JumperShape],
        name: &str,
        role: &str,
        label: &str,
        width: f64,
        case: (&str, Option<String>),
    ) {
        let (structures, wires) = self.near(line, shapes, jumpers, name, width, case.clone());
        let label = template::fill(label, &|n, _| match n {
            "name" => Some(name.to_owned()),
            "voltage" => Some(voltage_words(line)),
            "role" => Some(role.to_owned()),
            _ => None,
        });
        match self
            .versions
            .iter_mut()
            .find(|v| v.name == name && v.role == role)
        {
            // Another weather case of a version already drawn: its wires.
            Some(v) => v.wires.extend(wires),
            None => self.versions.push(VersionDrawing {
                name: name.to_owned(),
                role: role.to_owned(),
                label: label.trim().to_owned(),
                structures,
                wires,
            }),
        }
    }

    /// The structures and wires of `line` (solved in `shapes` and
    /// `jumpers`, weather case `case`) within `width` m of this route's
    /// centreline, along it, wires cut there ([`Self::add_version`]).
    fn near(
        &self,
        line: &Line,
        shapes: &[SectionShape],
        jumpers: &[JumperShape],
        name: &str,
        width: f64,
        case: (&str, Option<String>),
    ) -> (Vec<Mark>, Vec<Trace>) {
        let centre = self.centreline.clone();
        let near = |s: f64, o: f64| o.abs() <= width && s >= -width && s <= self.length + width;
        let potentials = line.potentials().unwrap_or_default();
        let structures: Vec<Mark> = line
            .structures
            .iter()
            .map(|s| mark_of(s, &centre, false))
            .filter(|m| near(m.station, m.offset))
            .collect();
        let mut wires = Vec::new();
        for shape in shapes {
            let Some(section) = line.sections.iter().find(|s| s.id == shape.section) else {
                continue;
            };
            let color = line.section_color(section);
            for (k, span) in shape.spans.iter().enumerate() {
                let t = trace_of(
                    Some(section),
                    &potentials,
                    format!("{name}: {} span {k}", section.id),
                    color.clone(),
                    &span.points,
                    &centre,
                );
                wires.extend(cut_trace(&t, width));
            }
        }
        for j in jumpers {
            let section = line
                .jumpers
                .iter()
                .find(|d| d.id == j.jumper)
                .and_then(|d| line.jumper_section(d));
            let t = trace_of(
                section,
                &potentials,
                format!("{name}: jumper {}", j.jumper),
                section.map_or(ohl_line::NEUTRAL_COLOR.to_owned(), |s| {
                    line.section_color(s)
                }),
                &j.points,
                &centre,
            );
            wires.extend(cut_trace(&t, width));
        }
        // Along the route only (a crossing line: where it crosses).
        wires.retain(|w| w.points.iter().any(|p| near(p[0], p[1])));
        for w in &mut wires {
            w.case = case.0.to_owned();
            w.dash = case.1.clone();
        }
        (structures, wires)
    }

    /// Splits the versions whose role names a `removed` role in the
    /// template's `[roles]` ([`template::RoleSpec::removed`]): their
    /// structures and wires the project does not keep move to a version
    /// of the same name in that role, the rest stays. The project: this
    /// line, `own` (its weather cases: name, line, shapes, jumpers), when
    /// `o.role` is `project`, and the versions in the role `project`;
    /// none, nothing is split. Kept: a structure within [`SAME_WITHIN`]
    /// of a project structure in plan and at its top; a wire whose two
    /// ends are each within it of the ends of a project wire in the same
    /// weather case (any case when the project has none of that name).
    /// Expected cost: the line's wires near the route once per case, and
    /// a comparison of every pair of wire ends (a few thousand wires: well
    /// under a second).
    pub fn split_removed(
        &mut self,
        o: &Options,
        own: &[(&str, &Line, &[SectionShape], &[JumperShape])],
    ) {
        let removed_of = |role: &str| o.template.roles.get(role).and_then(|r| r.removed.clone());
        if !self.versions.iter().any(|v| removed_of(&v.role).is_some()) {
            return;
        }
        let mut marks: Vec<[f64; 3]> = Vec::new();
        let mut ends: Vec<(String, [[f64; 3]; 2])> = Vec::new();
        if o.role.as_deref() == Some("project") {
            for (case, line, shapes, jumpers) in own {
                let (m, w) = self.near(line, shapes, jumpers, "", o.plan_half_width, (case, None));
                marks.extend(m.iter().map(|m| [m.xy[0], m.xy[1], m.top]));
                ends.extend(
                    w.iter()
                        .filter_map(|w| Some((w.case.clone(), trace_ends(w)?))),
                );
            }
        }
        for v in self.versions.iter().filter(|v| v.role == "project") {
            marks.extend(v.structures.iter().map(|m| [m.xy[0], m.xy[1], m.top]));
            ends.extend(
                v.wires
                    .iter()
                    .filter_map(|w| Some((w.case.clone(), trace_ends(w)?))),
            );
        }
        if marks.is_empty() && ends.is_empty() {
            return;
        }
        let near = |a: [f64; 3], b: [f64; 3]| {
            (a[0] - b[0]).hypot(a[1] - b[1]) <= SAME_WITHIN && (a[2] - b[2]).abs() <= SAME_WITHIN
        };
        let kept_mark = |m: &Mark| marks.iter().any(|p| near(*p, [m.xy[0], m.xy[1], m.top]));
        let kept_wire = |w: &Trace| {
            let same_case = ends.iter().any(|(c, _)| *c == w.case);
            trace_ends(w).is_none_or(|[a, b]| {
                ends.iter()
                    .filter(|(c, _)| !same_case || *c == w.case)
                    .any(|(_, [c, e])| (near(a, *c) && near(b, *e)) || (near(a, *e) && near(b, *c)))
            })
        };
        let mut gone = Vec::new();
        for v in &mut self.versions {
            let Some(to) = removed_of(&v.role) else {
                continue;
            };
            let (keep, go): (Vec<Mark>, Vec<Mark>) =
                v.structures.drain(..).partition(|m| kept_mark(m));
            v.structures = keep;
            let (keep, go_w): (Vec<Trace>, Vec<Trace>) =
                v.wires.drain(..).partition(|w| kept_wire(w));
            v.wires = keep;
            if !go.is_empty() || !go_w.is_empty() {
                gone.push(VersionDrawing {
                    name: v.name.clone(),
                    role: to,
                    label: v.label.clone(),
                    structures: go,
                    wires: go_w,
                });
            }
        }
        for g in gone {
            match self
                .versions
                .iter_mut()
                .find(|v| v.name == g.name && v.role == g.role)
            {
                Some(v) => {
                    v.structures.extend(g.structures);
                    v.wires.extend(g.wires);
                }
                None => self.versions.push(g),
            }
        }
    }

    /// Names the weather case of the wires without one (those of
    /// [`build`]): `case`.
    pub fn set_case(&mut self, case: &str) {
        for w in &mut self.wires {
            if w.case.is_empty() {
                w.case = case.to_owned();
            }
        }
    }

    /// What is drawn of it along the line with line width `width` (m, the
    /// half width [`Options::plan_half_width`]): every structure of the run
    /// along the alignment; a structure beside the line (away from the
    /// alignment, such as a connection) only when its offset is within
    /// the width; wires cut where they leave the width (the crossing
    /// interpolated); markers within it. The plan and the profile of the
    /// drawings and sheets show this; the profile's CSV and XML keep
    /// everything.
    pub fn shown(&self, width: f64) -> RouteDrawing {
        // (NaN counts as outside.)
        let within = |offset: f64| offset.abs() <= width;
        let mut d = self.clone();
        d.structures.retain(|m| !m.away || within(m.offset));
        d.markers.retain(|(p, _)| within(p[1]));
        d.wires = self
            .wires
            .iter()
            .flat_map(|w| cut_trace(w, width))
            .collect();
        d.isoclearance = self
            .isoclearance
            .iter()
            .flat_map(|w| cut_trace(w, width))
            .collect();
        for v in &mut d.versions {
            v.structures.retain(|m| within(m.offset));
            v.wires = v.wires.iter().flat_map(|w| cut_trace(w, width)).collect();
        }
        d
    }

    /// Gives it the sag of each span of `line` along the route, from its
    /// sections `shapes` (in the cases they are drawn in): per span
    /// between two structures of the route and circuit (by
    /// [`circuit_keys`]: the earth wires apart), the largest sag of the
    /// circuit's wires there ([`ohl_line::solve::SpanShape::sag`]) and the
    /// lowest of their mid-span points. Spans whose ends are not both on
    /// the route are left out.
    pub fn set_sags(&mut self, line: &Line, shapes: &[SectionShape]) {
        let keys = circuit_keys(line);
        let station: std::collections::HashMap<&str, f64> = self
            .structures
            .iter()
            .filter(|m| !m.beside)
            .map(|m| (m.id.as_str(), m.station))
            .collect();
        let sections: std::collections::HashMap<&str, &ohl_line::Section> =
            line.sections.iter().map(|s| (s.id.as_str(), s)).collect();
        let mut out: Vec<SpanSag> = Vec::new();
        for shape in shapes {
            let Some(section) = sections.get(shape.section.as_str()) else {
                continue;
            };
            for (k, span) in shape.spans.iter().enumerate() {
                let (Some(a), Some(b)) = (section.points.get(k), section.points.get(k + 1)) else {
                    continue;
                };
                let (Some(&sa), Some(&sb)) = (
                    station.get(a.structure.as_str()),
                    station.get(b.structure.as_str()),
                ) else {
                    continue;
                };
                let (from, to) = (sa.min(sb), sa.max(sb));
                if to - from < 1e-6 || !span.sag.is_finite() {
                    continue;
                }
                let mid = [0.5 * (from + to), span.mid_point[2]];
                let k = match out
                    .iter()
                    .position(|s| (s.from - from).abs() < 1e-6 && (s.to - to).abs() < 1e-6)
                {
                    Some(k) => k,
                    None => {
                        out.push(SpanSag {
                            from,
                            to,
                            sags: Vec::new(),
                        });
                        out.len() - 1
                    }
                };
                let circuit = keys.get(&section.id).cloned().flatten();
                let sags = &mut out[k].sags;
                match sags.iter_mut().find(|x| x.0 == circuit) {
                    Some(x) => {
                        x.1 = x.1.max(span.sag);
                        if mid[1] < x.2[1] {
                            x.2 = mid;
                        }
                    }
                    None => sags.push((circuit, span.sag, mid)),
                }
            }
        }
        for s in &mut out {
            // The circuits by name, the earth wires last.
            s.sags
                .sort_by(|a, b| (a.0.is_none(), &a.0).cmp(&(b.0.is_none(), &b.0)));
        }
        out.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.to.total_cmp(&b.to)));
        self.sags = out;
    }

    /// Gives it the stringing tension of each tension section of `line`
    /// along the route, from its sections `shapes` solved in weather case
    /// `case` (the stringing case): per stretch between a section's end
    /// structures, each circuit's conductors and the earth wires (by
    /// [`circuit_keys`]), the lowest and highest horizontal tension of
    /// their spans.
    pub fn set_stringing(&mut self, line: &Line, shapes: &[SectionShape], case: &str) {
        let keys = circuit_keys(line);
        let station = |id: &str| {
            self.structures
                .iter()
                .find(|m| m.id == id)
                .map(|m| m.station)
        };
        let mut out: Vec<Stringing> = Vec::new();
        for shape in shapes {
            let Some(section) = line.sections.iter().find(|s| s.id == shape.section) else {
                continue;
            };
            let (Some(a), Some(b)) = (section.points.first(), section.points.last()) else {
                continue;
            };
            let (Some(sa), Some(sb)) = (station(&a.structure), station(&b.structure)) else {
                continue;
            };
            let ((from, from_structure), (to, to_structure)) = if sa <= sb {
                ((sa, &a.structure), (sb, &b.structure))
            } else {
                ((sb, &b.structure), (sa, &a.structure))
            };
            let hs = shape
                .spans
                .iter()
                .map(|s| s.horizontal_tension)
                .filter(|h| h.is_finite());
            let (lo, hi) = hs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), h| {
                (a.min(h), b.max(h))
            });
            if !lo.is_finite() || to - from < 1e-6 {
                continue;
            }
            let circuit = keys.get(&section.id).cloned().flatten();
            let k = match out
                .iter()
                .position(|s| (s.from - from).abs() < 1e-6 && (s.to - to).abs() < 1e-6)
            {
                Some(k) => k,
                None => {
                    out.push(Stringing {
                        from,
                        to,
                        from_structure: from_structure.clone(),
                        to_structure: to_structure.clone(),
                        tensions: Vec::new(),
                        phases: Vec::new(),
                        case: case.to_owned(),
                    });
                    out.len() - 1
                }
            };
            let phase = section.phase_label.trim().to_owned();
            let p = &mut out[k].phases;
            match p.iter_mut().find(|x| x.0 == circuit && x.1 == phase) {
                Some(x) => {
                    x.2 = x.2.min(lo);
                    x.3 = x.3.max(hi);
                }
                None => p.push((circuit.clone(), phase, lo, hi)),
            }
            let t = &mut out[k].tensions;
            match t.iter_mut().find(|x| x.0 == circuit) {
                Some(x) => {
                    x.1 = x.1.min(lo);
                    x.2 = x.2.max(hi);
                }
                None => t.push((circuit, lo, hi)),
            }
        }
        for s in &mut out {
            // The circuits by name, the earth wires last; then the phases.
            s.tensions
                .sort_by(|a, b| (a.0.is_none(), &a.0).cmp(&(b.0.is_none(), &b.0)));
            s.phases
                .sort_by(|a, b| (a.0.is_none(), &a.0, &a.1).cmp(&(b.0.is_none(), &b.0, &b.1)));
        }
        out.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.to.total_cmp(&b.to)));
        self.stringing = out;
    }

    /// Gives it the isoclearance lines `lines` ((clearance m, points on
    /// the ground in project coordinates); `top`: the highest line, for
    /// the colours), along the route.
    pub fn set_isoclearance(&mut self, lines: &[(f64, Vec<Point>)], top: f64) {
        let centre = self.centreline.clone();
        self.isoclearance = lines
            .iter()
            .map(|(level, points)| {
                let (mut along, mut xy) = along(&centre, std::slice::from_ref(points));
                Trace {
                    label: format!("isoclearance {level} m"),
                    color: isoclearance_color(*level, top),
                    points: along.pop().unwrap_or_default(),
                    xy: xy.pop().unwrap_or_default(),
                    ..Trace::default()
                }
            })
            .collect();
    }

    /// Gives each structure the members `of` it returns (polylines in
    /// project coordinates, as the structure is placed; none: a type at
    /// level 1, drawn with its symbol), along the route.
    pub fn set_members(&mut self, of: impl Fn(&str) -> Option<Vec<Vec<Point>>>) {
        let centre = self.centreline.clone();
        for m in &mut self.structures {
            let lines = of(&m.id).unwrap_or_default();
            (m.members, m.members_xy) = along(&centre, &lines);
        }
    }

    /// Gives each structure the outline of its pole `of` returns (its
    /// outer outline at each height, bottom to top, closed polylines in
    /// project coordinates as the structure is placed; none: no pole at
    /// level 2 or 3), along the route. Drawn on the members' layer instead
    /// of the symbol: the silhouette by height in the profile, the outline
    /// at the ground line and at the top in the plan.
    pub fn set_poles(&mut self, of: impl Fn(&str) -> Option<Vec<Vec<Point>>>) {
        let centre = self.centreline.clone();
        for m in &mut self.structures {
            let rings = of(&m.id).unwrap_or_default();
            (m.pole, m.pole_xy) = along(&centre, &rings);
        }
    }
}

/// Polylines in project coordinates along route `centre`: (station,
/// offset, z), and (x, y).
#[allow(clippy::type_complexity)]
fn along(centre: &[Point], lines: &[Vec<Point>]) -> (Vec<Vec<[f64; 3]>>, Vec<Vec<[f64; 2]>>) {
    (
        lines
            .iter()
            .map(|l| {
                l.iter()
                    .map(|p| {
                        let (s, o) = project(centre, *p);
                        [s, o, p[2]]
                    })
                    .collect()
            })
            .collect(),
        lines
            .iter()
            .map(|l| l.iter().map(|p| [p[0], p[1]]).collect())
            .collect(),
    )
}

/// The runs of `w` within `width` of the alignment, each ending where the
/// wire crosses the edge of the width (interpolated linearly between its
/// points).
fn cut_trace(w: &Trace, width: f64) -> Vec<Trace> {
    let n = w.points.len();
    let inside = |k: usize| w.points[k][1].abs() <= width;
    if (0..n).all(inside) {
        return vec![w.clone()];
    }
    let has_xy = w.xy.len() == n;
    // The point of segment k → k + 1 at offset `edge`.
    let at_edge = |k: usize, edge: f64| -> ([f64; 3], Option<[f64; 2]>) {
        let (a, b) = (w.points[k], w.points[k + 1]);
        let t = ((edge - a[1]) / (b[1] - a[1])).clamp(0.0, 1.0);
        let p = [0, 1, 2].map(|i| a[i] + t * (b[i] - a[i]));
        let xy = has_xy.then(|| [0, 1].map(|i| w.xy[k][i] + t * (w.xy[k + 1][i] - w.xy[k][i])));
        (p, xy)
    };
    // Where segment k → k + 1 crosses the edge on the side of point `out`.
    let crossing = |k: usize, out: usize| at_edge(k, w.points[out][1].signum() * width);
    let mut runs: Vec<Trace> = Vec::new();
    let mut push = |points: Vec<[f64; 3]>, xy: Vec<[f64; 2]>| {
        if points.len() > 1 {
            runs.push(Trace {
                points,
                xy,
                ..w.clone()
            });
        }
    };
    // The run within the width so far: points, project coordinates.
    type Run = (Vec<[f64; 3]>, Vec<[f64; 2]>);
    let mut run: Option<Run> = None;
    for k in 0..n {
        if inside(k) {
            let (points, xy) = run.get_or_insert_with(|| {
                let mut start = (Vec::new(), Vec::new());
                if k > 0 {
                    // Entered the width between k − 1 and k.
                    let (p, q) = crossing(k - 1, k - 1);
                    start.0.push(p);
                    start.1.extend(q);
                }
                start
            });
            points.push(w.points[k]);
            if has_xy {
                xy.push(w.xy[k]);
            }
        } else if let Some((mut points, mut xy)) = run.take() {
            // Left it between k − 1 and k.
            let (p, q) = crossing(k - 1, k);
            points.push(p);
            xy.extend(q);
            push(points, xy);
        } else if k > 0 && !inside(k - 1) && w.points[k - 1][1] * w.points[k][1] < 0.0 {
            // Across it from one side to the other between two points.
            let (p0, q0) = crossing(k - 1, k - 1);
            let (p1, q1) = crossing(k - 1, k);
            push(vec![p0, p1], q0.into_iter().chain(q1).collect());
        }
    }
    if let Some((points, xy)) = run {
        push(points, xy);
    }
    runs
}

impl RouteDrawing {
    /// The station shown at the distance `s` along the drawing, m
    /// ([`Self::stationings`]).
    pub fn station_at(&self, s: f64) -> f64 {
        match self.stationings.iter().rev().find(|(at, _)| *at <= s) {
            Some((at, st)) => st.shown(s - at),
            None => self
                .stationings
                .first()
                .map_or(s, |(at, st)| st.shown(s - at)),
        }
    }

    /// The station shown at the distance `s` along the drawing as `km+m`
    /// ([`format_station`] of [`Self::station_at`]).
    pub fn station_text(&self, s: f64) -> String {
        format_station(self.station_at(s))
    }

    /// Where the station grid's lines go between the distances `s0` and
    /// `s1`: at every station shown that is a multiple of `step`, in each
    /// stretch of one offset (a start station, an equation: the lines at
    /// round stations shown, not at round distances).
    pub fn station_ticks(&self, s0: f64, s1: f64, step: f64) -> Vec<f64> {
        let plain = [(0.0, ohl_line::Stationing::default())];
        let pieces: &[(f64, ohl_line::Stationing)] = if self.stationings.is_empty() {
            &plain
        } else {
            &self.stationings
        };
        let mut out = Vec::new();
        if step.is_nan() || step <= 0.0 || s1 < s0 {
            return out;
        }
        for (i, (at, st)) in pieces.iter().enumerate() {
            let from = if i == 0 { f64::NEG_INFINITY } else { *at };
            let to = pieces.get(i + 1).map_or(f64::INFINITY, |p| p.0);
            for r in st.regions() {
                let lo = (r.from + at).max(from).max(s0);
                let hi = (r.to + at).min(to);
                let last = hi > s1;
                let hi = hi.min(s1);
                if lo > hi {
                    continue;
                }
                // Shown = distance − at + offset.
                let off = r.offset - at;
                let mut k = ((lo + off) / step - 1e-9).ceil();
                while out.len() < 10_000 {
                    let x = k * step - off;
                    if x > hi + 1e-9 || (!last && x >= hi - 1e-9) {
                        break;
                    }
                    out.push(x);
                    k += 1.0;
                }
            }
        }
        out
    }

    /// The distance along the drawing of the station `station` typed (on
    /// the first alignment of the drawing; [`ohl_line::Stationing::typed`]).
    pub fn typed_station(&self, station: f64) -> Result<f64, String> {
        match self.stationings.first() {
            Some((at, st)) => st.typed(station).map(|d| d + at),
            None => Ok(station),
        }
    }
}

/// Station ranges `ranges` (as typed: either end first, in any order)
/// in station order, each from its lower station; an error when two
/// overlap (touching is not: one series of sheets may end where the next
/// starts) or a station is not a number.
pub fn check_station_ranges(ranges: &[[f64; 2]]) -> Result<Vec<[f64; 2]>, String> {
    let mut all: Vec<[f64; 2]> = ranges.iter().map(|[a, b]| [a.min(*b), a.max(*b)]).collect();
    if all.iter().flatten().any(|s| !s.is_finite()) {
        return Err("a station range's station is not a number".into());
    }
    all.sort_by(|a, b| a[0].total_cmp(&b[0]));
    for w in all.windows(2) {
        if w[1][0] < w[0][1] - 1e-6 {
            return Err(format!(
                "station ranges {} – {} and {} – {} overlap: each range is its own series of \
                 sheets, so a stretch would be drawn twice (let one end where the next starts)",
                format_station(w[0][0]),
                format_station(w[0][1]),
                format_station(w[1][0]),
                format_station(w[1][1])
            ));
        }
    }
    Ok(all)
}

/// The options' station range ([`Options::stations`], stations as shown;
/// with [`Options::more_stations`] from the first range's start to the
/// last's end) as distances along drawing `d`
/// ([`RouteDrawing::typed_station`]; a station in a gap of the equations:
/// the gap's end).
pub fn station_range(d: &RouteDrawing, o: &Options) -> Option<[f64; 2]> {
    let ranges = o.station_ranges();
    let a = ranges.iter().map(|r| r[0]).reduce(f64::min)?;
    let b = ranges.iter().map(|r| r[1]).reduce(f64::max)?;
    let at = |s: f64| {
        d.typed_station(s).unwrap_or_else(|_| {
            d.stationings
                .first()
                .and_then(|(at, st)| {
                    st.regions()
                        .into_iter()
                        .find(|r| s - r.offset < r.from)
                        .map(|r| r.from + at)
                })
                .unwrap_or(s)
        })
    };
    Some([at(a), at(b)])
}

/// Station as `km+m`, e.g. `1+250.0`.
pub fn format_station(s: f64) -> String {
    // Rounded to what is shown first: 1999.96 is 2+000.0, not 1+1000.0.
    let s = (s * 10.0).round() / 10.0;
    let km = (s / 1000.0).floor();
    format!("{}+{:05.1}", km as i64, s - km * 1000.0)
}

/// A station from metres (`1250.5`) or `km+m` (`1+250.5`).
pub fn parse_station(text: &str) -> Option<f64> {
    let t = text.trim();
    let s = match t.split_once('+') {
        Some((km, m)) if !km.is_empty() => {
            km.trim().parse::<f64>().ok()? * 1000.0 + m.trim().parse::<f64>().ok()?
        }
        _ => t.parse().ok()?,
    };
    s.is_finite().then_some(s)
}

/// A scale denominator from `1:2000` or `2000` (positive).
pub fn parse_scale(text: &str) -> Option<f64> {
    let t = text.trim();
    let t = t.strip_prefix("1:").unwrap_or(t);
    let v: f64 = t.trim().parse().ok()?;
    (v.is_finite() && v > 0.0).then_some(v)
}

pub(crate) fn nice_step(range: f64, target: f64) -> f64 {
    let raw = range / target;
    let p = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * p)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * p)
}

/// A page format, mm (landscape).
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Name, e.g. `A1`.
    pub name: String,
    /// Width, mm.
    pub width: f64,
    /// Height, mm.
    pub height: f64,
}

impl Page {
    /// The page turned to portrait (its height the longer side).
    pub fn portrait(self) -> Self {
        Self {
            name: if self.name.ends_with(" portrait") {
                self.name
            } else {
                format!("{} portrait", self.name)
            },
            width: self.width.min(self.height),
            height: self.width.max(self.height),
        }
    }
}

/// A standard paper size ([`paper::PAPER_SIZES`]: ISO A and B, the
/// elongated A sizes, ANSI, ARCH) in landscape, or a custom
/// `WIDTHxHEIGHT` in mm.
pub fn page_format(name: &str) -> Option<Page> {
    if let Some(p) = paper::paper_size(name) {
        return Some(p.page());
    }
    let upper = name.to_ascii_uppercase();
    let (w, h) = upper.split_once('X')?;
    let (w, h): (f64, f64) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w > 50.0 && h > 50.0).then(|| Page {
        name: name.to_owned(),
        width: w,
        height: h,
    })
}

/// A logo for the title block.
#[derive(Debug, Clone, PartialEq)]
pub struct Logo {
    /// Image as a data URI.
    pub href: String,
    /// Width on the sheet, mm (height follows the image's proportions).
    pub width: f64,
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(BASE64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Bytes from base64 (`None`: not base64; white space ignored).
pub(crate) fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace()) {
        if c == b'=' {
            break;
        }
        let v = BASE64.iter().position(|&b| b == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

impl Logo {
    /// A logo from an SVG, PNG or JPEG file, `width` mm wide.
    pub fn from_file(path: &std::path::Path, width: f64) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let mime = match ext.as_str() {
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            _ => {
                return Err(format!(
                    "{}: logos must be SVG, PNG or JPEG",
                    path.display()
                ));
            }
        };
        Ok(Self {
            href: format!("data:{mime};base64,{}", base64(&bytes)),
            width,
        })
    }
}

/// The whole route (or the options' station range) as one continuous plan
/// and profile SVG (units mm at the given scales).
pub fn svg(d: &RouteDrawing, o: &Options) -> String {
    drawing(d, o).svg()
}

/// The whole route (or the options' station range) as one continuous
/// drawing (units mm at the given scales).
pub fn drawing(d: &RouteDrawing, o: &Options) -> model::Drawing {
    layout::continuous(d, o).0
}

/// What [`drawing`] found to warn about: elevations that overlap each
/// other or reach into the profile (kept, drawn anyway).
pub fn warnings(d: &RouteDrawing, o: &Options) -> Vec<String> {
    layout::continuous(d, o).2
}

#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
#[cfg(test)]
#[path = "lib_tests.rs"]
pub(crate) mod tests;
