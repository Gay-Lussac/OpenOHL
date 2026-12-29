// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The steel inside a foundation in space ([`FoundationType::inside`]): the
//! bars as the lines of their middle, stubs, cleats, plates and bolts as
//! solids, in the axes of [`crate::bodies`] (x right of the line, y ahead,
//! z up, m).
//!
//! How it is laid out from the measures given ([`crate::steel`]):
//!
//! - The **cover** is the concrete over the outermost bar: over the links of a
//!   chimney, over the layer next to the face of a pad.
//! - **A spacing is a most**: as many bars as keep it, spread evenly between
//!   the outermost ones.
//! - **Bends are sharp corners** where the radius of a bar's bends is not
//!   given; the real bar is shorter by a little at each ([`crate::bends`]). The
//!   corners of links and stirrups are always drawn so.
//! - **Uprights** stand on the lower bars of the pad, or go into it as far as
//!   `into_pad` says; their upper end is one cover below the top, its bend or
//!   hook pointing inwards.
//! - **Starter bars** (`lap`) go into the pad in their place, inside them and
//!   touching them, and the uprights start on the pad.
//! - **Links** go from one cover below the top down to the pad.
//! - **Bent ends** of a pad's bars: the bars across them lie inside them, and
//!   the upper bars' ends inside the lower bars'.
//! - **A cleat** is centred on its flange, its bolts evenly beside each other
//!   in the middle of its leg on the stub, that leg pointing up.
//! - **A stub** starts where the structure's foot is, its axis (the centroid)
//!   on the line of the leg.
//!
//! What lacks a measure is left out and named ([`Inside::open`]).

use std::collections::BTreeMap;

use ohl_core::geometry::cross;
use ohl_core::geometry::vec3::{add, dot, norm, scale, sub};
use ohl_core::units::{Length, Stress};

use crate::bends::{rounded, turned};
use crate::bodies::{Body, Part, Shape, outwards};
use crate::foundation::{FoundationType, TiedFeet};
use crate::problem::Problem;
use crate::steel::{
    AnchorBolts, BasePlate, BeamBars, BoltEnd, Cage, Cleat, Flange, Follows, HeadBars, InsideParts,
    Links, PadBars, Row, Stub, Turn, Way, bend_radius, mm,
};

/// Sides a round link or ring is drawn with.
const ROUND: usize = 32;

/// A cross-section of steel, its corners about its centroid, m.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    /// Its name.
    pub name: String,
    /// The outline of each of its pieces.
    pub outlines: Vec<Vec<[f64; 2]>>,
    /// The same cut into convex pieces.
    pub convex: Vec<Vec<[f64; 2]>>,
    /// Where it is one angle.
    pub angle: Option<Angle>,
    /// Its area, m².
    pub area: Option<f64>,
    /// Its steel's density, kg/m³.
    pub density: Option<f64>,
    /// Where its steel yields, Pa.
    pub yields_at: Option<f64>,
}

/// An angle about its centroid, its legs pointing from the heel along +y and
/// +z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Angle {
    /// The heel's outer corner.
    pub heel: [f64; 2],
    /// Its leg along y, m.
    pub b: f64,
    /// Its leg along z, m.
    pub h: f64,
    /// Its thickness, m.
    pub t: f64,
}

impl Profile {
    /// An angle by its legs and thickness, sharp in its corners.
    pub fn of_angle(name: &str, b: f64, h: f64, t: f64) -> Self {
        // Two rectangles: b × t along y, (h − t) × t along z above it.
        let (one, two) = (b * t, (h - t) * t);
        let area = one + two;
        let y = (one * b / 2.0 + two * t / 2.0) / area;
        let z = (one * t / 2.0 + two * (t + h) / 2.0) / area;
        let at = |p: &[[f64; 2]]| p.iter().map(|q| [q[0] - y, q[1] - z]).collect();
        Self {
            name: name.to_owned(),
            outlines: vec![at(&[
                [0.0, 0.0],
                [b, 0.0],
                [b, t],
                [t, t],
                [t, h],
                [0.0, h],
            ])],
            convex: vec![
                at(&[[0.0, 0.0], [b, 0.0], [b, t], [0.0, t]]),
                at(&[[0.0, t], [t, t], [t, h], [0.0, h]]),
            ],
            angle: Some(Angle {
                heel: [-y, -z],
                b,
                h,
                t,
            }),
            area: Some(area),
            density: None,
            yields_at: None,
        }
    }
}

/// A structure's leg where it meets its foundation.
#[derive(Debug, Clone, PartialEq)]
pub struct Leg {
    /// Its cross-section (none: its shape is not known).
    pub profile: Option<Profile>,
    /// The directions of the cross-section's y and z.
    pub axes: [[f64; 3]; 2],
    /// The way the leg goes on below its foot, a unit vector.
    pub down: [f64; 3],
}

/// The profiles there are: the legs', by foot, and those of the section
/// library, by id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profiles {
    /// By foot (none: not known).
    pub legs: Vec<Option<Leg>>,
    /// By id.
    pub sections: BTreeMap<String, Profile>,
}

/// What a piece of steel is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum What {
    /// The leg's stub.
    Stub,
    /// A cleat on it.
    Cleat,
    /// A bolt of a cleat.
    CleatBolt,
    /// The plate at its end.
    EndPlate,
    /// The base plate.
    BasePlate,
    /// The grout under it.
    Grout,
    /// An anchor bolt.
    AnchorBolt,
    /// What holds it at its end.
    BoltEnd,
    /// The shear key.
    ShearKey,
    /// An upright of a chimney or a block.
    Upright,
    /// A starter bar out of the pad beside an upright.
    Starter,
    /// A link round them.
    Link,
    /// A lower bar of a pad, along the line.
    BelowAlong,
    /// A lower bar across it.
    BelowAcross,
    /// An upper bar along it.
    AboveAlong,
    /// An upper bar across it.
    AboveAcross,
    /// An upper bar of a beam.
    BeamAbove,
    /// A lower bar of a beam.
    BeamBelow,
    /// A link of a beam.
    BeamLink,
    /// A ring round a micropile's head.
    Ring,
}

