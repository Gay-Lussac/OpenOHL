// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The reports' points and lines for GIS: **shapefiles** in the line's
//! coordinate system (zipped, with a `.prj` when the system is an EPSG
//! one), and **KML** in WGS84 converted from it as the line's KML export
//! does (longitude, latitude to 8 decimals, the heights kept: `absolute`,
//! not corrected to a geoid). The criteria report has no geometry.
//!
//! Layers (column names at most 10 characters, for dBASE):
//!
//! - line summary: `structures` (points: the base), `attachments`
//!   (points: the clamps as solved), `mid_points`, `low_points` (points,
//!   with the ground and the height above it) and `spans` (lines: the
//!   wire as solved), all in the summary's weather case;
//! - structure heights: `heights` (points: the base, with the top, the
//!   height and the flag) and, with the wires, `wire_heights` (points:
//!   each span's wire at its highest above the ground);
//! - clearance report: `clearance_points` (points: the wire point found)
//!   and `clearance_marks` (lines: from the wire, straight over the target
//!   for a vertical rule, to the target), the findings below their rule
//!   flagged;
//! - galloping report: `galloping_pairs` (lines: between the two wires at
//!   rest where their ellipses are nearest), those below the requirement
//!   flagged;
//! - temperature limited by the clearances: `clearance_limits` (lines: from
//!   the wire to the target where a clearance fails just above the limit),
//!   those failing at the lowest temperature flagged;
//! - wind and weight spans: `wind_weight` (points: the structures, with
//!   the largest wind span, the least and the largest weight span);
//! - departure angles: `departures` (points: the wire points, each side's
//!   largest and least angles) and `blowout` (points: where each span
//!   reaches furthest to the right and to the left of the alignment);
//! - alignment points: `alignment_points` (points) and `alignments`
//!   (lines);
//! - the vegetation check ([`vegetation_layers`]): `vegetation_points`
//!   (points: every finding, with its work site), `work_sites` (points:
//!   the middle of each), `work_site_outlines` (lines: round its points)
//!   and `questionable_trees` (points: no tree base, fall-in not checked).

use std::collections::HashMap;
use std::io::{self, Write as _};
use std::path::Path;

use ohl_clearance::work_sites::{self, Finding, Findings, SpanName, WorkSites};
use ohl_clearance::written::decimals;
use ohl_crs::{Crs, Heights as KeepHeights, Transformation};
use ohl_io::gis::{Features, Geometry, Kind, Layer, Take};
use ohl_io::tables::Cell;

use crate::heights::{Heights, flag_words};
use crate::summary::LineSummary;

/// A layer and which of its features are flagged (drawn red in KML).
#[derive(Debug, Clone, PartialEq)]
pub struct ReportLayer {
    /// The layer.
    pub layer: Layer,
    /// Per feature: flagged.
    pub flagged: Vec<bool>,
}

impl ReportLayer {
    fn new(name: &'static str, columns: Vec<(&'static str, Kind)>) -> Self {
        Self {
            layer: Layer {
                name,
                columns,
                features: Vec::new(),
            },
            flagged: Vec::new(),
        }
    }

    fn push(&mut self, g: Geometry, cells: Vec<Cell>, flag: bool) {
        self.layer.features.push((g, cells));
        self.flagged.push(flag);
    }
}

impl Features for ReportLayer {
    fn name(&self) -> &'static str {
        self.layer.name
    }
    fn columns(&self) -> &[(&'static str, Kind)] {
        &self.layer.columns
    }
    fn count(&self) -> usize {
        self.layer.features.len()
    }
    fn each(&self, _: bool, take: &mut Take<'_>) -> io::Result<()> {
        (self.layer.features.iter().zip(&self.flagged)).try_for_each(|((g, c), f)| take(g, c, *f))
    }
}

/// `l` with its features held.
pub(crate) fn held(l: &dyn Features) -> ReportLayer {
    let mut out = ReportLayer::new(l.name(), l.columns().to_vec());
    l.each(true, &mut |g, c, f| {
        out.push(g.clone(), c.to_vec(), f);
        Ok(())
    })
    .expect("nothing is written");
    out
}

/// The layers of a report as its files are written.
pub type Written<'a> = Vec<Box<dyn Features + 'a>>;

/// What layers are read from when a file of them is written.
pub trait Source {
    /// The layers, the same each time.
    fn layers(&self) -> Written<'_>;
}

/// The layers of a report: held, or read when a file of them is written.
#[derive(Clone)]
pub enum Layers {
    /// Held.
    Held(Vec<ReportLayer>),
    /// Each feature made when it is written (a report of millions of
    /// points: some 600 bytes each, held).
    Read(std::sync::Arc<dyn Source + Send + Sync>),
}

impl Layers {
    /// Them, held.
    pub fn get(&self) -> std::borrow::Cow<'_, [ReportLayer]> {
        match self {
            Self::Held(l) => l.into(),
            Self::Read(from) => from
                .layers()
                .iter()
                .map(|l| held(&**l))
                .collect::<Vec<_>>()
                .into(),
        }
    }

    /// Them, for [`write_kml`] and [`write_shapefiles`].
    pub fn written(&self) -> Written<'_> {
        match self {
            Self::Held(l) => as_written(l),
            Self::Read(from) => from.layers(),
        }
    }
}

fn as_written(layers: &[ReportLayer]) -> Written<'_> {
    layers.iter().map(|l| Box::new(l) as Box<_>).collect()
}

impl From<Vec<ReportLayer>> for Layers {
    fn from(l: Vec<ReportLayer>) -> Self {
        Self::Held(l)
    }
}

impl std::fmt::Debug for Layers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Held(l) => f.debug_tuple("Held").field(l).finish(),
            Self::Read(_) => f.write_str("Read"),
        }
    }
}

