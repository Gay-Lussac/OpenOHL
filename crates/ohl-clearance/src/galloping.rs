// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Galloping ellipses (DESIGN_GOALS §13): the space a galloping wire may
//! sweep, drawn as an ellipse around the wire's position in a weather case,
//! and the clearance between the ellipses of wires in the same span —
//! phase to phase, circuit to circuit, phase to earth wire.
//!
//! The published empirical methods (A. E. Davison, "Dancing conductors",
//! AIEE Trans. 1939; the single- and two-loop ellipses of RUS Bulletin
//! 1724E-200; the amplitude formulas collected in CIGRE TB 322, "State of
//! the art of conductor galloping", 2007) size the ellipse from the span's
//! sag, its length, the conductor diameter and the number of loops. OpenOHL
//! ships none of their coefficients: every coefficient comes from a
//! parameter file (`*.ohlg`), and the shipped example's are invented.
//!
//! ```toml
//! format = "ohl-galloping"
//! version = 1
//! name = "Example — invented values"
//! required = "0.3 m"            # or { by_voltage = [[...]] }, as in rules
//! pair_voltage = "difference"   # higher (default), sum, difference
//! stations = 20                 # ellipses compared at 19 inner stations
//! cases = ["galloping*"]        # weather cases it applies to (default all)
//!
//! [[method]]
//! name = "Single loop"
//! loops = 1
//! # Major axis A = sag·D + span·L + sqrt_sag·√D + diameter·d
//! #               + log.factor·n·d·ln(log.scale·D / (n²·d)) + constant
//! major = { sag = 1.25, constant = "0.3 m" }
//! minor = { major = 0.4 }       # minor axis B: the same terms, + major·A
//! tilt = 10.0                   # major axis from vertical, ° (or "10°"), top to the right
//! centre_above_rest = 0.3       # ellipse centre above the wire, × A
//! along = "sine"                # size along the span: sine (loops) or constant
//! ```
//!
//! D is the wire's sag in the weather case checked (the larger of the
//! largest distance from the chord in the swung wire's plane and the
//! largest vertical distance below it: [`swung_sag`]), L the horizontal
//! span length, d the conductor diameter, n the number of loops. Along
//! the span the ellipse is scaled by |sin(nπt)| at the fraction t of the
//! span (`sine`: each loop largest at its middle) or kept the same
//! (`constant`); its centre moves with it. Ellipses are drawn in the
//! plane square to the span at each station ([`stations_of`]: the even
//! stations and every loop's middle), `right` being to the right looking
//! from the span's first to its last structure of the first wire of the
//! pair.
//!
//! Accuracy: ellipses are compared as circumscribed 72-sided polygons
//! (each holds its ellipse), so the distance is never higher than between
//! the true ellipses — low by at most about A·(1/cos 2.5° − 1) ≈ 0.1 % of
//! A; wires of one span are taken to be parallel (their cross-section
//! planes the same). The ellipses are of the wires' centre lines: the
//! distance is to the wires' surfaces, less each wire's outer radius
//! ([`Wire::outer_radius`]: bundle radius, conductor radius — iced in a
//! case with ice — and the polyline's error).

use std::path::Path;

use ohl_core::budget::Budget;
use ohl_core::units::Length;
use ohl_line::Line;
use ohl_line::solve::SectionShape;
use serde::Deserialize;

use crate::checks::{Wire, wires_of};
use crate::geometry::P3;
use crate::rules::{PairVoltage, RawRequirement, Requirement};

/// File extension of galloping parameter files.
pub const GALLOPING_FILE_EXTENSION: &str = "ohlg";
/// Format identifier.
pub const GALLOPING_FILE_FORMAT: &str = "ohl-galloping";
/// Newest format version read.
pub const GALLOPING_FILE_VERSION: u32 = 1;

/// Vertices of the polygons standing in for the ellipses.
const POLYGON: usize = 72;

/// One axis of an ellipse as a sum of terms (m): sag D, span L, conductor
/// diameter d, loops n, and (minor axis) the major axis A.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AxisFormula {
    /// Factor on the sag.
    pub sag: f64,
    /// Factor on the span length.
    pub span: f64,
    /// Factor on √D, √m.
    pub sqrt_sag: f64,
    /// Factor on the conductor diameter.
    pub diameter: f64,
    /// Factor of the logarithmic term n·d·ln(scale·D / (n²·d)).
    pub log_factor: f64,
    /// Scale inside the logarithm.
    pub log_scale: f64,
    /// Constant, m.
    pub constant: f64,
    /// Factor on the major axis (minor axis only).
    pub major: f64,
}

impl AxisFormula {
    /// The axis length, m (never negative), for sag `d_sag`, span `span`,
    /// conductor diameter `dia`, `loops` and major axis `major` (m).
    pub fn eval(&self, d_sag: f64, span: f64, dia: f64, loops: u32, major: f64) -> f64 {
        let n = f64::from(loops);
        let mut v = self.sag * d_sag
            + self.span * span
            + self.sqrt_sag * d_sag.max(0.0).sqrt()
            + self.diameter * dia
            + self.constant
            + self.major * major;
        if self.log_factor != 0.0 && dia > 0.0 && d_sag > 0.0 {
            let arg = self.log_scale * d_sag / (n * n * dia);
            if arg > 0.0 {
                v += self.log_factor * n * dia * arg.ln();
            }
        }
        v.max(0.0)
    }
}

/// How the ellipse's size varies along the span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Along {
    /// Scaled by |sin(nπt)|: largest in the middle of each loop.
    #[default]
    Sine,
    /// The same all along.
    Constant,
}

/// One galloping method: an ellipse of a number of loops.
#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    /// Name, for reports.
    pub name: String,
    /// Loops in the span.
    pub loops: u32,
    /// Major axis (full length).
    pub major: AxisFormula,
    /// Minor axis (full length).
    pub minor: AxisFormula,
    /// Major axis from vertical, degrees, top to the right.
    pub tilt_deg: f64,
    /// Ellipse centre above the wire at rest, as a fraction of the major
    /// axis (0.5: the wire at the ellipse's lower end).
    pub centre_above_rest: f64,
    /// Size along the span.
    pub along: Along,
}