impl What {
    /// One of them, in words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Stub => "stub",
            Self::Cleat => "cleat",
            Self::CleatBolt => "bolt of a cleat",
            Self::EndPlate => "end plate",
            Self::BasePlate => "base plate",
            Self::Grout => "grout",
            Self::AnchorBolt => "anchor bolt",
            Self::BoltEnd => "end of an anchor bolt",
            Self::ShearKey => "shear key",
            Self::Upright => "upright bar",
            Self::Starter => "starter bar",
            Self::Link => "link",
            Self::BelowAlong => "lower bar along the line",
            Self::BelowAcross => "lower bar across the line",
            Self::AboveAlong => "upper bar along the line",
            Self::AboveAcross => "upper bar across the line",
            Self::BeamAbove => "upper bar of a beam",
            Self::BeamBelow => "lower bar of a beam",
            Self::BeamLink => "link of a beam",
            Self::Ring => "ring round a micropile",
        }
    }

    /// Whether it is a reinforcing bar.
    pub fn is_bar(self) -> bool {
        self >= Self::Upright
    }
}

/// A reinforcing bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    /// The foot it is under (none: of a slab or a beam).
    pub foot: Option<usize>,
    /// What it is.
    pub what: What,
    /// Its number among those alike under the same foot, from 1.
    pub nr: usize,
    /// The line of its middle; a closed one ends where it starts.
    pub line: Vec<[f64; 3]>,
    /// Its diameter, m.
    pub diameter: f64,
    /// Its length, m, with what closes it.
    pub length: f64,
    /// How often it is bent.
    pub bends: usize,
    /// Whether what closes it is not given, so not counted.
    pub not_closed: bool,
    /// Its steel's grade.
    pub grade: String,
}

/// The shape of a solid.
#[derive(Debug, Clone, PartialEq)]
pub enum Solid {
    /// Outlines moved by `through`, square to their plane.
    Prism {
        /// The outline of each piece.
        outlines: Vec<Vec<[f64; 3]>>,
        /// The same cut into convex pieces.
        convex: Vec<Vec<[f64; 3]>>,
        /// From one end to the other.
        through: [f64; 3],
    },
    /// Round, between two points.
    Rod {
        /// One end.
        from: [f64; 3],
        /// The other.
        to: [f64; 3],
        /// Its diameter, m.
        diameter: f64,
    },
}

/// A stub, a cleat, a plate, a bolt.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The foot it is under.
    pub foot: usize,
    /// What it is.
    pub what: What,
    /// Its number among those alike under the same foot, from 1.
    pub nr: usize,
    /// Its shape.
    pub shape: Solid,
    /// Its volume, m³ (none: its profile's area is not known).
    pub volume: Option<f64>,
    /// Its steel's density where its profile says one, kg/m³.
    pub density: Option<f64>,
    /// Where the steel of its profile yields, Pa.
    pub yields_at: Option<f64>,
    /// How thick its legs are, m, where its profile is an angle.
    pub thickness: Option<f64>,
    /// Its profile, grade or size, in words.
    pub made_of: String,
    /// Its length, m, for what is cut from a profile or a bar.
    pub length: Option<f64>,
}

/// All of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inside {
    /// The reinforcing bars.
    pub bars: Vec<Bar>,
    /// The other steel, and the grout.
    pub pieces: Vec<Piece>,
    /// What is not drawn and not counted for want of a measure, each at its
    /// table.
    pub open: Vec<Problem>,
}

impl Inside {
    /// Whether there is nothing of it.
    pub fn is_empty(&self) -> bool {
        self.bars.is_empty() && self.pieces.is_empty()
    }

    fn lacks(&mut self, at: &str, text: impl Into<String>) {
        let text = text.into();
        // (Alike under every foot: said once.)
        if !self.open.iter().any(|o| o.at == at && o.text == text) {
            self.open.push(Problem {
                at: at.to_owned(),
                with: Vec::new(),
                of: String::new(),
                text,
            });
        }
    }

    /// Whether bars can be turned so at their ends: a hook needs its radius.
    fn can_be(&mut self, at: &str, turn: Option<Turn>, radius: Option<f64>, called: &str) -> bool {
        let can = turn != Some(Turn::Hook) || radius.is_some();
        if !can {
            self.lacks(
                at,
                format!("not drawn and not counted, the hooks of {called}: bend_radius not given"),
            );
        }
        can
    }

    /// Whether all of `measures` are there; says which are not.
    fn whole(&mut self, at: &str, called: &str, measures: &[(&str, bool)]) -> bool {
        let not: Vec<&str> = (measures.iter().filter(|m| !m.1)).map(|m| m.0).collect();
        if !not.is_empty() {
            self.lacks(
                at,
                format!(
                    "not drawn and not counted, {called}: {} not given",
                    not.join(", ")
                ),
            );
        }
        not.is_empty()
    }

    /// An open bar by its corners, `radius` that of its middle in them.
    #[allow(clippy::too_many_arguments)]
    fn bar(
        &mut self,
        foot: Option<usize>,
        what: What,
        nr: usize,
        (line, radius): (Vec<[f64; 3]>, Option<f64>),
        diameter: f64,
        grade: &str,
    ) {
        let bends = line.len().saturating_sub(2);
        let (line, length) = rounded(line, radius);
        self.bars.push(Bar {
            foot,
            what,
            nr,
            bends,
            line,
            diameter,
            length,
            not_closed: false,
            grade: grade.to_owned(),
        });
    }

    /// A link or a ring: closed, `round` (its length) or by its corners.
    #[allow(clippy::too_many_arguments)]
    fn closed(
        &mut self,
        foot: Option<usize>,
        what: What,
        nr: usize,
        mut line: Vec<[f64; 3]>,
        round: Option<f64>,
        diameter: f64,
        lap: Option<Length>,
        grade: &str,
    ) {
        let corners = line.len();
        line.push(line[0]);
        let once: f64 = line.windows(2).map(|w| norm(sub(w[1], w[0]))).sum();
        self.bars.push(Bar {
            foot,
            what,
            nr,
            line,
            diameter,
            length: round.unwrap_or(once) + lap.map_or(0.0, Length::si),
            bends: if round.is_some() { 0 } else { corners },
            not_closed: lap.is_none(),
            grade: grade.to_owned(),
        });
    }