/// The line summary's layers (the spans' only with a weather case).
pub fn summary_layers(s: &LineSummary) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let mut structures = ReportLayer::new(
        "structures",
        vec![
            ("id", Text),
            ("type", Text),
            ("extension", Text),
            ("ground_m", Number),
            ("routes", Text),
        ],
    );
    for r in &s.structures {
        structures.push(
            Geometry::Point(r.position),
            vec![
                r.id.as_str().into(),
                r.structure_type.as_str().into(),
                r.extension.as_str().into(),
                r.ground.into(),
                r.routes.as_str().into(),
            ],
            false,
        );
    }
    let mut out = vec![structures];
    if s.case.is_none() {
        return out;
    }
    let case = s.case.as_ref().map_or("", |c| c.0.as_str());
    let head = || {
        vec![
            ("section", Text),
            ("span", Number),
            ("from", Text),
            ("to", Text),
            ("circuit", Text),
            ("phase", Text),
            ("state", Text),
            ("case", Text),
        ]
    };
    let cells = |r: &crate::summary::SpanRow| -> Vec<Cell> {
        vec![
            r.section.as_str().into(),
            r.span.into(),
            r.from.as_str().into(),
            r.to.as_str().into(),
            r.circuit.as_str().into(),
            r.phase.as_str().into(),
            r.state.as_str().into(),
            case.into(),
        ]
    };
    let mut attachments = ReportLayer::new("attachments", {
        let mut c = head();
        c.extend([("end", Text), ("ground_m", Number), ("above_m", Number)]);
        c
    });
    let mut mids = ReportLayer::new("mid_points", {
        let mut c = head();
        c.extend([("ground_m", Number), ("above_m", Number)]);
        c
    });
    let mut lows = ReportLayer::new("low_points", {
        let mut c = head();
        c.extend([("ground_m", Number), ("above_m", Number), ("sag_m", Number)]);
        c
    });
    let mut spans = ReportLayer::new("spans", {
        let mut c = head();
        c.extend([
            ("sag_m", Number),
            ("h_tens_n", Number),
            ("max_tens_n", Number),
        ]);
        c
    });
    for r in &s.spans {
        let above = |p: ohl_line::Point, g: Option<f64>| g.map(|g| p[2] - g);
        for (k, end) in ["back", "ahead"].into_iter().enumerate() {
            let p = r.attachments[k];
            let mut c = cells(r);
            c.extend([end.into(), r.ground[k].into(), above(p, r.ground[k]).into()]);
            attachments.push(Geometry::Point(p), c, false);
        }
        let mut c = cells(r);
        c.extend([r.ground[2].into(), above(r.mid, r.ground[2]).into()]);
        mids.push(Geometry::Point(r.mid), c, false);
        let mut c = cells(r);
        c.extend([
            r.ground[3].into(),
            above(r.low, r.ground[3]).into(),
            r.sag.into(),
        ]);
        lows.push(Geometry::Point(r.low), c, false);
        let mut c = cells(r);
        c.extend([
            r.sag.into(),
            r.horizontal_tension.into(),
            r.max_tension.into(),
        ]);
        spans.push(Geometry::Line(r.wire.clone()), c, false);
    }
    out.extend([attachments, mids, lows, spans]);
    out
}

/// The structure heights' layer.
pub fn heights_layers(h: &Heights) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let named = crate::heights::names_the_highest(h);
    let mut columns = vec![
        ("id", Text),
        ("type", Text),
        ("extension", Text),
        ("ground_m", Number),
        ("top_m", Number),
        ("height_m", Number),
        ("limit_m", Number),
        ("above", Text),
    ];
    if named {
        columns.push(("highest", Text));
    }
    let mut l = ReportLayer::new("heights", columns);
    for r in &h.rows {
        let mut cells: Vec<Cell> = vec![
            r.id.as_str().into(),
            r.structure_type.as_str().into(),
            r.extension.as_str().into(),
            r.ground.into(),
            r.top.into(),
            r.height.into(),
            h.limit.into(),
            flag_words(r.above).into(),
        ];
        if named {
            cells.push(r.highest.as_deref().unwrap_or("structure").into());
        }
        l.push(Geometry::Point(r.position), cells, r.above == Some(true));
    }
    if h.wire_case.is_none() {
        return vec![l];
    }
    let case = h.wire_case.as_deref().unwrap_or_default();
    let mut w = ReportLayer::new(
        "wire_heights",
        vec![
            ("section", Text),
            ("span", Number),
            ("from", Text),
            ("to", Text),
            ("circuit", Text),
            ("phase", Text),
            ("case", Text),
            ("ground_m", Number),
            ("height_m", Number),
            ("limit_m", Number),
            ("above", Text),
        ],
    );
    for r in &h.wires {
        w.push(
            Geometry::Point(r.point),
            vec![
                r.section.as_str().into(),
                (r.span + 1).into(),
                r.from.as_str().into(),
                r.to.as_str().into(),
                r.circuit.as_str().into(),
                r.phase.as_str().into(),
                case.into(),
                r.ground.into(),
                r.height.into(),
                h.limit.into(),
                flag_words(r.above).into(),
            ],
            r.above == Some(true),
        );
    }
    vec![l, w]
}

/// The wind and weight spans' layer: one point per structure.
pub fn span_layers(w: &crate::span_report::WindWeight) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let mut l = ReportLayer::new(
        "wind_weight",
        vec![
            ("id", Text),
            ("type", Text),
            ("wind_m", Number),
            ("wind_in", Text),
            ("least_m", Number),
            ("least_in", Text),
            ("largest_m", Number),
            ("largest_in", Text),
        ],
    );
    for s in &w.structures {
        let mut cells: Vec<Cell> = vec![
            s.structure.as_str().into(),
            s.structure_type.as_str().into(),
        ];
        for g in [s.wind, s.least, s.largest] {
            cells.push(g.map(|g| g.0).into());
            let case = g.and_then(|g| w.rows.get(g.1)).map_or(String::new(), |r| {
                format!("{}, {}", r.case, r.condition.words())
            });
            cells.push(case.into());
        }
        l.push(
            Geometry::Point(s.position),
            cells,
            s.least.is_some_and(|(v, _)| v < 0.0),
        );
    }
    vec![l]
}