/// An ellipse in the plane square to a span: (right, up), m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse {
    /// Centre.
    pub centre: [f64; 2],
    /// Half the major axis, m.
    pub semi_major: f64,
    /// Half the minor axis, m.
    pub semi_minor: f64,
    /// Major axis from vertical, radians, top to the right.
    pub tilt: f64,
}

impl Ellipse {
    /// The point at parameter `theta` (0: the upper end of the major axis).
    pub fn point(&self, theta: f64) -> [f64; 2] {
        let (s, c) = self.tilt.sin_cos();
        let (major, minor) = ([s, c], [c, -s]);
        let (a, b) = (self.semi_major * theta.cos(), self.semi_minor * theta.sin());
        [
            self.centre[0] + a * major[0] + b * minor[0],
            self.centre[1] + a * major[1] + b * minor[1],
        ]
    }

    /// The ellipse moved by `d`.
    pub fn moved(&self, d: [f64; 2]) -> Self {
        Self {
            centre: [self.centre[0] + d[0], self.centre[1] + d[1]],
            ..*self
        }
    }

    /// A polygon holding the ellipse: the regular polygon circumscribed
    /// about the unit circle (vertices at radius 1/cos(π/n)) mapped onto
    /// the ellipse, which is the circle stretched — so its edges touch the
    /// ellipse from outside.
    fn polygon(&self) -> Vec<[f64; 2]> {
        let out = 1.0 / (std::f64::consts::PI / POLYGON as f64).cos();
        let grown = Self {
            semi_major: self.semi_major * out,
            semi_minor: self.semi_minor * out,
            ..*self
        };
        (0..POLYGON)
            .map(|k| grown.point(std::f64::consts::TAU * k as f64 / POLYGON as f64))
            .collect()
    }
}

impl Method {
    /// The ellipse around the wire at rest (the origin) at fraction `t` of
    /// a span with sag `d_sag`, length `span`, conductor diameter `dia`.
    pub fn ellipse(&self, d_sag: f64, span: f64, dia: f64, t: f64) -> Ellipse {
        let a = self.major.eval(d_sag, span, dia, self.loops, 0.0);
        let b = self.minor.eval(d_sag, span, dia, self.loops, a);
        let k = match self.along {
            Along::Sine => (f64::from(self.loops) * std::f64::consts::PI * t)
                .sin()
                .abs(),
            Along::Constant => 1.0,
        };
        let tilt = self.tilt_deg.to_radians();
        let up = self.centre_above_rest * a * k;
        Ellipse {
            centre: [up * tilt.sin(), up * tilt.cos()],
            semi_major: a * k / 2.0,
            semi_minor: b * k / 2.0,
            tilt,
        }
    }
}