    fn piece(&mut self, foot: usize, what: What, shape: Solid, volume: Option<f64>, of: Of) {
        let nr = 1
            + (self.pieces.iter())
                .filter(|p| p.foot == foot && p.what == what)
                .count();
        self.pieces.push(Piece {
            foot,
            what,
            nr,
            shape,
            volume,
            density: of.density,
            yields_at: of.yields_at,
            thickness: of.thickness,
            made_of: of.words,
            length: of.length,
        });
    }
}

/// What a piece is made of.
#[derive(Default)]
struct Of {
    words: String,
    density: Option<f64>,
    yields_at: Option<f64>,
    thickness: Option<f64>,
    length: Option<f64>,
}

fn si(v: Option<Length>) -> f64 {
    v.map_or(0.0, Length::si)
}

/// The box or the round body `s` in plan: its middle, half its sides, whether
/// it is round, its underside and its top.
pub fn plan_of(s: &Shape) -> ([f64; 2], [f64; 2], bool, f64, f64) {
    match s {
        Shape::Box { min, max } => (
            [0, 1].map(|i| (min[i] + max[i]) / 2.0),
            [0, 1].map(|i| (max[i] - min[i]) / 2.0),
            false,
            min[2],
            max[2],
        ),
        Shape::Round { from, to, diameter } => (
            [from[0], from[1]],
            [diameter / 2.0; 2],
            true,
            from[2].min(to[2]),
            from[2].max(to[2]),
        ),
    }
}

/// A rectangle about `at` as a prism: `half` sizes along `u` and `v`,
/// `through` from there.
fn block(at: [f64; 3], u: [f64; 3], v: [f64; 3], half: [f64; 2], through: [f64; 3]) -> Solid {
    let ring: Vec<[f64; 3]> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|(a, b)| add(at, add(scale(u, a * half[0]), scale(v, b * half[1]))))
        .collect();
    Solid::Prism {
        outlines: vec![ring.clone()],
        convex: vec![ring],
        through,
    }
}

const UP: [f64; 3] = [0.0, 0.0, 1.0];
const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];

fn circle(at: [f64; 3], r: f64) -> Vec<[f64; 3]> {
    (0..ROUND)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / ROUND as f64;
            [at[0] + r * a.cos(), at[1] + r * a.sin(), at[2]]
        })
        .collect()
}

/// `n` places spread evenly from −`half` to `half`.
fn spread(n: usize, half: f64) -> impl Iterator<Item = f64> {
    (0..n).map(move |k| {
        if n < 2 {
            0.0
        } else {
            half * (2.0 * k as f64 / (n - 1) as f64 - 1.0)
        }
    })
}

/// The corners of a bar between two `ends`, both turned towards `to`: how
/// long and how, where it is `bent`; `radius` that of its middle.
fn both_ends(
    ends: [[f64; 3]; 2],
    to: [f64; 3],
    bent: Option<(f64, Option<Turn>)>,
    radius: Option<f64>,
) -> Vec<[f64; 3]> {
    let Some((length, turn)) = bent else {
        return ends.to_vec();
    };
    let turn = turn.unwrap_or(Turn::Bend);
    let way = sub(ends[1], ends[0]);
    let way = scale(way, 1.0 / norm(way).max(1e-12));
    let mut line = turned(ends[0], scale(way, -1.0), to, turn, length, radius);
    line.reverse();
    line.extend(turned(ends[1], way, to, turn, length, radius));
    line
}

/// How many between two places `room` m apart with `spacing` at most.
fn by_spacing(room: f64, spacing: Length) -> usize {
    ((room / spacing.si() - 1e-6).ceil().max(0.0) as usize).min(2000) + 1
}

impl FoundationType {
    /// The steel inside it under `feet`, with the legs' profiles and those of
    /// the section library.
    pub fn inside(&self, feet: &[[f64; 3]], profiles: &Profiles) -> Inside {
        self.inside_of(feet, &self.bodies(feet, None), profiles)
    }

    /// The same in `bodies`, its own under `feet` as they stand
    /// ([`FoundationType::bodies_higher`]).
    pub fn inside_of(&self, feet: &[[f64; 3]], bodies: &[Body], profiles: &Profiles) -> Inside {
        let mut out = Inside::default();
        if !self.has_inside() {
            return out;
        }
        let parts = self.inside_parts();
        for b in bodies {
            match b.part {
                Part::Pad | Part::Slab => {
                    if let Some(p) = parts.pad {
                        pad(&mut out, b, p, parts.base);
                    }
                }
                Part::Chimney | Part::Block => {
                    if let Some(c) = parts.cage {
                        self.cage(&mut out, b, c, &parts);
                    }
                }
                Part::Beam => {
                    if let Some(bars) = parts.beams {
                        // (Beams that tie two by two never cross.)
                        let ties = (self.frame.as_ref()).map_or(TiedFeet::All, |f| f.tied());
                        let higher = bars.higher.filter(|_| ties == TiedFeet::All);
                        beam(
                            &mut out,
                            b,
                            &BeamBars {
                                higher,
                                ..bars.clone()
                            },
                            feet,
                        );
                    }
                }
                _ => {}
            }
        }
        if let Some(h) = parts.heads {
            rings(&mut out, bodies, h, parts.base);
        }
        for (k, foot) in feet.iter().enumerate() {
            if let Some(s) = parts.stub {
                stub(&mut out, k, *foot, s, profiles, parts.base);
            }
            if let Some(p) = parts.base_plate {
                plate(&mut out, k, *foot, p, parts.base);
            }
        }
        out
    }