/// The departure angles' and the blowout's layers.
pub fn departure_layers(
    line: &ohl_line::Line,
    d: &crate::departure::Departure,
) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let mut l = ReportLayer::new(
        "departures",
        vec![
            ("id", Text),
            ("section", Text),
            ("circuit", Text),
            ("phase", Text),
            ("side", Text),
            ("vert_max", Number),
            ("vert_min", Number),
            ("hor_right", Number),
            ("hor_left", Number),
            ("turned", Number),
        ],
    );
    for (at, side, values) in crate::departure::largest(line, d) {
        let Some(s) = line.section_by_id(at.0) else {
            continue;
        };
        let Some(w) = s.points.get(at.1).and_then(|p| line.wire_point(p)) else {
            continue;
        };
        let mut cells: Vec<Cell> = vec![
            s.points[at.1].structure.as_str().into(),
            s.id.as_str().into(),
            s.circuit_name.as_str().into(),
            s.phase_label.as_str().into(),
            side.into(),
        ];
        cells.extend(values.into_iter().map(Cell::from));
        l.push(Geometry::Point(w.position), cells, false);
    }
    let mut b = ReportLayer::new(
        "blowout",
        vec![
            ("section", Text),
            ("span", Number),
            ("from", Text),
            ("to", Text),
            ("side", Text),
            ("offset_m", Number),
            ("case", Text),
            ("wind", Text),
        ],
    );
    for s in crate::departure::largest_blowout(line, d) {
        let [from, to] = line.span_structures(s.section, s.span);
        for (side, (v, p), r) in [
            ("right", s.right.right, s.right),
            ("left", s.left.left, s.left),
        ] {
            b.push(
                Geometry::Point(p),
                vec![
                    s.section.into(),
                    (s.span + 1).into(),
                    from.as_str().into(),
                    to.as_str().into(),
                    side.into(),
                    v.into(),
                    r.case.as_str().into(),
                    r.wind.into(),
                ],
                false,
            );
        }
    }
    vec![l, b]
}

/// The material's layer: a point per structure, flagged where something is
/// not counted.
pub fn material_layers(m: &crate::material::Material) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let mut l = ReportLayer::new(
        "material",
        vec![
            ("id", Text),
            ("type", Text),
            ("extension", Text),
            ("routes", Text),
            ("parts", Number),
            ("mass_kg", Number),
        ],
    );
    for s in &m.structures {
        l.push(
            Geometry::Point(s.position),
            vec![
                s.structure.as_str().into(),
                s.structure_type.as_str().into(),
                s.extension.as_str().into(),
                s.routes.join("; ").into(),
                s.parts.len().into(),
                s.mass().0.into(),
            ],
            !s.not_counted.is_empty(),
        );
    }
    vec![l]
}

/// The structure loads' layer: a point per load, where it acts.
pub fn structure_load_layers(
    found: &[crate::structure_loads::OfStructure<'_>],
) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let mut l = ReportLayer::new(
        "structure_loads",
        vec![
            ("structure", Text),
            ("load_case", Text),
            ("under", Text),
            ("point", Text),
            ("sections", Text),
            ("trans_kN", Number),
            ("long_kN", Number),
            ("vert_kN", Number),
            ("f_trans_kN", Number),
            ("f_long_kN", Number),
            ("f_vert_kN", Number),
            ("missing", Text),
        ],
    );
    for s in found {
        for c in &s.cases {
            for load in &c.loads {
                let mut cells: Vec<Cell> = vec![
                    s.structure.id.as_str().into(),
                    c.case.case.name.as_str().into(),
                    c.under.unwrap_or_default().into(),
                    load.label.as_str().into(),
                    load.sections.join("; ").into(),
                ];
                cells.extend(
                    (load.local.iter().chain(&load.factored)).map(|v| Cell::from(v / 1000.0)),
                );
                cells.push(c.missing.join("; ").into());
                l.push(Geometry::Point(load.at), cells, !c.missing.is_empty());
            }
        }
    }
    vec![l]
}

/// The alignments' layers: their points, and their lines.
pub fn alignment_layers(a: &crate::alignment_points::AlignmentPoints) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let mut points = ReportLayer::new(
        "alignment_points",
        vec![
            ("alignment", Text),
            ("route", Text),
            ("point", Text),
            ("station_m", Number),
            ("dist_m", Number),
            ("angle_deg", Number),
            ("bearing", Number),
            ("length_m", Number),
            ("structure", Text),
        ],
    );
    let mut lines = ReportLayer::new(
        "alignments",
        vec![("alignment", Text), ("route", Text), ("length_m", Number)],
    );
    for x in &a.alignments {
        for p in &x.points {
            points.push(
                Geometry::Point(p.position),
                vec![
                    x.name.as_str().into(),
                    x.route.as_str().into(),
                    p.id.as_str().into(),
                    p.station.into(),
                    p.distance.into(),
                    p.angle.into(),
                    p.bearing.into(),
                    p.length.into(),
                    p.structure.as_deref().unwrap_or_default().into(),
                ],
                false,
            );
        }
        if x.points.len() > 1 {
            lines.push(
                Geometry::Line(x.points.iter().map(|p| p.position).collect()),
                vec![
                    x.name.as_str().into(),
                    x.route.as_str().into(),
                    x.length.into(),
                ],
                false,
            );
        }
    }
    vec![points, lines]
}

/// The clearance report's layers: its findings' wire points and the
/// segments measured (those below their rule flagged).
pub fn clearance_layers(rows: &[crate::clearances::Row]) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let columns = || {
        vec![
            ("drawing", Number),
            ("status", Text),
            ("rule", Text),
            ("section", Text),
            ("span", Number),
            ("from", Text),
            ("to", Text),
            ("case", Text),
            ("wind", Text),
            ("target", Text),
            ("found_m", Number),
            ("req_m", Number),
            ("margin_m", Number),
        ]
    };
    let mut points = ReportLayer::new("clearance_points", columns());
    let mut marks = ReportLayer::new("clearance_marks", columns());
    for r in rows {
        let cells = || -> Vec<Cell> {
            vec![
                r.drawing.map(|k| k as f64).into(),
                if r.below { "below" } else { "lowest" }.into(),
                r.rule.as_str().into(),
                r.section.as_str().into(),
                (r.span_index + 1).into(),
                r.from.as_str().into(),
                r.to.as_str().into(),
                r.case.as_str().into(),
                r.position.as_str().into(),
                r.target.as_str().into(),
                r.found.into(),
                r.required.into(),
                r.margin().into(),
            ]
        };
        points.push(Geometry::Point(r.wire), cells(), r.below);
        marks.push(Geometry::Line(vec![r.drawn.0, r.drawn.1]), cells(), r.below);
    }
    vec![points, marks]
}