/// Galloping parameters: methods and the clearance between ellipses.
#[derive(Debug, Clone, PartialEq)]
pub struct GallopingParams {
    /// Name.
    pub name: String,
    /// Methods (each checked on its own).
    pub methods: Vec<Method>,
    /// Required clearance between two ellipses (none: distances only).
    pub required: Option<Requirement>,
    /// Voltage of a pair, for a requirement by voltage.
    pub pair_voltage: PairVoltage,
    /// Stations along the span: ellipses compared at `stations − 1` inner
    /// points.
    pub stations: usize,
    /// Weather cases the check applies to (`*` `?` wildcards; empty: all).
    pub cases: Vec<String>,
    /// How the wires are solved (decided 2026-11-01: e.g. the final sag
    /// after load; none: each section's own calculation).
    pub calculation: crate::calculation::Calc,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawLog {
    factor: f64,
    scale: f64,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawAxis {
    #[serde(default)]
    sag: f64,
    #[serde(default)]
    span: f64,
    #[serde(default)]
    sqrt_sag: f64,
    #[serde(default)]
    diameter: f64,
    #[serde(default)]
    log: Option<RawLog>,
    #[serde(default)]
    constant: Option<Length>,
    #[serde(default)]
    major: f64,
}

impl RawAxis {
    fn resolve(self) -> AxisFormula {
        let log = self.log.unwrap_or_default();
        AxisFormula {
            sag: self.sag,
            span: self.span,
            sqrt_sag: self.sqrt_sag,
            diameter: self.diameter,
            log_factor: log.factor,
            log_scale: log.scale,
            constant: self.constant.map_or(0.0, |l| l.si()),
            major: self.major,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMethod {
    name: String,
    loops: u32,
    major: RawAxis,
    minor: RawAxis,
    // Degrees, or text with its unit ("10°").
    #[serde(default, deserialize_with = "ohl_core::units::si::de_degrees")]
    tilt: f64,
    #[serde(default)]
    centre_above_rest: f64,
    #[serde(default)]
    along: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawParams {
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    version: Option<u32>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    required: Option<RawRequirement>,
    #[serde(default)]
    pair_voltage: Option<String>,
    #[serde(default)]
    stations: Option<usize>,
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    calculation: Option<ohl_line::condition::Calculation>,
    #[serde(rename = "method", default)]
    methods: Vec<RawMethod>,
}

impl GallopingParams {
    /// Parses and checks a parameter file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let raw: RawParams = toml::from_str(text).map_err(|e| e.to_string())?;
        ohl_core::files::check_header(
            raw.format.as_deref(),
            raw.version,
            GALLOPING_FILE_FORMAT,
            GALLOPING_FILE_VERSION,
            "galloping",
        )?;
        if raw.methods.is_empty() {
            return Err("give at least one [[method]]".into());
        }
        let methods = raw
            .methods
            .into_iter()
            .map(|m| {
                let bad = |e: &str| Err(format!("method \"{}\": {e}", m.name));
                if !(1..=10).contains(&m.loops) {
                    return bad("loops must be 1 to 10");
                }
                if !(m.tilt.is_finite() && m.tilt.abs() <= 90.0) {
                    return bad("tilt must be within ±90°");
                }
                if !m.centre_above_rest.is_finite() {
                    return bad("centre_above_rest must be a number");
                }
                let along = match m.along.as_deref() {
                    None | Some("sine") => Along::Sine,
                    Some("constant") => Along::Constant,
                    Some(other) => return bad(&format!("along \"{other}\": use sine or constant")),
                };
                if m.major.major != 0.0 {
                    return bad("the major axis cannot depend on itself (major = …)");
                }
                Ok(Method {
                    name: m.name,
                    loops: m.loops,
                    major: m.major.resolve(),
                    minor: m.minor.resolve(),
                    tilt_deg: m.tilt,
                    centre_above_rest: m.centre_above_rest,
                    along,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let stations = raw.stations.unwrap_or(20);
        if !(2..=1000).contains(&stations) {
            return Err("stations must be 2 to 1000".into());
        }
        Ok(Self {
            name: raw.name,
            methods,
            required: raw.required.map(RawRequirement::resolve).transpose()?,
            pair_voltage: raw
                .pair_voltage
                .as_deref()
                .map_or(Ok(PairVoltage::Higher), PairVoltage::parse)?,
            stations,
            cases: raw.cases,
            calculation: raw.calculation,
        })
    }

    /// Reads a parameter file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Whether the check applies to weather case `case`.
    pub fn applies(&self, case: &str) -> bool {
        ohl_core::pattern::matches_list(&self.cases, case)
    }
}

/// A span's wire with what its ellipse needs.
#[derive(Debug, Clone, PartialEq)]
pub struct GallopingWire {
    /// The wire (a span of a section).
    pub wire: Wire,
    /// Its sag in the weather case, m: the larger of the sag in its swung
    /// plane and its vertical sag ([`swung_sag`]).
    pub sag: f64,
    /// Conductor diameter, m (0: unknown — its wire type is not in the
    /// library; a method using the diameter does not check its pairs).
    pub diameter: f64,
    /// Read as a target only (a wire of a route not worked on): paired
    /// with the others, not with another target.
    pub target: bool,
}

/// The sag of a wire in its swung plane, m: the largest distance of its
/// points from the chord between its ends, measured square to the span
/// in plan — across and vertically together — at the chord's point of the
/// same place along the span (decided 2026-11-15, "make it safe": in a
/// case with wind the ellipse was sized from the swung wire's vertical
/// sag, smaller by the cosine of its swing). Without wind (the wire in its
/// vertical plane) it is the vertical sag below the chord.
pub fn swung_sag(points: &[P3]) -> f64 {
    let (Some(a), Some(b)) = (points.first(), points.last()) else {
        return 0.0;
    };
    let chord = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let h2 = chord[0] * chord[0] + chord[1] * chord[1];
    points
        .iter()
        .map(|q| {
            let t = if h2 > 0.0 {
                (((q[0] - a[0]) * chord[0] + (q[1] - a[1]) * chord[1]) / h2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = [
                q[0] - a[0] - chord[0] * t,
                q[1] - a[1] - chord[1] * t,
                q[2] - a[2] - chord[2] * t,
            ];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .fold(0.0, f64::max)
}

/// The spans of a solved line (jumpers left out), with their sags and
/// conductor diameters from `library` (a route's own version of the wire
/// type: its diameter, 2026-12-30). The sag is the larger of the
/// solve's vertical sag and the sag in the swung plane ([`swung_sag`]):
/// never the smaller one in a case with wind (2026-11-15).
pub fn galloping_wires(
    line: &Line,
    shapes: &[SectionShape],
    library: &ohl_cables::Library,
) -> Vec<GallopingWire> {
    let sags = shapes.iter().flat_map(|s| s.spans.iter().map(|x| x.sag));
    let mut cables = std::collections::HashMap::new();
    for (s, wire) in line.sections.iter().zip(line.route_wires().sections) {
        cables.entry(s.id.as_str()).or_insert(wire);
    }
    wires_of(line, shapes, &[])
        .into_iter()
        .zip(sags)
        .map(|(wire, sag)| {
            let diameter = cables
                .get(wire.section.as_str())
                .and_then(|c| library.get(c))
                .map_or(0.0, |c| c.diameter.si());
            GallopingWire {
                sag: sag.max(swung_sag(&wire.points)),
                wire,
                diameter,
                target: false,
            }
        })
        .collect()
}

/// The clearance between the ellipses of two wires of a span, by one
/// method: the smallest over the stations.
#[derive(Debug, Clone, PartialEq)]
pub struct GallopingPair {
    /// First wire (index in the wires checked).
    pub a: usize,
    /// Second wire.
    pub b: usize,
    /// Method (index in the parameters).
    pub method: usize,
    /// Smallest distance between the swept surfaces, m: between the
    /// ellipses less both wires' outer radii (0: they overlap).
    pub distance: f64,
    /// The swept surfaces overlap somewhere.
    pub overlap: bool,
    /// Where: fraction of the span along the first wire.
    pub at: f64,
    /// The wires at rest there.
    pub rest: [P3; 2],
    /// The ellipses there, in the first wire's cross-section (right, up)
    /// from its position at rest.
    pub ellipses: [Ellipse; 2],
    /// Major and minor axes of each wire's ellipse at its largest, m.
    pub axes: [[f64; 2]; 2],
    /// Required clearance (by the pair's voltage).
    pub required: Option<f64>,
}

impl GallopingPair {
    /// Whether the required clearance is not kept.
    pub fn violates(&self) -> bool {
        self.required.is_some_and(|r| self.distance < r)
    }
}

/// The point of a polyline at fraction `t` of its horizontal length.
pub fn at_fraction(points: &[P3], t: f64) -> P3 {
    let mut along = vec![0.0];
    for s in points.windows(2) {
        let last = *along.last().expect("starts with 0");
        along.push(last + (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]));
    }
    let total = *along.last().expect("one point at least");
    let target = t.clamp(0.0, 1.0) * total;
    let k = along
        .partition_point(|&a| a < target)
        .clamp(1, points.len().max(2) - 1);
    if points.len() < 2 {
        return points[0];
    }
    let (a0, a1) = (along[k - 1], along[k]);
    let f = if a1 > a0 {
        (target - a0) / (a1 - a0)
    } else {
        0.0
    };
    let (p, q) = (points[k - 1], points[k]);
    [
        p[0] + (q[0] - p[0]) * f,
        p[1] + (q[1] - p[1]) * f,
        p[2] + (q[2] - p[2]) * f,
    ]
}

fn seg_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
}

fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Whether `p` is inside the convex polygon `poly` (counter-clockwise).
fn inside(p: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let n = poly.len();
    let sign = cross(poly[0], poly[1], poly[2]).signum();
    (0..n).all(|k| cross(poly[k], poly[(k + 1) % n], p) * sign >= 0.0)
}

use ohl_core::geometry::segments_cross;

/// The distance between two ellipses (as circumscribed polygons: never
/// more than the true distance), m; 0 when they overlap.
pub fn ellipse_distance(a: &Ellipse, b: &Ellipse) -> f64 {
    let (pa, pb) = (a.polygon(), b.polygon());
    let degenerate = |e: &Ellipse| e.semi_major <= 0.0 || e.semi_minor <= 0.0;
    if !degenerate(a) && pb.iter().any(|p| inside(*p, &pa))
        || !degenerate(b) && pa.iter().any(|p| inside(*p, &pb))
    {
        return 0.0;
    }
    let n = POLYGON;
    let mut best = f64::INFINITY;
    for i in 0..n {
        let (a0, a1) = (pa[i], pa[(i + 1) % n]);
        for j in 0..n {
            let (b0, b1) = (pb[j], pb[(j + 1) % n]);
            if segments_cross(a0, a1, b0, b1) {
                return 0.0;
            }
            best = best
                .min(seg_distance(a0, b0, b1))
                .min(seg_distance(b0, a0, a1));
        }
    }
    best
}

/// The fractions of the span a method's ellipses are compared at, in
/// order: the `stations − 1` evenly spaced inner points and the middle of
/// each of the method's loops, t = (2k+1)/(2n), where its ellipse is
/// largest (decided 2026-11-15, "make it safe": before, only the even
/// stations, and the middles of 3, 4, 6–9 loops fell between the 20
/// default ones — the largest ellipse compared down to 95.1 % of its
/// size). A middle that is a station is taken once.
pub fn stations_of(method: &Method, stations: usize) -> Vec<f64> {
    let n = method.loops.max(1);
    let mut ts: Vec<f64> = (1..stations)
        .map(|k| k as f64 / stations as f64)
        .chain((0..n).map(|k| f64::from(2 * k + 1) / f64::from(2 * n)))
        .collect();
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    ts
}

/// Why a pair is not checked by a method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Unchecked {
    /// The pair's voltage, kV, is beyond the requirement's table, which
    /// ends at `end` kV: no distance required for it.
    BeyondTable {
        /// The pair's voltage, kV.
        kv: f64,
        /// The table's last row, kV.
        end: f64,
    },
    /// A wire of the pair has no conductor diameter (its wire type not in
    /// the library) and the method's axes use it.
    NoDiameter,
}

/// A pair of wires (indices in the wires checked) a method does not
/// check, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct UncheckedPair {
    /// First wire.
    pub a: usize,
    /// Second wire.
    pub b: usize,
    /// Method (index in the parameters).
    pub method: usize,
    /// Why.
    pub why: Unchecked,
}

/// Whether a method's axes use the conductor diameter.
fn uses_diameter(m: &Method) -> bool {
    let uses = |a: &AxisFormula| a.diameter != 0.0 || a.log_factor != 0.0;
    uses(&m.major) || uses(&m.minor)
}

/// The pairs of wires hanging between the same two structures (each a
/// span of a different section; two targets are not paired,
/// [`GallopingWire::target`]): (first, second) indices in `wires`, by the
/// first, then the second.
fn span_pairs(wires: &[GallopingWire]) -> Vec<(usize, usize)> {
    let keys: Vec<Option<[String; 2]>> = wires.iter().map(|w| w.wire.structures()).collect();
    let mut between: std::collections::HashMap<&[String; 2], Vec<usize>> = Default::default();
    for (k, key) in keys.iter().enumerate() {
        if let Some(key) = key {
            between.entry(key).or_default().push(k);
        }
    }
    let mut out = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        for &j in key.iter().flat_map(|key| &between[key]).filter(|j| **j > i) {
            let apart = wires[j].wire.section != wires[i].wire.section;
            if apart && !(wires[i].target && wires[j].target) {
                out.push((i, j));
            }
        }
    }
    out
}

/// Why pair (`a`, `b`) is not checked by method `m` (none: it is).
fn unchecked_why(
    params: &GallopingParams,
    wires: &[GallopingWire],
    a: usize,
    b: usize,
    m: usize,
) -> Option<Unchecked> {
    if let Some(Requirement::ByVoltage(rows)) = &params.required {
        let kv = params
            .pair_voltage
            .of(
                wires[a].wire.potential.as_ref(),
                wires[b].wire.potential.as_ref(),
            )
            .unwrap_or(0.0);
        let end = rows.last().map_or(0.0, |r| r.0);
        if kv > end {
            return Some(Unchecked::BeyondTable { kv, end });
        }
    }
    (uses_diameter(&params.methods[m]) && (wires[a].diameter <= 0.0 || wires[b].diameter <= 0.0))
        .then_some(Unchecked::NoDiameter)
}

/// The pairs × methods the check leaves out, and why (decided 2026-11-15,
/// "make it safe"): a pair beyond a requirement table by voltage — not
/// checked, as the internal clearances check does (before, the table's
/// last row was taken); a pair with a wire without a conductor diameter by
/// a method whose axes use it (before, computed with d = 0).
pub fn unchecked(params: &GallopingParams, wires: &[GallopingWire]) -> Vec<UncheckedPair> {
    let mut out = Vec::new();
    for (a, b) in span_pairs(wires) {
        for m in 0..params.methods.len() {
            if let Some(why) = unchecked_why(params, wires, a, b, m) {
                out.push(UncheckedPair {
                    a,
                    b,
                    method: m,
                    why,
                });
            }
        }
    }
    out
}

/// What the check does not look at beside the wires: said with every result
/// (2026-12-28).
pub const NOT_THE_STRUCTURES: &str = "NOT ON THE SAFE SIDE: the ellipses are not measured against \
     the structures. Left out: the distance from each ellipse to the members, the crossarms and \
     the equipment of the structures at the ends of its span. Why it can be unsafe: a wire that \
     gallops can come nearer to them than at rest or swung by the wind, and nothing here finds \
     it. To make it safe: draw the ellipse of the span (its axes A and B stand with each pair) at \
     the structure on the structure's drawing, and keep the distance to the steel that the wire's \
     voltage needs";

/// What a check's results must say beside its rows: the pairs × methods
/// **not checked** ([`unchecked`]), each kind once — "NOT CHECKED: …".
/// (2026-11-15: the loops' middles are stations and the sag is the larger
/// of the swung plane's and the vertical, so those notes are gone; a pair
/// beyond the table and a wire without a diameter are not checked
/// rather than computed.)
pub fn notes(params: &GallopingParams, wires: &[GallopingWire]) -> Vec<String> {
    let skipped = unchecked(params, wires);
    let mut out = Vec::new();
    let beyond: Vec<(f64, f64)> = skipped
        .iter()
        .filter_map(|u| match u.why {
            Unchecked::BeyondTable { kv, end } => Some((kv, end)),
            Unchecked::NoDiameter => None,
        })
        .collect();
    if let Some(&(_, end)) = beyond.first() {
        let kv = beyond.iter().map(|x| x.0).fold(f64::MIN, f64::max);
        let n = beyond.len();
        out.push(format!(
            "NOT CHECKED: {n} pair{} × method{} up to {kv:.0} kV beyond the requirement's table \
             (it ends at {end:.0} kV): no distance required for them — give the table a row up \
             to their voltage",
            if n == 1 { "" } else { "s" },
            if n == 1 { "" } else { "s" },
        ));
    }
    let no_d: Vec<&UncheckedPair> = skipped
        .iter()
        .filter(|u| u.why == Unchecked::NoDiameter)
        .collect();
    if !no_d.is_empty() {
        let mut sections: Vec<&str> = no_d
            .iter()
            .flat_map(|u| [u.a, u.b])
            .filter(|&k| wires[k].diameter <= 0.0)
            .map(|k| wires[k].wire.section.as_str())
            .collect();
        sections.sort_unstable();
        sections.dedup();
        let mut methods: Vec<&str> = no_d
            .iter()
            .map(|u| params.methods[u.method].name.as_str())
            .collect();
        methods.sort_unstable();
        methods.dedup();
        let n = no_d.len();
        out.push(format!(
            "NOT CHECKED: {n} pair{} × method{} — no conductor diameter for the section(s) {} \
             (their wire type is not in the library) and the method(s) {} size the ellipse \
             from it",
            if n == 1 { "" } else { "s" },
            if n == 1 { "" } else { "s" },
            sections.join(", "),
            methods
                .iter()
                .map(|m| format!("\"{m}\""))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out
}

/// Checks the ellipses of every pair of wires hanging between the same two
/// structures, by every method: the smallest distance of each pair and
/// method, compared at [`stations_of`]. The pairs × methods of
/// [`unchecked`] get no row. Exit clause: `budget`, one step per pair and
/// method.
///
/// Cost: about `stations` × 72² point-to-edge distances per pair and
/// method — about 0.1 ms; a 500-span line with 6 wires a span in well
/// under a second.
pub fn check(
    params: &GallopingParams,
    wires: &[GallopingWire],
    budget: &Budget,
) -> Result<Vec<GallopingPair>, String> {
    let mut run = budget.start();
    let mut out = Vec::new();
    let ts: Vec<Vec<f64>> = params
        .methods
        .iter()
        .map(|m| stations_of(m, params.stations))
        .collect();
    for (i, j) in span_pairs(wires) {
        let (wa, wb) = (&wires[i], &wires[j]);
        let (pa, pb) = (&wa.wire.points, &wb.wire.points);
        if pa.len() < 2 || pb.len() < 2 {
            continue;
        }
        let (first, last) = (pa[0], pa[pa.len() - 1]);
        let len = (last[0] - first[0]).hypot(last[1] - first[1]);
        if len <= 0.0 {
            continue;
        }
        // Right of the first wire's direction, in plan.
        let right = [(last[1] - first[1]) / len, -(last[0] - first[0]) / len];
        let flat = |p: &P3, q: &P3| (p[0] - q[0]).hypot(p[1] - q[1]);
        let reversed = flat(&pb[0], &first) > flat(&pb[0], &last);
        let span_b = {
            let (f, l) = (pb[0], pb[pb.len() - 1]);
            (l[0] - f[0]).hypot(l[1] - f[1])
        };
        let kv = params
            .pair_voltage
            .of(wa.wire.potential.as_ref(), wb.wire.potential.as_ref());
        // Beyond a table: not checked ([`unchecked`]), never its last
        // row (2026-11-15).
        let required = match params.required.as_ref().map(|r| r.at(kv.unwrap_or(0.0))) {
            None => None,
            Some(Ok(d)) => Some(d),
            Some(Err(_)) => continue,
        };
        for (m, method) in params.methods.iter().enumerate() {
            run.step()
                .map_err(|e| format!("galloping check stopped: {e}"))?;
            if unchecked_why(params, wires, i, j, m).is_some() {
                continue;
            }
            let largest = |w: &GallopingWire, span: f64| {
                let e = Method {
                    along: Along::Constant,
                    ..method.clone()
                }
                .ellipse(w.sag, span, w.diameter, 0.5);
                [2.0 * e.semi_major, 2.0 * e.semi_minor]
            };
            // To the wires' surfaces (bundles: their outer envelope).
            let off = wa.wire.outer_radius() + wb.wire.outer_radius();
            let mut best: Option<GallopingPair> = None;
            for &t in &ts[m] {
                let tb = if reversed { 1.0 - t } else { t };
                let (ra, rb) = (at_fraction(pa, t), at_fraction(pb, tb));
                let ea = method.ellipse(wa.sag, len, wa.diameter, t);
                let offset = [
                    (rb[0] - ra[0]) * right[0] + (rb[1] - ra[1]) * right[1],
                    rb[2] - ra[2],
                ];
                let eb = method.ellipse(wb.sag, span_b, wb.diameter, t).moved(offset);
                // Quick bound: centres apart by more than both polygons
                // (their vertices out to 1/cos(π/n) of the semi-major
                // axis) and the surfaces.
                let apart = (eb.centre[0] - ea.centre[0]).hypot(eb.centre[1] - ea.centre[1])
                    - (ea.semi_major + eb.semi_major)
                        / (std::f64::consts::PI / POLYGON as f64).cos()
                    - off;
                if best.as_ref().is_some_and(|b| apart >= b.distance) {
                    continue;
                }
                let d = (ellipse_distance(&ea, &eb) - off).max(0.0);
                if best.as_ref().is_none_or(|b| d < b.distance) {
                    best = Some(GallopingPair {
                        a: i,
                        b: j,
                        method: m,
                        distance: d,
                        overlap: d <= 0.0,
                        at: t,
                        rest: [ra, rb],
                        ellipses: [ea, eb],
                        axes: [largest(wa, len), largest(wb, span_b)],
                        required,
                    });
                }
            }
            out.extend(best);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(text: &str) -> GallopingParams {
        GallopingParams::parse(text).unwrap()
    }

    /// How far a circumscribed polygon's vertices reach out: 1/cos(π/72).
    fn out() -> f64 {
        1.0 / (std::f64::consts::PI / 72.0).cos()
    }

    const CIRCLE: &str = "[[method]]\nname = \"c\"\nloops = 1\nmajor = { constant = \"2 m\" }\nminor = { major = 1.0 }\nalong = \"constant\"\n";

    fn level(section: &str, y: f64, z: f64, sag: f64) -> GallopingWire {
        GallopingWire {
            wire: Wire {
                section: section.into(),
                span: 0,
                circuit: "c".into(),
                phase: section.into(),
                potential: None,
                bundle: vec![],
                points: (0..=40)
                    .map(|k| {
                        [
                            k as f64 * 10.0,
                            y,
                            z - sag * (1.0 - (k as f64 / 20.0 - 1.0).powi(2)),
                        ]
                    })
                    .collect(),
                ends: vec![format!("T1:1:{section}"), format!("T2:1:{section}")],
                surface_radius: 0.0,
                polyline_error: 0.0,
                other_shape: false,
                under: None,
            },
            sag,
            target: false,
            diameter: 0.03,
        }
    }

    #[test]
    fn axes_from_sag_by_hand() {
        // Invented coefficients: A = 1.25 D + 0.3 m, B = 0.4 A.
        let p = params(
            "[[method]]\nname = \"one\"\nloops = 1\nmajor = { sag = 1.25, constant = \"0.3 m\" }\nminor = { major = 0.4 }\ntilt = \"10°\"\ncentre_above_rest = 0.5\n",
        );
        let m = &p.methods[0];
        let e = m.ellipse(10.0, 400.0, 0.03, 0.5);
        assert!((2.0 * e.semi_major - 12.8).abs() < 1e-12);
        assert!((2.0 * e.semi_minor - 5.12).abs() < 1e-12);
        // The wire at rest is the lower end of the major axis.
        let low = e.point(std::f64::consts::PI);
        assert!(low[0].abs() < 1e-12 && low[1].abs() < 1e-12, "{low:?}");
        // Centre 6.4 m along the axis tilted 10° to the right.
        assert!((e.centre[0] - 6.4 * 10f64.to_radians().sin()).abs() < 1e-12);
        // A quarter of the span: sin(π/4) of the size.
        let q = m.ellipse(10.0, 400.0, 0.03, 0.25);
        assert!((2.0 * q.semi_major - 12.8 * 0.5f64.sqrt()).abs() < 1e-12);
        // Two loops: zero at mid-span, largest at the quarter points.
        let two = Method {
            loops: 2,
            ..m.clone()
        };
        assert!(two.ellipse(10.0, 400.0, 0.03, 0.5).semi_major < 1e-12);
        assert!((two.ellipse(10.0, 400.0, 0.03, 0.25).semi_major - 6.4).abs() < 1e-12);
        // Logarithmic term: 80·n·d·ln(8 D / (n² d)) for D = 10, d = 0.03.
        let log = AxisFormula {
            log_factor: 80.0,
            log_scale: 8.0,
            ..AxisFormula::default()
        };
        let v = log.eval(10.0, 400.0, 0.03, 1, 0.0);
        assert!((v - 80.0 * 0.03 * (8.0 * 10.0 / 0.03f64).ln()).abs() < 1e-9);
    }

    #[test]
    fn circles_apart_by_hand() {
        let p = params(CIRCLE);
        let (a, b) = (
            p.methods[0].ellipse(5.0, 400.0, 0.03, 0.5),
            p.methods[0]
                .ellipse(5.0, 400.0, 0.03, 0.5)
                .moved([5.0, 0.0]),
        );
        // Radius 1 m each, 5 m apart: 3 m between the circles; the
        // circumscribed polygons' vertices face each other at 1/cos 2.5°
        // of the radius: 5 − 2/cos 2.5° = 2.998 094 m, never above 3 m.
        let d = ellipse_distance(&a, &b);
        assert!((d - (5.0 - 2.0 * out())).abs() < 1e-9, "{d}");
        assert!(d <= 3.0);
        assert_eq!(ellipse_distance(&a, &a.moved([1.5, 0.0])), 0.0);
        // Two thin ellipses crossing: no vertex inside the other.
        let thin = |tilt: f64| Ellipse {
            centre: [0.0, 0.0],
            semi_major: 5.0,
            semi_minor: 0.01,
            tilt,
        };
        assert_eq!(ellipse_distance(&thin(0.0), &thin(1.2)), 0.0);
    }

    #[test]
    fn pairs_of_a_span() {
        // Two wires 5 m apart, the same sag; a third in another span.
        let mut other = level("C", 30.0, 30.0, 10.0);
        other.wire.ends = vec!["T2:1:1".into(), "T3:1:1".into()];
        let wires = vec![
            level("A", 0.0, 30.0, 10.0),
            level("B", 5.0, 30.0, 10.0),
            other,
        ];
        let pairs = check(
            &params(&format!("required = \"3.5 m\"\n{CIRCLE}")),
            &wires,
            &Budget::new(),
        )
        .unwrap();
        assert_eq!(pairs.len(), 1);
        let p = &pairs[0];
        assert_eq!((p.a, p.b), (0, 1));
        assert!((p.distance - (5.0 - 2.0 * out())).abs() < 1e-9, "{p:?}");
        assert!(p.violates());
        // To the surfaces: each wire's outer radius off (here a 15 mm
        // conductor radius and 2 mm of polyline error each).
        let mut thick = wires.clone();
        for w in &mut thick[..2] {
            w.wire.surface_radius = 0.015;
            w.wire.polyline_error = 0.002;
        }
        let q = &check(
            &params(&format!("required = \"3.5 m\"\n{CIRCLE}")),
            &thick,
            &Budget::new(),
        )
        .unwrap()[0];
        assert!((p.distance - q.distance - 0.034).abs() < 1e-9, "{q:?}");
        // Vertical arrangement, 8 m apart, single loop A = D: the upper
        // ellipse's lower end on its wire, the lower one 8 m below with
        // its top 10 m above its wire at mid-span — 2 m overlap.
        let vertical = params(
            "[[method]]\nname = \"v\"\nloops = 1\nmajor = { sag = 1.0 }\nminor = { major = 0.5 }\ncentre_above_rest = 0.5\n",
        );
        let wires = vec![level("U", 0.0, 38.0, 10.0), level("L", 0.0, 30.0, 10.0)];
        let p = &check(&vertical, &wires, &Budget::new()).unwrap()[0];
        assert!(p.overlap && p.distance == 0.0);
        // 12 m apart: at mid-span 2 m (less the polygons' vertices out
        // by 1/cos 2.5° of each 5 m semi-major axis); nearer the towers
        // the ellipses shrink with sin(πt) and the gap grows.
        let wires = vec![level("U", 0.0, 42.0, 10.0), level("L", 0.0, 30.0, 10.0)];
        let p = &check(&vertical, &wires, &Budget::new()).unwrap()[0];
        assert!(
            (p.distance - (2.0 - 10.0 * (out() - 1.0))).abs() < 1e-9 && (p.at - 0.5).abs() < 1e-12,
            "{p:?}"
        );
        // Exit clause.
        let stopped = check(&vertical, &wires, &Budget::new().max_iterations(0));
        assert!(stopped.is_err());
    }

    /// A span carrying a clamp a jumper hangs on (a tap: a third end
    /// after its two structure points) is paired as any other (before
    /// 2026-11-15 it was left out, not said); a structure name holding
    /// ':' is kept whole.
    #[test]
    fn a_span_with_a_tap_is_checked() {
        let p = params(&format!("required = \"3.5 m\"\n{CIRCLE}"));
        let mut wires = vec![level("A", 0.0, 30.0, 10.0), level("B", 5.0, 30.0, 10.0)];
        wires[0].wire.ends = vec!["T1:1".into(), "T2:1".into(), "tap:A:p1".into()];
        wires[1].wire.ends = vec!["T1:2".into(), "T2:2".into()];
        assert_eq!(check(&p, &wires, &Budget::new()).unwrap().len(), 1);
        // "A:1" and "A:2" are two structures: no pair with a wire of
        // "A:1"–"B".
        wires[0].wire.ends = vec!["A:1:1".into(), "B:1".into()];
        wires[1].wire.ends = vec!["A:2:1".into(), "B:1".into()];
        assert!(check(&p, &wires, &Budget::new()).unwrap().is_empty());
    }

    /// Every loop's middle is a station (decided 2026-11-15, "make it
    /// safe"): 20 even stations hold the middles of 1, 2 and 5 loops, not
    /// those of 3 (t = 1/6 beside 0.15: sin(0.45 π) = 98.8 % of the size)
    /// or 4 (t = 1/8 between 0.10 and 0.15: sin(0.4 π) = 95.1 %). Two
    /// wires 5 m apart side by side, a circle of radius 1 m at each
    /// loop's middle: the gap is the full circles' 5 − 2/cos 2.5°, at the
    /// first loop's middle — before, 5 − 2 × 0.988/cos 2.5° (3 loops) and
    /// 5 − 2 × 0.951/cos 2.5° (4 loops) were found.
    #[test]
    fn the_loops_middles_are_compared() {
        let sine = "[[method]]\nname = \"c\"\nloops = 1\nmajor = { constant = \"2 m\" }\nminor = { major = 1.0 }\n";
        let p = params(sine);
        let with = |loops: u32| GallopingParams {
            methods: vec![Method {
                loops,
                ..p.methods[0].clone()
            }],
            ..p.clone()
        };
        let wires = vec![level("A", 0.0, 30.0, 10.0), level("B", 5.0, 30.0, 10.0)];
        for (loops, count, before) in [
            (3, 21, (0.45 * std::f64::consts::PI).sin()),
            (4, 23, (0.4 * std::f64::consts::PI).sin()),
        ] {
            let q = with(loops);
            let ts = stations_of(&q.methods[0], q.stations);
            // 19 even stations and the middles not among them.
            assert_eq!(ts.len(), count, "{ts:?}");
            for k in 0..loops {
                let mid = f64::from(2 * k + 1) / f64::from(2 * loops);
                assert!(ts.iter().any(|t| (t - mid).abs() < 1e-12), "{mid}");
            }
            let pair = &check(&q, &wires, &Budget::new()).unwrap()[0];
            assert!(
                (pair.distance - (5.0 - 2.0 * out())).abs() < 1e-9,
                "{loops} loops: {pair:?}"
            );
            assert!((pair.at - 1.0 / f64::from(2 * loops)).abs() < 1e-12);
            // What the even stations alone found: larger.
            assert!(pair.distance < 5.0 - 2.0 * before * out() - 1e-3);
        }
        // 1, 2, 5 and 10 loops: the middles are even stations already.
        for n in [1, 2, 5, 10] {
            assert_eq!(stations_of(&with(n).methods[0], 20).len(), 19);
        }
        // Nothing to say for the example's kind of file.
        assert!(notes(&with(3), &wires).is_empty());
    }

    /// The sag in the swung plane (decided 2026-11-15, "make it safe"): a
    /// wire of sag 10 m in its plane swung 30° sideways has a vertical sag
    /// of 10 cos 30° = 8.66 m; the ellipse is sized from 10 m. Without
    /// wind both are the vertical sag.
    #[test]
    fn a_swung_wire_takes_the_sag_in_its_plane() {
        let still = level("A", 0.0, 30.0, 10.0);
        assert!((swung_sag(&still.wire.points) - 10.0).abs() < 1e-12);
        let swing = 30f64.to_radians();
        let mut swung = still.clone();
        for p in &mut swung.wire.points {
            let drop = 30.0 - p[2];
            p[1] += drop * swing.sin();
            p[2] = 30.0 - drop * swing.cos();
        }
        let vertical = swung
            .wire
            .points
            .iter()
            .map(|p| 30.0 - p[2])
            .fold(0.0, f64::max);
        assert!((vertical - 10.0 * swing.cos()).abs() < 1e-12);
        assert!((swung_sag(&swung.wire.points) - 10.0).abs() < 1e-12);
        // On the example line: in high wind every span's sag is the swung
        // plane's, above the solve's vertical sag; in still air the same.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let cases = ohl_weather::WeatherCases::load(
            &root.join("examples/synthetic-line/weather-cases.ohlwc"),
        )
        .unwrap()
        .cases;
        for (name, windy) in [("high wind", true), ("everyday", false)] {
            let case = cases.iter().find(|c| c.name == name).unwrap();
            let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library, case)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            let vertical: Vec<f64> = shapes
                .iter()
                .flat_map(|s| s.spans.iter().map(|x| x.sag))
                .collect();
            let wires = galloping_wires(&line, &shapes, &library);
            assert_eq!(wires.len(), vertical.len());
            for (w, v) in wires.iter().zip(&vertical) {
                if windy {
                    assert!(w.sag > v * 1.05, "{}: {} vs {v}", w.wire.section, w.sag);
                } else {
                    assert!(
                        (w.sag - v).abs() < 1e-3 * v,
                        "{}: {} vs {v}",
                        w.wire.section,
                        w.sag
                    );
                }
            }
        }
    }

    /// A pair beyond the requirement's table, or with a wire without a
    /// diameter under a method using it, is not checked and said (decided
    /// 2026-11-15, "make it safe"; before: the table's last row, d = 0).
    #[test]
    fn pairs_not_checked_are_said() {
        let p = params(CIRCLE);
        let wires = vec![level("A", 0.0, 30.0, 10.0), level("B", 5.0, 30.0, 10.0)];
        let mut w = wires.clone();
        for x in &mut w {
            x.wire.potential = Some(ohl_line::electrical::Potential {
                nominal_kv: 110.0,
                kind: ohl_line::electrical::SystemKind::Ac,
                frequency_hz: Some(50.0),
                to_earth: [110.0 / 3f64.sqrt(), 0.0],
            });
        }
        // A table ending at 60 kV: the 110 kV pair not checked.
        let mut q = p.clone();
        q.required = Some(Requirement::ByVoltage(vec![(60.0, 0.5)]));
        assert!(check(&q, &w, &Budget::new()).unwrap().is_empty());
        let said = notes(&q, &w);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("NOT CHECKED: 1 pair × method up to 110 kV"));
        assert!(said[0].contains("ends at 60 kV"));
        assert_eq!(
            unchecked(&q, &w),
            vec![UncheckedPair {
                a: 0,
                b: 1,
                method: 0,
                why: Unchecked::BeyondTable {
                    kv: 110.0,
                    end: 60.0
                }
            }]
        );
        // Up to 110 kV: checked at its row.
        q.required = Some(Requirement::ByVoltage(vec![(60.0, 0.5), (110.0, 0.7)]));
        let rows = check(&q, &w, &Budget::new()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].required, Some(0.7));
        assert!(notes(&q, &w).is_empty());
        // No diameter for B: a method with a diameter term does not check
        // the pair; one without checks it.
        let mut r = p.clone();
        r.methods.push(Method {
            name: "with d".into(),
            major: AxisFormula {
                diameter: 10.0,
                ..r.methods[0].major
            },
            ..r.methods[0].clone()
        });
        let mut nd = wires.clone();
        nd[1].diameter = 0.0;
        let rows = check(&r, &nd, &Budget::new()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].method, 0);
        let said = notes(&r, &nd);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("NOT CHECKED: 1 pair × method")
                && said[0].contains("section(s) B")
                && said[0].contains("\"with d\""),
            "{said:?}"
        );
    }

    #[test]
    fn rejects_bad_files() {
        for text in [
            "name = \"none\"",
            "[[method]]\nname = \"a\"\nloops = 0\nmajor = {}\nminor = {}",
            "[[method]]\nname = \"a\"\nloops = 1\nmajor = { major = 1.0 }\nminor = {}",
            "[[method]]\nname = \"a\"\nloops = 1\nmajor = {}\nminor = {}\nalong = \"cosine\"",
            "[[method]]\nname = \"a\"\nloops = 1\nmajor = {}\nminor = {}\ntilt = 120.0",
            "stations = 1\n[[method]]\nname = \"a\"\nloops = 1\nmajor = {}\nminor = {}",
            "format = \"ohl-clearance-rules\"\n[[method]]\nname = \"a\"\nloops = 1\nmajor = {}\nminor = {}",
        ] {
            assert!(GallopingParams::parse(text).is_err(), "{text}");
        }
    }
}