    /// The bars of the chimney or block `b`.
    fn cage(&self, out: &mut Inside, b: &Body, c: &Cage, parts: &InsideParts) {
        let block = b.part == Part::Block;
        let at = format!(
            "{}.{}",
            parts.base,
            if block { "bars" } else { "chimney_bars" }
        );
        let ([x, y], half, round, bottom, top) = plan_of(&b.shape);
        let cover = c.cover.is_some();
        // The top of the pad's lower bars, on which the uprights stand.
        let low = if block {
            bottom + si(c.cover)
        } else {
            let f = self.footing.as_ref().or(self.slab.as_ref());
            let pad = f.map_or(0.0, |f| f.pad_height.si());
            let lies = parts.pad.map_or(si(c.cover), |p| {
                let d = |m: &Option<crate::steel::Mat>| si(m.as_ref().and_then(|m| m.diameter));
                si(p.cover.or(c.cover)) + d(&p.below_along) + d(&p.below_across)
            });
            match c.into_pad {
                Some(into) => bottom - into.si(),
                None => bottom - pad + lies,
            }
        };
        let whole = out.whole(
            &at,
            "the uprights",
            &[
                ("cover", cover),
                ("number", c.number.is_some()),
                ("diameter", c.diameter.is_some()),
            ],
        );
        if let (true, Some(n), Some(d)) = (whole, c.number, c.diameter) {
            let radius = bend_radius(c.bend_radius, d);
            let d = d.si();
            let lap = c.lap.filter(|_| !block);
            let head = c.head.map(Length::si);
            let head = head.filter(|_| out.can_be(&at, c.head_as, radius, "the uprights"));
            // Each kind of them: how far inside the face, from where to where.
            let mut row = |what: What, inset: Option<f64>, from: f64, to: f64, ends: [bool; 2]| {
                let Some(inset) = inset else { return };
                let r = half.map(|h| h - inset);
                for (k, (p, away)) in round_it(n, r, round).into_iter().enumerate() {
                    let on = |z: f64| [x + p[0], y + p[1], z];
                    let way = |sign: f64| [sign * away[0], sign * away[1], 0.0];
                    let mut line = match head.filter(|_| ends[0]) {
                        Some(length) => {
                            let turn = c.head_as.unwrap_or(Turn::Bend);
                            turned(on(to - d / 2.0), UP, way(-1.0), turn, length, radius)
                        }
                        None => vec![on(to)],
                    };
                    line.reverse();
                    line.extend(match c.foot.filter(|_| ends[1]) {
                        Some(foot) => turned(
                            on(from + d / 2.0),
                            scale(UP, -1.0),
                            way(1.0),
                            Turn::Bend,
                            foot.si(),
                            radius,
                        ),
                        None => vec![on(from)],
                    });
                    out.bar(b.foot, what, k + 1, (line, radius), d, &c.grade);
                }
            };
            let highest = top - si(c.cover);
            match lap {
                Some(lap) => {
                    let above = bottom + lap.si();
                    row(What::Starter, c.starter_inset(), low, above, [false, true]);
                    row(
                        What::Upright,
                        c.upright_inset(),
                        bottom,
                        highest,
                        [true, false],
                    );
                }
                None => row(What::Upright, c.upright_inset(), low, highest, [true; 2]),
            }
        }
        let Some(l) = &c.links else {
            out.lacks(&at, "no links round the uprights are given");
            return;
        };
        let at = format!("{at}.links");
        if !links_whole(out, &at, l, cover) {
            return;
        }
        let (Some(d), Some(s)) = (l.diameter, l.spacing) else {
            return;
        };
        let d = d.si();
        let inset = si(c.cover) + d / 2.0;
        let highest = top - inset;
        // Down to the pad; in a block down to its lowest bars.
        let lowest = if block {
            bottom + inset + c.foot.map_or(0.0, |_| si(c.diameter))
        } else {
            bottom + d / 2.0
        };
        let r = half.map(|h| h - inset);
        if highest < lowest || r[0] <= 0.0 || r[1] <= 0.0 {
            return;
        }
        let n = by_spacing(highest - lowest, s);
        let middle = (highest + lowest) / 2.0;
        for (k, z) in spread(n, (highest - lowest) / 2.0).enumerate() {
            let z = middle - z;
            let (line, once) = if round {
                let ring = circle([x, y, z], r[0]);
                (ring, Some(std::f64::consts::TAU * r[0]))
            } else {
                (rectangle([x, y, z], X, Y, r), None)
            };
            out.closed(b.foot, What::Link, k + 1, line, once, d, l.lap, &c.grade);
        }
    }
}

fn links_whole(out: &mut Inside, at: &str, l: &Links, cover: bool) -> bool {
    out.whole(
        at,
        "the links",
        &[
            ("cover", cover),
            ("diameter", l.diameter.is_some()),
            ("spacing", l.spacing.is_some_and(|s| s.si() > 0.0)),
        ],
    )
}

fn rectangle(at: [f64; 3], u: [f64; 3], v: [f64; 3], half: [f64; 2]) -> Vec<[f64; 3]> {
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|(a, b)| add(at, add(scale(u, a * half[0]), scale(v, b * half[1]))))
        .collect()
}

/// `n` uprights evenly round a circle of radius `r[0]` or a rectangle with
/// half its sides `r`: where, and the way outwards.
fn round_it(n: u32, r: [f64; 2], round: bool) -> Vec<([f64; 2], [f64; 2])> {
    if n == 0 || r[0] <= 0.0 || r[1] <= 0.0 {
        return Vec::new();
    }
    if round {
        return (0..n)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / f64::from(n);
                let away = [a.cos(), a.sin()];
                (away.map(|v| v * r[0]), away)
            })
            .collect();
    }
    let m = (n / 4).max(1);
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let normals = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
    let mut out = Vec::new();
    for side in 0..4 {
        let (a, b) = (corners[side], corners[(side + 1) % 4]);
        for k in 0..m {
            let t = f64::from(k) / f64::from(m);
            let p = [0, 1].map(|i| (a[i] + t * (b[i] - a[i])) * r[i]);
            let away = if k == 0 {
                a.map(|v| v * std::f64::consts::FRAC_1_SQRT_2)
            } else {
                normals[side]
            };
            out.push((p, away));
        }
    }
    out
}