/// The wire clearance report's findings: each wire point found, and the
/// distance drawn to its target (O34 part 3).
pub fn wire_clearance_layers(rows: &[crate::wire_clearances::Row]) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let columns = || {
        vec![
            ("drawing", Number),
            ("rule", Text),
            ("measure", Text),
            ("wire", Text),
            ("from", Text),
            ("to", Text),
            ("target", Text),
            ("case", Text),
            ("found_m", Number),
            ("req_m", Number),
            ("margin_m", Number),
        ]
    };
    let mut points = ReportLayer::new("wire_clearance_points", columns());
    let mut marks = ReportLayer::new("wire_clearance_marks", columns());
    for r in rows {
        let cells = || -> Vec<Cell> {
            vec![
                r.drawing.map(|k| k as f64).into(),
                r.rule.as_str().into(),
                r.measure.as_str().into(),
                r.wire.as_str().into(),
                r.from.as_str().into(),
                r.to.as_str().into(),
                r.target.as_str().into(),
                r.case.as_str().into(),
                r.found.into(),
                r.required.into(),
                r.margin().into(),
            ]
        };
        let below = r.found < r.required;
        points.push(Geometry::Point(r.at), cells(), below);
        marks.push(Geometry::Line(vec![r.at, r.target_point]), cells(), below);
    }
    vec![points, marks]
}

/// The galloping report's pairs: where the two ellipses are nearest, the
/// line between the two wires at rest (O34 part 8).
pub fn galloping_layers(rows: &[crate::galloping::Row<'_>]) -> Vec<ReportLayer> {
    use crate::wire_clearances::wire_name;
    use Kind::{Number, Text};
    let mut out = ReportLayer::new(
        "galloping_pairs",
        vec![
            ("drawing", Number),
            ("case", Text),
            ("method", Text),
            ("wire", Text),
            ("other", Text),
            ("dist_m", Number),
            ("req_m", Number),
            ("margin_m", Number),
            ("along_pct", Number),
        ],
    );
    for r in rows {
        let p = r.pair;
        out.push(
            Geometry::Line(p.rest.to_vec()),
            vec![
                r.drawing.map(|k| k as f64).into(),
                r.case.into(),
                p.method.as_str().into(),
                wire_name(&p.a).as_str().into(),
                wire_name(&p.b).as_str().into(),
                p.distance.into(),
                p.required.into(),
                p.required.map(|q| p.distance - q).into(),
                (p.at * 100.0).into(),
            ],
            p.short(),
        );
    }
    vec![out]
}

/// The temperatures limited by the clearances: per section the line from the
/// wire to the target of the clearance that fails just above its limit (O34
/// part 9; a section above the range has none).
pub fn thermal_limit_layers(inp: &crate::thermal_limit::Inputs<'_>) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let mut out = ReportLayer::new(
        "clearance_limits",
        vec![
            ("section", Text),
            ("limit_c", Number),
            ("rule", Text),
            ("span", Number),
            ("measure", Text),
            ("found_m", Number),
            ("req_m", Number),
            ("found_at_c", Number),
        ],
    );
    for l in inp.limits {
        let Some(g) = &l.governing else { continue };
        out.push(
            Geometry::Line(vec![g.at, g.target]),
            vec![
                l.section.as_str().into(),
                crate::thermal_limit::temperature(l, inp.options).into(),
                g.rule.as_str().into(),
                (g.span + 1).into(),
                g.measure.into(),
                g.clearance.into(),
                g.required.into(),
                g.temperature.into(),
            ],
            l.result == Ok(ohl_thermal::limit::Limit::BelowRange),
        );
    }
    vec![out]
}

/// The internal clearance report's rows: each part's point found, and the
/// distance drawn to the structure (O34 part 3).
pub fn internal_layers(inp: &crate::internal::Inputs<'_>) -> Vec<ReportLayer> {
    use Kind::{Number, Text};
    let columns = || {
        vec![
            ("drawing", Number),
            ("status", Text),
            ("rule", Text),
            ("case", Text),
            ("structure", Text),
            ("part", Text),
            ("nearest", Text),
            ("found_m", Number),
            ("req_m", Number),
            ("margin_m", Number),
        ]
    };
    let mut points = ReportLayer::new("internal_points", columns());
    let mut marks = ReportLayer::new("internal_marks", columns());
    let drawings = crate::internal::drawings(inp);
    for (r, d) in inp.report.rows.iter().zip(&drawings) {
        let rule = inp
            .rules
            .get(r.rule)
            .map_or(String::new(), ohl_clearance::internal::InternalRule::label);
        let part = r.part.to_string();
        let against = r.against();
        let cells = || -> Vec<Cell> {
            vec![
                d.map(|(k, _)| k as f64).into(),
                if r.pass() { "keeps" } else { "below" }.into(),
                rule.as_str().into(),
                r.case.as_str().into(),
                r.structure.as_str().into(),
                part.as_str().into(),
                against.as_str().into(),
                r.distance.into(),
                r.required.into(),
                (r.distance - r.required).into(),
            ]
        };
        points.push(Geometry::Point(r.at), cells(), !r.pass());
        marks.push(Geometry::Line(vec![r.at, r.on_member]), cells(), !r.pass());
    }
    vec![points, marks]
}

/// A section that a check ended early had not checked whole
/// (2026-12-29): nothing of it is in the results.
#[derive(Debug, Clone, PartialEq)]
pub struct Unchecked {
    /// Its id.
    pub section: String,
    /// Points already found too near it when the check ended.
    pub found: u64,
    /// Its structures' places, in order.
    pub along: Vec<ohl_line::Point>,
}

impl Unchecked {
    /// Those of `sections` (the id, the points found) with their places in
    /// `line`.
    pub fn of(line: &ohl_line::Line, sections: &[(String, u64)]) -> Vec<Self> {
        let at: HashMap<&str, ohl_line::Point> = (line.structures.iter())
            .map(|s| (s.id.as_str(), s.position))
            .collect();
        let by_id: HashMap<&str, &ohl_line::Section> =
            (line.sections.iter()).map(|s| (s.id.as_str(), s)).collect();
        (sections.iter())
            .map(|(section, found)| Self {
                section: section.clone(),
                found: *found,
                along: (by_id.get(section.as_str()).into_iter())
                    .flat_map(|s| &s.points)
                    .filter_map(|p| at.get(p.structure.as_str()).copied())
                    .collect(),
            })
            .collect()
    }
}

/// The layer `sections_not_checked` (only where a check ended early).
fn unchecked_layer(sections: &[Unchecked]) -> ReportLayer {
    use Kind::{Number, Text};
    let mut out = ReportLayer::new(
        "sections_not_checked",
        vec![("what", Text), ("section", Text), ("found", Number)],
    );
    for s in sections {
        let g = match s.along.as_slice() {
            [] => continue,
            [one] => Geometry::Point(*one),
            _ => Geometry::Line(s.along.clone()),
        };
        let found = Cell::from(s.found as usize);
        let what = ohl_document::NOT_CHECKED.into();
        out.push(g, vec![what, s.section.as_str().into(), found], true);
    }
    out
}

/// What the vegetation check found, for maps ([`vegetation_layers`]).
#[derive(Clone, Copy)]
pub struct Vegetation<'a> {
    /// The findings.
    pub findings: &'a dyn Findings,
    /// Their work sites ([`ohl_clearance::work_sites::work_sites`]).
    pub sites: &'a WorkSites,
    /// The names of the spans the findings are numbered by.
    pub names: &'a [SpanName],
    /// The questionable points listed: the point, its class, why it has no
    /// tree base.
    pub questionable: &'a [(ohl_line::Point, u8, String)],
    /// The sections not checked, where the check ended early.
    pub unchecked: &'a [Unchecked],
}

/// The layer `vegetation_points`: every finding by site, the worst first,
/// each made from the findings when it is written.
struct VegetationPoints<'a>(Vegetation<'a>);

impl Features for VegetationPoints<'_> {
    fn name(&self) -> &'static str {
        "vegetation_points"
    }

    fn columns(&self) -> &[(&'static str, Kind)] {
        use Kind::{Number, Text};
        &[
            ("kind", Text),
            ("site", Number),
            ("class", Number),
            ("section", Text),
            ("span", Number),
            ("from", Text),
            ("to", Text),
            ("grow_m", Number),
            ("fall_m", Number),
        ]
    }

    fn count(&self) -> usize {
        let known = self.0.findings.count();
        (self.0.sites.sites.iter().flat_map(|s| &s.findings))
            .filter(|&&i| i < known)
            .count()
    }

    fn each(&self, cells: bool, take: &mut Take<'_>) -> io::Result<()> {
        let v = &self.0;
        let none = SpanName::default();
        for (k, s) in v.sites.sites.iter().enumerate() {
            for f in s.findings.iter().filter_map(|&i| v.findings.get(i)) {
                let at = Geometry::Point(f.point);
                if !cells {
                    take(&at, &[], true)?;
                    continue;
                }
                let name = v.names.get(f.span as usize).unwrap_or(&none);
                let cells = [
                    f.kind().into(),
                    (k + 1).into(),
                    usize::from(f.class).into(),
                    name.section.as_str().into(),
                    (name.span + 1).into(),
                    name.structures[0].as_str().into(),
                    name.structures[1].as_str().into(),
                    f.grow.into(),
                    f.fall.into(),
                ];
                take(&at, &cells, true)?;
            }
        }
        Ok(())
    }
}

/// The vegetation check's layers (2026-12-25): every finding (flagged),
/// every work site with its spans, size, counts and worst margins — its
/// middle at the height of its lowest finding, and the outline of its
/// points where it has more than one place —, and the questionable trees;
/// where the check ended early the sections not checked, before the others.
/// The findings are read as they are written, not held as features.
pub fn vegetation_layers<'a>(v: &Vegetation<'a>) -> Written<'a> {
    let mut out: Written<'a> = Vec::new();
    if !v.unchecked.is_empty() {
        out.push(Box::new(unchecked_layer(v.unchecked)));
    }
    out.push(Box::new(VegetationPoints(*v)));
    out.extend(
        sites_and_trees(v)
            .into_iter()
            .map(|l| Box::new(l) as Box<_>),
    );
    out
}

/// The work sites, their outlines and the questionable trees.
fn sites_and_trees(v: &Vegetation<'_>) -> [ReportLayer; 3] {
    use Kind::{Number, Text};
    let columns = || {
        vec![
            ("what", Text),
            ("site", Number),
            ("points", Number),
            ("grow_in", Number),
            ("fall_in", Number),
            ("grow_m", Number),
            ("fall_m", Number),
            ("length_m", Number),
            ("width_m", Number),
            ("area_m2", Number),
            ("spans", Text),
        ]
    };
    let mut middles = ReportLayer::new("work_sites", columns());
    let mut outlines = ReportLayer::new("work_site_outlines", columns());
    for (k, s) in v.sites.sites.iter().enumerate() {
        let margin = |i: Option<usize>, of: fn(&Finding) -> Option<f64>| -> Cell {
            i.and_then(|i| v.findings.get(i))
                .and_then(|f| of(&f))
                .into()
        };
        let cells = || -> Vec<Cell> {
            vec![
                "work site".into(),
                (k + 1).into(),
                s.points.into(),
                s.grow_in.into(),
                s.fall_in.into(),
                margin(s.worst_grow, |f| f.grow),
                margin(s.worst_fall, |f| f.fall),
                s.length.into(),
                s.width.into(),
                s.area.into(),
                work_sites::spans_words(s, v.names).into(),
            ]
        };
        let at = |p: [f64; 2]| [p[0], p[1], s.heights[0]];
        middles.push(Geometry::Point(at(s.centre)), cells(), false);
        if s.outline.len() > 1 {
            let mut ring: Vec<ohl_line::Point> = s.outline.iter().map(|p| at(*p)).collect();
            if ring.len() > 2 {
                ring.push(ring[0]);
            }
            outlines.push(Geometry::Line(ring), cells(), false);
        }
    }
    let mut questionable = ReportLayer::new(
        "questionable_trees",
        vec![
            ("what", Text),
            ("number", Number),
            ("class", Number),
            ("why", Text),
        ],
    );
    for (k, (p, class, why)) in v.questionable.iter().enumerate() {
        questionable.push(
            Geometry::Point(*p),
            vec![
                "fall-in not checked".into(),
                (k + 1).into(),
                usize::from(*class).into(),
                why.as_str().into(),
            ],
            false,
        );
    }
    [middles, outlines, questionable]
}