/// The bars of the pad or slab `b`.
fn pad(out: &mut Inside, b: &Body, p: &PadBars, base: &str) {
    let ([x, y], half, _, bottom, top) = plan_of(&b.shape);
    let at = format!("{base}.pad_bars");
    let mats = p.mats();
    if mats.iter().all(|m| m.3.is_none()) {
        out.lacks(
            &at,
            "no bars are given: below and above, along and across the line",
        );
        return;
    }
    let cover = si(p.cover);
    let outer = p.outside.unwrap_or(Way::Along);
    let d_of = |above: bool, way: Way| {
        (mats.iter().find(|m| m.1 == above && m.2 == way))
            .and_then(|m| m.3?.diameter)
            .map_or(0.0, Length::si)
    };
    let is_bent = |above: bool, way: Way| {
        (mats.iter().find(|m| m.1 == above && m.2 == way))
            .is_some_and(|m| m.3.is_some_and(|m| m.bent.is_some()))
    };
    // The upper bars' ends go down inside the lower bars'.
    let extra = |above: bool, way: Way| {
        if above && is_bent(true, way) && is_bent(false, way) {
            d_of(false, way)
        } else {
            0.0
        }
    };
    for (key, above, way, mat) in mats {
        let Some(m) = mat else { continue };
        let what = match (above, way) {
            (false, Way::Along) => What::BelowAlong,
            (false, Way::Across) => What::BelowAcross,
            (true, Way::Along) => What::AboveAlong,
            (true, Way::Across) => What::AboveAcross,
        };
        let whole = out.whole(
            &format!("{at}.{key}"),
            &format!("the {}", what.words().replacen("bar", "bars", 1)),
            &[
                ("cover", p.cover.is_some()),
                ("diameter", m.diameter.is_some()),
                (
                    "spacing or number",
                    m.spacing.is_some() || m.number.is_some(),
                ),
            ],
        );
        let (true, Some(d)) = (whole, m.diameter) else {
            continue;
        };
        let radius = bend_radius(p.bend_radius, d);
        let d = d.si();
        let other = match way {
            Way::Along => Way::Across,
            Way::Across => Way::Along,
        };
        // (Run along y, side by side along x; or the other way round.)
        let (run, beside) = match way {
            Way::Along => (1, 0),
            Way::Across => (0, 1),
        };
        let lies = cover
            + if way == outer {
                0.0
            } else {
                d_of(above, outer)
            }
            + d / 2.0;
        let z = if above { top - lies } else { bottom + lies };
        let bent = m.bent.map(Length::si).filter(|_| {
            let at = format!("{at}.{key}");
            out.can_be(&at, m.bent_as, radius, "the bars")
        });
        let end = half[run] - cover - bent.map_or(0.0, |_| d / 2.0 + extra(above, way));
        // Inside the bent ends of the bars across them.
        let ends = ([false, true].into_iter())
            .filter(|a| is_bent(*a, other))
            .map(|a| extra(a, other) + d_of(a, other))
            .fold(0.0, f64::max);
        let range = half[beside] - cover - ends - d / 2.0;
        let Some(n) = m.count(2.0 * range).filter(|_| end > 0.0 && range >= 0.0) else {
            continue;
        };
        for (k, off) in spread(n, range).enumerate() {
            let point = |along: f64, z: f64| {
                let mut p = [x, y, z];
                p[run] += along;
                p[beside] += off;
                p
            };
            let line = both_ends(
                [point(-end, z), point(end, z)],
                scale(UP, if above { -1.0 } else { 1.0 }),
                bent.map(|b| (b, m.bent_as)),
                radius,
            );
            out.bar(b.foot, what, k + 1, (line, radius), d, &p.grade);
        }
    }
}

/// The bars of the beam `b` between two of `feet`.
fn beam(out: &mut Inside, b: &Body, bars: &BeamBars, feet: &[[f64; 3]]) {
    let (at, half, _, bottom, top) = plan_of(&b.shape);
    let run = b.runs(feet);
    let beside = 1 - run;
    let nr = |out: &Inside, what: What| out.bars.iter().filter(|x| x.what == what).count() + 1;
    let cover = si(bars.cover);
    let link = si(bars.links.as_ref().and_then(|l| l.diameter));
    if bars.above.is_none() && bars.below.is_none() {
        out.lacks("frame.bars", "no bars are given: above and below");
    } else if bars.into.is_none() {
        out.lacks(
            "frame.bars",
            "how far the bars go on into the footings is not given: they end where the beam does",
        );
    }
    let row = |out: &mut Inside, row: &Option<Row>, above: bool| {
        let Some(r) = row else { return };
        let (key, called, what) = if above {
            ("frame.bars.above", "the upper bars", What::BeamAbove)
        } else {
            ("frame.bars.below", "the lower bars", What::BeamBelow)
        };
        let whole = out.whole(
            key,
            called,
            &[
                ("cover", bars.cover.is_some()),
                ("number", r.number.is_some()),
                ("diameter", r.diameter.is_some()),
            ],
        );
        let (true, Some(n), Some(d)) = (whole, r.number, r.diameter) else {
            return;
        };
        let radius = bend_radius(bars.bend_radius, d);
        let d = d.si();
        let lies = cover + link + d / 2.0;
        // (Where they cross, the other beams' bars, as thick, lie next to the
        // link: these lie inside them.)
        let is_higher = |w: Way| (w == Way::Along) == (run == 1);
        let inside = match bars.higher {
            Some(w) if is_higher(w) != above => d,
            _ => 0.0,
        };
        let z = if above {
            top - lies - inside
        } else {
            bottom + lies + inside
        };
        let bent = (bars.bent.map(Length::si))
            .filter(|_| out.can_be("frame.bars", bars.bent_as, radius, "the bars"));
        let end = half[run] + si(bars.into) - bent.map_or(0.0, |_| d / 2.0);
        for off in spread(n.min(200) as usize, half[beside] - lies) {
            let line = [-end, end].map(|v| {
                let mut p = [at[0], at[1], z];
                p[run] += v;
                p[beside] += off;
                p
            });
            let line = both_ends(
                line,
                scale(UP, if above { -1.0 } else { 1.0 }),
                bent.map(|b| (b, bars.bent_as)),
                radius,
            );
            let nr = nr(out, what);
            out.bar(None, what, nr, (line, radius), d, &bars.grade);
        }
    };
    row(out, &bars.above, true);
    row(out, &bars.below, false);
    let Some(l) = &bars.links else {
        out.lacks("frame.bars", "no links round the bars are given");
        return;
    };
    if !links_whole(out, "frame.bars.links", l, bars.cover.is_some()) {
        return;
    }
    let (Some(d), Some(s)) = (l.diameter, l.spacing) else {
        return;
    };
    let d = d.si();
    let inset = cover + d / 2.0;
    let (wide, high) = (half[beside] - inset, (top - bottom) / 2.0 - inset);
    let end = half[run] - d / 2.0;
    if wide <= 0.0 || high <= 0.0 || end <= 0.0 {
        return;
    }
    let side = if beside == 0 { X } else { Y };
    for off in spread(by_spacing(2.0 * end, s), end) {
        let mut p = [at[0], at[1], (top + bottom) / 2.0];
        p[run] += off;
        let line = rectangle(p, side, [0.0, 0.0, 1.0], [wide, high]);
        let nr = nr(out, What::BeamLink);
        out.closed(None, What::BeamLink, nr, line, None, d, l.lap, &bars.grade);
    }
}

/// The rings round the heads of the piles among `bodies`.
fn rings(out: &mut Inside, bodies: &[Body], h: &HeadBars, base: &str) {
    let at = format!("{base}.pile_head_bars");
    let whole = out.whole(
        &at,
        "the rings",
        &[
            ("number", h.number.is_some()),
            ("diameter", h.diameter.is_some()),
            ("ring", h.ring.is_some()),
            ("first", h.first.is_some()),
            ("spacing", h.spacing.is_some() || h.number == Some(1)),
        ],
    );
    let (true, Some(d), Some(ring)) = (whole, h.diameter, h.ring) else {
        return;
    };
    let mut nr: BTreeMap<Option<usize>, usize> = BTreeMap::new();
    for b in bodies.iter().filter(|b| b.part == Part::Pile) {
        let Shape::Round { from, to, .. } = b.shape else {
            continue;
        };
        let down = sub(to, from);
        for z in h.levels() {
            // (On the pile's own line, leaning with it.)
            let on = add(from, scale(down, z / down[2]));
            let n = nr.entry(b.foot).or_default();
            *n += 1;
            let r = ring.si() / 2.0;
            let line = circle(on, r);
            let once = std::f64::consts::TAU * r;
            out.closed(
                b.foot,
                What::Ring,
                *n,
                line,
                Some(once),
                d.si(),
                h.lap,
                &h.grade,
            );
        }
    }
}

/// `v` square to the unit vector `a`, a unit vector.
fn square_to(v: [f64; 3], a: [f64; 3]) -> [f64; 3] {
    let w = sub(v, scale(a, dot(v, a)));
    scale(w, 1.0 / norm(w).max(1e-12))
}

/// The leg's stub under the foot `k` at `foot`.
fn stub(out: &mut Inside, k: usize, foot: [f64; 3], s: &Stub, profiles: &Profiles, base: &str) {
    let at = format!("{base}.stub");
    let leg = profiles.legs.get(k).and_then(Option::as_ref);
    let profile = if s.section.is_empty() {
        leg.and_then(|l| l.profile.as_ref())
    } else {
        let p = profiles.sections.get(&s.section);
        if p.is_none() {
            out.lacks(
                &format!("{at}.section"),
                format!("{} is not in the section library", s.section),
            );
            return;
        }
        p
    };
    let Some(profile) = profile else {
        out.lacks(
            &at,
            "not drawn and not counted: the leg's profile is not known here. The structure's legs \
             need a section, or name one",
        );
        return;
    };
    let whole = out.whole(
        &at,
        "the stub",
        &[
            ("length", s.length.is_some()),
            ("follows", s.follows.is_some()),
        ],
    );
    let (true, Some(length), Some(follows)) = (whole, s.length, s.follows) else {
        return;
    };
    let length = length.si();
    let down = match (follows, leg) {
        (Follows::Leg, Some(l)) => l.down,
        (Follows::Leg, None) => {
            out.lacks(&at, "the leg's slope is not known here: drawn upright");
            [0.0, 0.0, -1.0]
        }
        (Follows::Upright, _) => [0.0, 0.0, -1.0],
    };
    let (y, z) = leg.map_or((X, Y), |l| (l.axes[0], l.axes[1]));
    let y = square_to(y, down);
    let turn = cross(down, y);
    let z = if dot(turn, z) < 0.0 {
        scale(turn, -1.0)
    } else {
        turn
    };
    let to = |p: &[f64; 2], a: f64| {
        let q = add(scale(y, p[0]), scale(z, p[1]));
        add(foot, add(q, scale(down, a)))
    };
    let rings = |all: &[Vec<[f64; 2]>]| -> Vec<Vec<[f64; 3]>> {
        (all.iter())
            .map(|o| o.iter().map(|p| to(p, 0.0)).collect())
            .collect()
    };
    let shape = Solid::Prism {
        outlines: rings(&profile.outlines),
        convex: rings(&profile.convex),
        through: scale(down, length),
    };
    out.piece(
        k,
        What::Stub,
        shape,
        profile.area.map(|a| a * length),
        Of {
            words: profile.name.clone(),
            density: profile.density,
            yields_at: s.yield_strength.map(Stress::si).or(profile.yields_at),
            thickness: profile.angle.map(|a| a.t),
            length: Some(length),
        },
    );
    if let Some(p) = &s.end_plate
        && out.whole(
            &format!("{at}.end_plate"),
            "the end plate",
            &[
                ("length", p.length.is_some()),
                ("width", p.width.is_some()),
                ("thickness", p.thickness.is_some()),
            ],
        )
    {
        let (l, w, t) = (si(p.length), si(p.width), si(p.thickness));
        // Its length on the side that lies more along the line.
        let half = if y[1].abs() >= y[0].abs() {
            [l / 2.0, w / 2.0]
        } else {
            [w / 2.0, l / 2.0]
        };
        let shape = block(to(&[0.0; 2], length), y, z, half, scale(down, t));
        let words = format!("plate {} x {} x {}", mm(l), mm(w), mm(t));
        let of = Of {
            words,
            ..Of::default()
        };
        out.piece(k, What::EndPlate, shape, Some(l * w * t), of);
    }
    for (j, c) in s.cleats.iter().enumerate() {
        let on = On {
            foot: k,
            at: format!("{at}.cleat.{j}"),
            called: format!("cleat {}", j + 1),
            profile,
            y,
            z,
            to: &to,
        };
        cleat(out, c, &on, profiles);
    }
}

/// A cleat as it bears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CleatShape {
    /// The edge at the stub's face on the underside of the leg that stands
    /// out, its two ends.
    pub edge: [[f64; 3]; 2],
    /// The way that leg stands out, a unit vector.
    pub out: [f64; 3],
    /// How far it does, m.
    pub out_by: f64,
    /// The height of the leg on the stub, m.
    pub flat: f64,
    /// The thickness of both, m.
    pub t: f64,
}