/// The layers as zipped shapefiles (`<layer>.shp`, `.shx`, `.dbf`,
/// `.cpg`, and `.prj` when `crs` is an EPSG system), in the line's
/// coordinates.
pub fn shapefiles(layers: &[ReportLayer], crs: &str) -> Result<Vec<u8>, String> {
    Ok(zipped(io::Cursor::new(Vec::new()), &as_written(layers), crs)?.into_inner())
}

/// [`shapefiles`] into `out`, a feature at a time.
fn zipped<W: io::Write + io::Seek>(out: W, layers: &Written<'_>, crs: &str) -> Result<W, String> {
    let layers: Vec<&dyn Features> = layers.iter().map(|l| &**l as _).collect();
    ohl_io::shapefile::write_zip(out, &layers, ohl_io::safety_volume::prj(crs))
}

/// Writes [`shapefiles`] to `path`, a feature at a time (2026-12-28): the
/// file takes its name once it is whole.
pub fn write_shapefiles(path: &Path, layers: &Written<'_>, crs: &str) -> Result<(), String> {
    whole_file(path, |out| zipped(out, layers, crs).map(|_| ()))
}

/// Writes [`kml`] to `path`, a feature at a time (2026-12-28): the file
/// takes its name once it is whole.
pub fn write_kml(
    path: &Path,
    layers: &Written<'_>,
    crs: &str,
    name: &str,
    description: &str,
) -> Result<(), String> {
    let to = to_wgs84(crs)?;
    whole_file(path, |out| {
        placemarks(out, layers, &to, name, description).map_err(|e| e.to_string())
    })
}

/// What a file is written to.
trait Out: io::Write + io::Seek {}
impl<T: io::Write + io::Seek> Out for T {}

/// Writes a file: into one beside it, which takes its name once it is
/// whole (what is at `path` stays when it cannot be written).
fn whole_file(
    path: &Path,
    write: impl FnOnce(&mut dyn Out) -> Result<(), String>,
) -> Result<(), String> {
    let at = |p: &Path, e: io::Error| format!("{}: {e}", p.display());
    // (The file a link names, not the link.)
    let path = &path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let old = std::fs::metadata(path).ok();
    if old.as_ref().is_some_and(|m| !m.is_file()) {
        // A pipe or a device: it can only be written from its beginning.
        let mut all = io::Cursor::new(Vec::new());
        write(&mut all)?;
        return std::fs::write(path, all.into_inner()).map_err(|e| at(path, e));
    }
    let mut beside = path.as_os_str().to_owned();
    beside.push(format!(".{}.part", std::process::id()));
    let beside = Path::new(&beside);
    let file = std::fs::File::create(beside).map_err(|e| at(beside, e))?;
    let mut out = io::BufWriter::with_capacity(1 << 20, file);
    let done = write(&mut out)
        .and_then(|()| out.flush().map_err(|e| at(beside, e)))
        .and_then(|()| {
            if let Some(m) = old {
                std::fs::set_permissions(beside, m.permissions()).map_err(|e| at(beside, e))?;
            }
            std::fs::rename(beside, path).map_err(|e| at(path, e))
        });
    if done.is_err() {
        let _ = std::fs::remove_file(beside);
    }
    done
}

/// XML-escaped `s`.
fn xml(s: &str) -> String {
    ohl_document::esc(s)
}

/// The digits after the point of a KML value, at most (zeros at its end are
/// not written).
const KML_DIGITS: usize = 4;