impl CleatShape {
    /// Its length along the flange, m.
    pub fn length(&self) -> f64 {
        norm(sub(self.edge[1], self.edge[0]))
    }
}

impl Piece {
    /// The shape of a [`What::Cleat`], as `cleat` draws it.
    pub fn as_cleat(&self) -> Option<CleatShape> {
        let (
            What::Cleat,
            Solid::Prism {
                outlines, through, ..
            },
        ) = (self.what, &self.shape)
        else {
            return None;
        };
        let [heel, tip, above_tip, .., top] = outlines.first()?.as_slice() else {
            return None;
        };
        let out = sub(*tip, *heel);
        let out_by = norm(out);
        Some(CleatShape {
            edge: [*heel, add(*heel, *through)],
            out: scale(out, 1.0 / out_by.max(1e-12)),
            out_by,
            flat: norm(sub(*top, *heel)),
            t: norm(sub(*above_tip, *tip)),
        })
    }
}

/// What a cleat is on.
struct On<'a> {
    foot: usize,
    at: String,
    called: String,
    profile: &'a Profile,
    y: [f64; 3],
    z: [f64; 3],
    /// A point of the section, so far down.
    to: &'a dyn Fn(&[f64; 2], f64) -> [f64; 3],
}

fn cleat(out: &mut Inside, c: &Cleat, on: &On, profiles: &Profiles) {
    let whole = out.whole(
        &on.at,
        &on.called,
        &[
            ("profile", !c.section.is_empty()),
            ("length", c.length.is_some()),
            ("flange", c.on.is_some()),
            ("depth", c.depth.is_some()),
            ("spacing", c.spacing.is_some() || c.number.unwrap_or(1) == 1),
        ],
    );
    let (true, Some(length), Some(flange)) = (whole, c.length, c.on) else {
        return;
    };
    let Some(own) = profiles.sections.get(&c.section) else {
        out.lacks(
            &format!("{}.section", on.at),
            format!("{} is not in the section library", c.section),
        );
        return;
    };
    let Some(angle) = own.angle else {
        out.lacks(
            &format!("{}.section", on.at),
            format!("not drawn and not counted: {} is not an angle", c.section),
        );
        return;
    };
    let Some(stub) = on.profile.angle else {
        out.lacks(
            &on.at,
            format!(
                "not drawn and not counted: cleats are placed on a stub that is one angle, {} is \
                 not",
                on.profile.name
            ),
        );
        return;
    };
    // The longer leg on the stub.
    let (flat, out_by, t) = (angle.b.max(angle.h), angle.b.min(angle.h), angle.t);
    let length = length.si();
    let y_along = on.y[1].abs() >= on.y[0].abs();
    let (along, across) = if y_along { (0, 1) } else { (1, 0) };
    let flanges: &[usize] = match flange {
        Flange::Along => &[along],
        Flange::Across => &[across],
        Flange::Both => &[along, across],
    };
    let bolts = c.bolts.map(|n| (n.min(100), c.bolt_diameter));
    if let Some((_, None)) = bolts {
        out.lacks(
            &on.at,
            format!("the bolts of {}: their diameter is not given", on.called),
        );
    } else if bolts.is_none() {
        out.lacks(
            &on.at,
            format!("how {} is fastened to the stub is not given", on.called),
        );
    }
    for depth in c.depths() {
        for &f in flanges {
            // f: the section's axis the flange lies along; its outer face is
            // towards the minus of the other one.
            let wide = [stub.b, stub.h][f];
            let middle = stub.heel[f] + wide / 2.0;
            let point = |along: f64, away: f64| {
                let mut p = [0.0; 2];
                p[f] = middle + along;
                p[1 - f] = stub.heel[1 - f] - away;
                p
            };
            let run = scale([on.y, on.z][f], length);
            let ring = |corners: &[[f64; 2]]| -> Vec<[f64; 3]> {
                (corners.iter())
                    .map(|q| (on.to)(&point(-length / 2.0, q[0]), depth - q[1]))
                    .collect()
            };
            let shape = Solid::Prism {
                outlines: vec![ring(&[
                    [0.0, 0.0],
                    [out_by, 0.0],
                    [out_by, t],
                    [t, t],
                    [t, flat],
                    [0.0, flat],
                ])],
                convex: vec![
                    ring(&[[0.0, 0.0], [out_by, 0.0], [out_by, t], [0.0, t]]),
                    ring(&[[0.0, t], [t, t], [t, flat], [0.0, flat]]),
                ],
                through: run,
            };
            let of = Of {
                words: own.name.clone(),
                density: own.density,
                yields_at: c.yield_strength.map(Stress::si).or(own.yields_at),
                thickness: Some(t),
                length: Some(length),
            };
            let volume = own.area.map(|a| a * length);
            out.piece(on.foot, What::Cleat, shape, volume, of);
            let Some((n, Some(d))) = bolts else { continue };
            let d = d.si();
            for b in 0..n {
                let along = length * ((f64::from(b) + 0.5) / f64::from(n) - 0.5);
                let up = depth - (flat + t) / 2.0;
                // Through both, one diameter out on either side.
                let ends = [t + d, -stub.t - d];
                let [from, to] = ends.map(|a| (on.to)(&point(along, a), up));
                let of = Of {
                    words: bolt_words(d, &c.bolt_grade),
                    ..Of::default()
                };
                let volume = Some(rod_volume(from, to, d));
                let shape = Solid::Rod {
                    from,
                    to,
                    diameter: d,
                };
                out.piece(on.foot, What::CleatBolt, shape, volume, of);
            }
        }
    }
}

fn bolt_words(d: f64, grade: &str) -> String {
    let grade = if grade.is_empty() {
        "grade not given"
    } else {
        grade
    };
    format!("\u{d8} {}, {grade}", mm(d))
}

fn rod_volume(from: [f64; 3], to: [f64; 3], d: f64) -> f64 {
    norm(sub(to, from)) * std::f64::consts::FRAC_PI_4 * d * d
}