/// The digits at most of each of `cells` in a KML file: [`KML_DIGITS`], and
/// as many as show that a feature fails, in the distance found and the one
/// required, in a margin, in a height above its limit (2027-01-01;
/// [`decimals`]). A shapefile always has six.
fn kml_digits(columns: &[(&'static str, Kind)], cells: &[Cell]) -> Vec<usize> {
    let place = |name: &str| columns.iter().position(|c| c.0 == name);
    let number = |k: Option<usize>| match cells.get(k?) {
        Some(Cell::Number(x)) => Some(*x),
        _ => None,
    };
    let mut out = vec![KML_DIGITS; cells.len()];
    // (The one that fails by being smaller first.)
    for (less, more) in [
        ("found_m", "req_m"),
        ("dist_m", "req_m"),
        ("limit_m", "height_m"),
    ] {
        let at = [place(less), place(more)];
        if let [Some(a), Some(b)] = at.map(number) {
            for k in at.into_iter().flatten() {
                out[k] = decimals(a, b, KML_DIGITS);
            }
        }
    }
    for name in ["margin_m", "grow_m", "fall_m"] {
        let at = place(name);
        if let (Some(k), Some(m)) = (at, number(at)) {
            out[k] = decimals(m, 0.0, KML_DIGITS);
        }
    }
    out
}

/// A cell in words, a number with at most `digits`.
fn cell_words(c: &Cell, digits: usize) -> String {
    match c {
        Cell::Text(t) => t.clone(),
        Cell::Number(x) => {
            let by = 10f64.powi(digits as i32);
            let r = (x * by).round() / by;
            r.to_string()
        }
        Cell::Empty => String::new(),
    }
}

/// The conversion of KML's coordinates from the line's `crs` (an error in
/// words where there is none).
pub fn to_wgs84(crs: &str) -> Result<Transformation, String> {
    if crs.trim().is_empty() {
        return Err(
            "KML needs the line's coordinate system: set it (EPSG:<code>) first, or write \
             the shapefiles (the line's coordinates)"
                .into(),
        );
    }
    let from = Crs::parse(crs)
        .map_err(|e| format!("{e} (KML needs the line's real coordinate system: EPSG:<code>)"))?;
    Ok(Transformation::new(
        &from,
        &Crs::parse("EPSG:4326")?,
        KeepHeights::Keep,
    ))
}

/// The layers as one KML document in WGS84 (from the line's `crs`):
/// a folder per layer, a placemark per feature named by its first column,
/// every column as its data; flagged features red.
pub fn kml(
    layers: &[ReportLayer],
    crs: &str,
    name: &str,
    description: &str,
) -> Result<String, String> {
    let to = to_wgs84(crs)?;
    let mut out = Vec::new();
    placemarks(&mut out, &as_written(layers), &to, name, description).map_err(|e| e.to_string())?;
    String::from_utf8(out).map_err(|e| e.to_string())
}

/// Writes [`kml`], a feature at a time.
fn placemarks(
    out: &mut (impl io::Write + ?Sized),
    layers: &Written<'_>,
    to: &Transformation,
    name: &str,
    description: &str,
) -> io::Result<()> {
    let coords = |points: &[ohl_line::Point]| -> io::Result<String> {
        let mut p = points.to_vec();
        to.points(&mut p).map_err(io::Error::other)?;
        Ok(p.iter()
            .map(|q| format!("{:.8},{:.8},{:.3}", q[0], q[1], q[2]))
            .collect::<Vec<_>>()
            .join(" "))
    };
    out.write_all(
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n<Document>\n",
    )?;
    writeln!(out, "<name>{}</name>", xml(name))?;
    writeln!(out, "<description>{}</description>", xml(description))?;
    out.write_all(
        b"<Style id=\"flag\"><IconStyle><color>ff0000ff</color><scale>1.3</scale></IconStyle>\
         <LineStyle><color>ff0000ff</color><width>3</width></LineStyle></Style>\n",
    )?;
    for l in layers {
        writeln!(out, "<Folder><name>{}</name>", xml(l.name()))?;
        l.each(true, &mut |g, cells, flag| {
            let title = match (cells.first(), cells.get(1)) {
                (Some(a), Some(Cell::Number(n))) => format!("{} {}", cell_words(a, KML_DIGITS), n),
                (Some(a), _) => cell_words(a, KML_DIGITS),
                _ => String::new(),
            };
            write!(out, "<Placemark><name>{}</name>", xml(&title))?;
            if flag {
                out.write_all(b"<styleUrl>#flag</styleUrl>")?;
            }
            out.write_all(b"<ExtendedData>")?;
            let digits = kml_digits(l.columns(), cells);
            for (((n, _), c), d) in l.columns().iter().zip(cells).zip(digits) {
                write!(
                    out,
                    "<Data name=\"{n}\"><value>{}</value></Data>",
                    xml(&cell_words(c, d))
                )?;
            }
            out.write_all(b"</ExtendedData>")?;
            match g {
                Geometry::Point(p) => write!(
                    out,
                    "<Point><altitudeMode>absolute</altitudeMode><coordinates>{}</coordinates></Point>",
                    coords(&[*p])?
                )?,
                Geometry::Line(ps) => write!(
                    out,
                    "<LineString><altitudeMode>absolute</altitudeMode><coordinates>{}</coordinates></LineString>",
                    coords(ps)?
                )?,
            }
            out.write_all(b"</Placemark>\n")
        })?;
        out.write_all(b"</Folder>\n")?;
    }
    out.write_all(b"</Document>\n</kml>\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Ground;
    use crate::tests::{example, survey};

    #[test]
    fn the_heights_go_to_kml_and_shapefiles() {
        let (mut line, _, _) = example();
        let terrain = survey();
        let ground = Ground {
            terrain: &terrain,
            words: "survey",
        };
        let h = crate::heights::heights(&line, None, Some(ground), Some(0.0), "given");
        let layers = heights_layers(&h);
        assert_eq!(layers[0].layer.features.len(), line.structures.len());
        assert!(layers[0].flagged.iter().all(|f| *f));
        let zip = shapefiles(&layers, &line.crs).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|k| archive.by_index(k).unwrap().name().unwrap().to_string())
            .collect();
        for ext in ["shp", "shx", "dbf", "cpg"] {
            assert!(names.contains(&format!("heights.{ext}")), "{names:?}");
        }
        // The shapefile reads back: the points in the line's coordinates.
        let mut shp = Vec::new();
        std::io::Read::read_to_end(&mut archive.by_name("heights.shp").unwrap(), &mut shp).unwrap();
        let back = ohl_io::shapefile::read_shp(&shp).unwrap();
        assert_eq!(back[0], Geometry::Point(line.structures[0].position));
        // (The example's own system is invented.)
        line.crs = "EPSG:2056".into();
        let k = kml(&layers, &line.crs, "Example", "Structure heights").unwrap();
        assert!(k.contains("<styleUrl>#flag</styleUrl>"));
        assert!(k.contains(&format!(
            "<Data name=\"id\"><value>{}</value>",
            line.structures[0].id
        )));
        assert_eq!(k.matches("<Placemark>").count(), line.structures.len());
        assert!(kml(&layers, "", "x", "y").is_err());
    }

    /// What fails by less than a KML value shows is written with as many
    /// digits as show it, a value that holds as ever; numbers in the same
    /// columns, and a shapefile's six digits show it anyway.
    #[test]
    fn a_map_never_writes_a_failure_as_the_limit() {
        use Kind::Number;
        let columns = ["found_m", "req_m", "margin_m", "height_m", "limit_m", "x_m"];
        let at = |cells: [f64; 6]| {
            let columns = columns.iter().map(|c| (*c, Number)).collect();
            let mut l = ReportLayer::new("marks", columns);
            let point = Geometry::Point([2_600_000.0, 1_200_000.0, 420.0]);
            l.push(point, cells.iter().map(|x| (*x).into()).collect(), true);
            [l]
        };
        let values = |cells| {
            let k = kml(&at(cells), "EPSG:2056", "x", "y").unwrap();
            let values = k.split("<value>").skip(1);
            values
                .map(|v| v.split('<').next().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let short = [3.999_96, 4.0, 3.999_96 - 4.0, 60.000_02, 60.0, 1.234_567];
        let shown = ["3.99996", "4", "-0.00004", "60.00002", "60", "1.2346"];
        assert_eq!(values(short), shown);
        let holds = [4.000_01, 4.0, 0.000_01, 59.999_99, 60.0, 1.234_567];
        assert_eq!(values(holds), ["4", "4", "0", "60", "60", "1.2346"]);
        let zip = shapefiles(&at(short), "EPSG:2056").unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
        let mut dbf = Vec::new();
        std::io::Read::read_to_end(&mut archive.by_name("marks.dbf").unwrap(), &mut dbf).unwrap();
        let dbf = String::from_utf8_lossy(&dbf);
        for x in ["3.999960", "-0.000040", "60.000020"] {
            assert!(dbf.contains(x), "{x}");
        }
        // The margins of the trees, each by itself.
        let trees = [("grow_m", Number), ("fall_m", Number), ("margin_m", Number)];
        let cells = [Cell::Number(-0.000_04), Cell::Number(-3.0), Cell::Empty];
        assert_eq!(kml_digits(&trees, &cells), [5, 4, 4]);
    }

    /// The vegetation's findings and sites: three trees 6 m apart beside
    /// one span and one 40 m on, 10 m grouping — two sites, one outline
    /// (a triangle closed: four corners); every finding a point with its
    /// site; read back from the shapefile; KML in a real coordinate system
    /// only.
    #[test]
    fn the_vegetation_goes_to_kml_and_shapefiles() {
        let at = |x: f64, y: f64, grow: Option<f64>, fall: Option<f64>| Finding {
            point: [2_600_000.0 + x, 1_200_000.0 + y, 420.0 + x],
            class: 5,
            span: 0,
            grow,
            fall,
        };
        let findings = vec![
            at(0.0, 0.0, Some(-0.25), None),
            at(6.0, 0.0, Some(-1.5), Some(-3.0)),
            at(3.0, 5.0, None, Some(-0.5)),
            at(46.0, 0.0, None, Some(-0.75)),
        ];
        let sites = work_sites::work_sites(&findings, 10.0);
        let names = [SpanName {
            section: "S1".into(),
            span: 2,
            structures: ["T3".into(), "T4".into()],
        }];
        let questionable = [(
            [2_600_020.0, 1_200_010.0, 430.0],
            4,
            "no ground below it".to_owned(),
        )];
        let written = vegetation_layers(&Vegetation {
            findings: &findings,
            sites: &sites,
            names: &names,
            questionable: &questionable,
            unchecked: &[],
        });
        let layers: Vec<ReportLayer> = written.iter().map(|l| held(&**l)).collect();
        assert!(
            written
                .iter()
                .zip(&layers)
                .all(|(w, l)| w.count() == l.count())
        );
        let count: Vec<(&str, usize)> = layers
            .iter()
            .map(|l| (l.layer.name, l.layer.features.len()))
            .collect();
        assert_eq!(
            count,
            [
                ("vegetation_points", 4),
                ("work_sites", 2),
                ("work_site_outlines", 1),
                ("questionable_trees", 1)
            ]
        );
        // dBASE: names of at most 10 characters, a cell per column.
        for l in &layers {
            assert!(l.layer.columns.iter().all(|c| c.0.len() <= 10));
            assert!(
                l.layer
                    .features
                    .iter()
                    .all(|f| f.1.len() == l.layer.columns.len())
            );
        }
        let Geometry::Line(ring) = &layers[2].layer.features[0].0 else {
            panic!("a line");
        };
        assert_eq!((ring.len(), ring[0]), (4, ring[3]));
        assert_eq!(ring[0], [2_600_000.0, 1_200_000.0, 420.0]);
        let zip = shapefiles(&layers, "EPSG:2056").unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
        let mut shp = Vec::new();
        std::io::Read::read_to_end(
            &mut archive.by_name("vegetation_points.shp").unwrap(),
            &mut shp,
        )
        .unwrap();
        let back = ohl_io::shapefile::read_shp(&shp).unwrap();
        // The worst site first, its worst finding first.
        assert_eq!(back.len(), 4);
        assert_eq!(back[0], Geometry::Point(findings[1].point));
        let k = kml(&layers, "EPSG:2056", "Example", "Vegetation").unwrap();
        assert_eq!(k.matches("<Placemark>").count(), 8);
        assert!(k.contains("<name>work site 1</name>"), "{k}");
        assert!(k.contains("<name>fall-in not checked 1</name>"), "{k}");
        assert!(k.contains("<value>T3–T4 (S1 span 3)</value>"));
        assert!(k.contains("<value>no ground below it</value>"));
        // Written a feature at a time to a file: the same bytes; what is
        // there stays when it cannot be written.
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("v.kml"), dir.path().join("v.zip"));
        write_kml(&a, &written, "EPSG:2056", "Example", "Vegetation").unwrap();
        write_shapefiles(&b, &written, "EPSG:2056").unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), k);
        assert_eq!(
            std::fs::read(&b).unwrap(),
            shapefiles(&layers, "EPSG:2056").unwrap()
        );
        assert!(write_kml(&a, &written, "local", "Example", "Vegetation").is_err());
        assert!(write_kml(&dir.path().join("no/v.kml"), &written, "EPSG:2056", "", "").is_err());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), k);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        // Invented local coordinates: shapefiles, no KML, and why.
        for crs in ["", "local", "invented grid"] {
            let e = kml(&layers, crs, "x", "y").unwrap_err();
            assert!(e.contains("coordinate system"), "{e}");
            assert!(e.contains("EPSG:<code>"), "{e}");
            assert!(shapefiles(&layers, crs).is_ok());
        }
    }
}