/// The base plate over the foot `k` at `foot`: the top of the concrete.
fn plate(out: &mut Inside, k: usize, foot: [f64; 3], p: &BasePlate, base: &str) {
    let at = format!("{base}.base_plate");
    let grout = si(p.grout);
    let up = |z: f64| [foot[0], foot[1], foot[2] + z];
    let whole = out.whole(
        &at,
        "the base plate",
        &[
            (
                "its sides or diameter",
                p.diameter.is_some() || (p.length.is_some() && p.width.is_some()),
            ),
            ("thickness", p.thickness.is_some()),
        ],
    );
    let t = si(p.thickness);
    if whole {
        for (what, z, high) in [(What::Grout, 0.0, grout), (What::BasePlate, grout, t)] {
            if high <= 0.0 {
                continue;
            }
            let (shape, area, words) = match (p.diameter, p.length, p.width) {
                (Some(d), ..) => (
                    Solid::Rod {
                        from: up(z),
                        to: up(z + high),
                        diameter: d.si(),
                    },
                    std::f64::consts::FRAC_PI_4 * d.si().powi(2),
                    format!("round plate \u{d8} {} x {}", mm(d.si()), mm(high)),
                ),
                (None, l, w) => (
                    block(up(z), X, Y, [si(w) / 2.0, si(l) / 2.0], [0.0, 0.0, high]),
                    si(l) * si(w),
                    format!("plate {} x {} x {}", mm(si(l)), mm(si(w)), mm(high)),
                ),
            };
            let of = Of {
                words: if what == What::Grout {
                    "grout".into()
                } else {
                    words
                },
                ..Of::default()
            };
            out.piece(k, what, shape, Some(area * high), of);
        }
    }
    match &p.bolts {
        Some(b) => anchors(out, k, foot, b, grout + t, &at),
        None => out.lacks(&at, "no anchor bolts are given"),
    }
    if let Some(key) = &p.shear_key
        && out.whole(
            &format!("{at}.shear_key"),
            "the shear key",
            &[
                ("length", key.length.is_some()),
                ("width", key.width.is_some()),
                ("depth", key.depth.is_some()),
            ],
        )
    {
        let (l, w, d) = (si(key.length), si(key.width), si(key.depth));
        let high = d + grout;
        let shape = block(up(grout), X, Y, [w / 2.0, l / 2.0], [0.0, 0.0, -high]);
        let words = format!("block {} x {} x {}", mm(l), mm(w), mm(high));
        let of = Of {
            words,
            ..Of::default()
        };
        out.piece(k, What::ShearKey, shape, Some(l * w * high), of);
    }
}

fn anchors(out: &mut Inside, k: usize, foot: [f64; 3], b: &AnchorBolts, over: f64, at: &str) {
    let at = format!("{at}.bolts");
    let places = b.places();
    let whole = out.whole(
        &at,
        "the anchor bolts",
        &[
            ("where they are", !places.is_empty()),
            ("diameter", b.diameter.is_some()),
            ("length", b.length.is_some()),
        ],
    );
    let (true, Some(d), Some(length)) = (whole, b.diameter, b.length) else {
        return;
    };
    let (d, length) = (d.si(), length.si());
    let sized = match b.end {
        None => {
            out.lacks(&at, "what holds the anchor bolts at their end is not given");
            None
        }
        Some(e) => {
            let thick = b.end_thickness.is_some() || e == BoltEnd::Hook;
            out.whole(
                &at,
                &format!("the {} at the bolts' ends", e.words()),
                &[("size", b.end_size.is_some()), ("thickness", thick)],
            )
            .then_some(e)
        }
    };
    let mirror = outwards(foot);
    let (side, thick) = (si(b.end_size), si(b.end_thickness));
    for p in places {
        let x = foot[0] + mirror[0] * p[0];
        let y = foot[1] + mirror[1] * p[1];
        let end = [x, y, foot[2] - length];
        let from = [x, y, foot[2] + over];
        let shape = Solid::Rod {
            from,
            to: end,
            diameter: d,
        };
        let of = Of {
            words: bolt_words(d, &b.grade),
            length: Some(length + over),
            ..Of::default()
        };
        out.piece(
            k,
            What::AnchorBolt,
            shape,
            Some(rod_volume(from, end, d)),
            of,
        );
        let (shape, volume, words) = match sized {
            None => continue,
            Some(BoltEnd::Hook) => {
                // Towards the middle; one that is there along the line.
                let to = [foot[0] - x, foot[1] - y];
                let far = to[0].hypot(to[1]);
                let way = if far > 1e-9 {
                    to.map(|v| v / far)
                } else {
                    [0.0, 1.0]
                };
                let tip = [end[0] + way[0] * side, end[1] + way[1] * side, end[2]];
                let shape = Solid::Rod {
                    from: end,
                    to: tip,
                    diameter: d,
                };
                let words = format!("hook, {} of the bolt", mm(side));
                (shape, rod_volume(end, tip, d), words)
            }
            Some(BoltEnd::Nut) => {
                let r = side / 3f64.sqrt();
                let ring: Vec<[f64; 3]> = (0..6)
                    .map(|k| {
                        let (sin, cos) = (f64::from(k) * std::f64::consts::FRAC_PI_3).sin_cos();
                        [x + r * cos, y + r * sin, end[2]]
                    })
                    .collect();
                let shape = Solid::Prism {
                    outlines: vec![ring.clone()],
                    convex: vec![ring],
                    through: [0.0, 0.0, thick],
                };
                // Six-sided, `side` across, less the bolt in it.
                let six = side * side * 3f64.sqrt() / 2.0;
                let volume = (six - std::f64::consts::FRAC_PI_4 * d * d) * thick;
                (shape, volume, format!("nut {} x {}", mm(side), mm(thick)))
            }
            Some(BoltEnd::Plate) => {
                let shape = block(end, X, Y, [side / 2.0; 2], [0.0, 0.0, thick]);
                let volume = (side * side - std::f64::consts::FRAC_PI_4 * d * d) * thick;
                let words = format!("plate {} x {} x {}", mm(side), mm(side), mm(thick));
                (shape, volume, words)
            }
        };
        let of = Of {
            words,
            ..Of::default()
        };
        out.piece(k, What::BoltEnd, shape, Some(volume.max(0.0)), of);
    }
}
