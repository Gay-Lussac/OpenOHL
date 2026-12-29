// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where the measures of a foundation are in space: for each the face it
//! moves, the way that face goes as the measure grows, and by how much. What
//! is dragged in the 3D view and in the Section ([`crate::handles`]) is read
//! from here, so both do the same.

use std::borrow::Cow;

use ohl_foundation_model::bodies::{Body, Part, Shape};
use ohl_foundation_model::foundation::FoundationType;
use toml_edit::DocumentMut;

use crate::tree;

/// What a measure is dragged at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Under {
    /// What stands under this foot. (All feet stand on one type: the others
    /// follow.)
    Foot(usize),
    /// One of the beams, by its place among the bodies.
    Beam(usize),
    /// What stands under all feet.
    All,
}

/// How a measure grows with the way its face goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Grows {
    /// So much for each metre.
    By(f64),
    /// An angle, turned at a point so many metres away.
    Turns(f64),
}

/// A measure in space.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Measure {
    /// The way to it in the file.
    pub way: String,
    /// Its name.
    pub name: Cow<'static, str>,
    pub under: Under,
    /// Where it is taken hold of, m.
    pub at: [f64; 3],
    /// The way it goes as it grows, 1 long.
    pub out: [f64; 3],
    pub grows: Grows,
    /// What it is now, m or rad.
    pub value: f64,
    /// How it is marked once it is dragged (none: it needs no mark).
    pub mark: Option<Mark>,
}

/// What a depth that was found in the ground gets once it is dragged: it is no
/// longer what was found.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    /// The origin at this way becomes *assumed*: that of the borehole.
    Origin(String),
    /// A comment behind the value: the format has no origin for it.
    Comment,
}

const TO_CONFIRM: &str = "dragged in the Section, to be confirmed";

impl Mark {
    pub fn on(&self, d: &mut DocumentMut, way: &str) -> Result<(), String> {
        match self {
            Self::Origin(of) => tree::set(d, of, "assumed".into()),
            Self::Comment => {
                tree::remark(d, way, TO_CONFIRM);
                Ok(())
            }
        }
    }

    /// Said beside the pointer.
    pub fn words(&self) -> String {
        match self {
            Self::Origin(_) => {
                "To be confirmed: the borehole's values count as assumed from now on"
            }
            Self::Comment => "To be confirmed: said behind the depth in the file",
        }
        .to_owned()
    }
}

impl Measure {
    /// What it is once its face went `by` m the way it grows.
    pub fn moved(&self, by: f64) -> f64 {
        match self.grows {
            Grows::By(k) => self.value + k * by,
            Grows::Turns(far) => self.value + (by / far).atan(),
        }
    }

    pub fn is_angle(&self) -> bool {
        matches!(self.grows, Grows::Turns(_))
    }

    /// Whether it is the same one, of another moment.
    pub fn same(&self, other: &Self) -> bool {
        self.way == other.way && self.under == other.under
    }
}

/// The lowest and highest corner of a body that stands upright, and whether
/// it is round.
fn hull(s: &Shape) -> ([f64; 3], [f64; 3], bool) {
    match *s {
        Shape::Box { min, max } => (min, max, false),
        Shape::Round { from, to, diameter } => {
            let r = diameter / 2.0;
            let low = [from[0] - r, from[1] - r, from[2].min(to[2])];
            let high = [from[0] + r, from[1] + r, from[2].max(to[2])];
            (low, high, true)
        }
    }
}

const UP: [f64; 3] = [0.0, 0.0, 1.0];
pub(crate) const DOWN: [f64; 3] = [0.0, 0.0, -1.0];

/// Gathers the measures of one body after the other.
struct Found {
    out: Vec<Measure>,
}

impl Found {
    fn put(
        &mut self,
        (way, name): (&str, &'static str),
        under: Under,
        at: [f64; 3],
        out: [f64; 3],
        value: f64,
        per: f64,
    ) {
        self.out.push(Measure {
            way: way.to_owned(),
            name: name.into(),
            under,
            at,
            out,
            grows: Grows::By(per),
            value,
            mark: None,
        });
    }

    /// The face of `s` that looks to the side `i` (0: across the line, 1:
    /// along it), away from the middle of the structure: it goes half as far
    /// as the measure grows. `high`: where on its height, 0 to 1.
    fn side(&mut self, what: (&str, &'static str), under: Under, s: &Shape, i: usize, high: f64) {
        let (low, top, _) = hull(s);
        let mut at = [0, 1].map(|k| (low[k] + top[k]) / 2.0);
        let way = if at[i] < -1e-6 { -1.0 } else { 1.0 };
        let half = (top[i] - low[i]) / 2.0;
        at[i] += way * half;
        let mut out = [0.0; 3];
        out[i] = way;
        let z = low[2] + high * (top[2] - low[2]);
        self.put(what, under, [at[0], at[1], z], out, 2.0 * half, 2.0);
    }

    /// Both sides of a square, or a round one's diameter, taken hold of from
    /// either view.
    fn around(&mut self, what: (&str, &'static str), under: Under, s: &Shape, high: f64) {
        for i in [0, 1] {
            self.side(what, under, s, i, high);
        }
    }

    /// The underside of `s`, `depth` below the surface.
    fn deep(&mut self, what: (&str, &'static str), under: Under, s: &Shape, depth: f64) {
        let (low, top, _) = hull(s);
        let at = [(low[0] + top[0]) / 2.0, (low[1] + top[1]) / 2.0, low[2]];
        self.put(what, under, at, DOWN, depth, 1.0);
    }

    /// The top of `s`, off its middle: a chimney stands there.
    fn high(&mut self, what: (&str, &'static str), under: Under, s: &Shape) {
        const OFF: f64 = 0.35;
        let (low, top, _) = hull(s);
        let at = [0, 1].map(|i| {
            let middle = (low[i] + top[i]) / 2.0;
            let way = if middle < -1e-6 { -1.0 } else { 1.0 };
            middle + way * OFF * (top[i] - low[i])
        });
        let at = [at[0], at[1], top[2]];
        self.put(what, under, at, UP, top[2] - low[2], 1.0);
    }

    /// The surface below the foot at `foot`: the higher the foot stands above
    /// it, the lower it lies.
    fn above(&mut self, way: &str, foot: (usize, [f64; 3]), surface: f64, above: f64) {
        let (k, [x, y, _]) = foot;
        let what = (way, "Above ground");
        self.put(what, Under::Foot(k), [x, y, surface], DOWN, above, 1.0);
    }
}

/// The measures of `f` with the `bodies` it has under `feet`. One the file
/// does not give but takes from elsewhere (a pole as thick as the
/// structure's) is none of them.
pub(crate) fn measures(f: &FoundationType, bodies: &[Body], feet: &[[f64; 3]]) -> Vec<Measure> {
    let mut m = Found { out: Vec::new() };
    // (A corner is dragged by its beam, but for sides of its own.)
    let by_beams = f.by_its_beams();
    let own = (f.frame.as_ref().zip(f.footing.as_ref())).is_some_and(|(beam, foot)| {
        let differs = |side: f64| (side - beam.width.si()).abs() > 1e-6;
        differs(foot.width.si()) || differs(foot.length.si())
    });
    let foot_of = |b: &Body| Some((b.foot?, *feet.get(b.foot?)?));
    for (nr, b) in bodies.iter().enumerate() {
        let low = hull(&b.shape).0[2];
        let s = &b.shape;
        match (b.part, foot_of(b)) {
            (Part::Pole, Some((k, _))) => {
                let Some(e) = &f.embedded else { continue };
                let u = Under::Foot(k);
                m.deep(("embedded.depth", "Depth"), u, s, e.depth.si());
                if e.diameter.is_some() {
                    let what = ("embedded.diameter", "Diameter of the pole");
                    m.around(what, u, s, 0.35);
                }
            }
            (Part::Fill(_), Some((k, _))) => {
                let what = ("embedded.hole_diameter", "Diameter of the hole");
                m.around(what, Under::Foot(k), s, 0.7);
            }
            (Part::Block, Some((k, foot))) => {
                let Some(of) = &f.block else { continue };
                let u = Under::Foot(k);
                if of.diameter.is_some() {
                    m.around(("block.diameter", "Diameter"), u, s, 0.5);
                } else {
                    m.side(("block.width", "Across the line"), u, s, 0, 0.5);
                    m.side(("block.length", "Along the line"), u, s, 1, 0.5);
                }
                let depth = of.depth.si();
                m.deep(("block.depth", "Depth"), u, s, depth);
                let above = of.above_ground.si();
                m.above("block.above_ground", (k, foot), low + depth, above);
            }
            (Part::Pad, Some((k, foot))) => {
                let Some(of) = &f.footing else { continue };
                let u = Under::Foot(k);
                let depth = of.depth.si();
                if by_beams {
                    if own {
                        m.side(("footing.width", "Corner across the line"), u, s, 0, 0.5);
                        m.side(("footing.length", "Corner along the line"), u, s, 1, 0.5);
                    }
                } else {
                    m.side(("footing.width", "Pad across the line"), u, s, 0, 0.5);
                    m.side(("footing.length", "Pad along the line"), u, s, 1, 0.5);
                    m.high(("footing.pad_height", "Height of the pad"), u, s);
                    m.deep(("footing.depth", "Depth"), u, s, depth);
                }
                let above = of.above_ground.si();
                m.above("footing.above_ground", (k, foot), low + depth, above);
                piles(&mut m, f, (k, foot), low);
            }
            (Part::Slab, _) => {
                let Some(of) = &f.slab else { continue };
                let u = Under::All;
                m.side(("slab.width", "Slab across the line"), u, s, 0, 0.5);
                m.side(("slab.length", "Slab along the line"), u, s, 1, 0.5);
                m.high(("slab.pad_height", "Height of the slab"), u, s);
                m.deep(("slab.depth", "Depth"), u, s, of.depth.si());
            }
            (Part::Chimney, Some((k, foot))) => {
                let (table, height) = match (&f.footing, &f.slab) {
                    (Some(_), _) => ("footing", None),
                    (_, Some(s)) => ("slab", Some((s.depth, s.pad_height, s.above_ground))),
                    _ => continue,
                };
                let (key, name) = match hull(s).2 {
                    true => ("chimney_diameter", "Diameter of the chimney"),
                    false => ("chimney_width", "Side of the chimney"),
                };
                let way = format!("{table}.{key}");
                m.around((&way, name), Under::Foot(k), s, 0.5);
                if let Some((depth, pad, above)) = height {
                    let surface = low - pad.si() + depth.si();
                    m.above("slab.above_ground", (k, foot), surface, above.si());
                }
            }
            (Part::Beam, _) => {
                let Some(of) = &f.frame else { continue };
                let u = Under::Beam(nr);
                let (low, top, _) = hull(s);
                let across = 1 - b.runs(feet);
                m.side(("frame.width", "Width of a beam"), u, s, across, 0.5);
                let at = [0, 1].map(|i| (low[i] + top[i]) / 2.0);
                let (x, y) = (at[0], at[1]);
                let what = ("frame.height", "Height of a beam");
                m.put(what, u, [x, y, top[2]], UP, of.height.si(), 1.0);
                let what = ("frame.underside", "Underside of the beams");
                m.put(what, u, [x, y, low[2]], DOWN, of.underside.si(), 1.0);
            }
            _ => {}
        }
    }
    m.out
}

/// The length and the lean of every row of piles, at the first of it under
/// the foot `k`, the pad's underside at `bottom`.
fn piles(m: &mut Found, f: &FoundationType, (k, foot): (usize, [f64; 3]), bottom: f64) {
    /// Where a pile is leaned, as a part of its length.
    const LEANS: f64 = 0.6;
    let Some(footing) = &f.footing else { return };
    let mirrored = [0, 1].map(|i| if foot[i] < -1e-6 { -1.0 } else { 1.0 });
    for (n, row) in footing.piles.iter().enumerate() {
        let Some(head) = row.at.first() else { continue };
        let from = [
            foot[0] + mirrored[0] * head[0].si(),
            foot[1] + mirrored[1] * head[1].si(),
            bottom,
        ];
        let [x, y, z] = row.axis();
        let axis = [mirrored[0] * x, mirrored[1] * y, -z];
        let on = |far: f64| [0, 1, 2].map(|i| from[i] + far * axis[i]);
        let long = row.length.si();
        let way = format!("footing.pile.{n}.length");
        let what = (way.as_str(), "Length of the piles");
        m.put(what, Under::Foot(k), on(long), axis, long, 1.0);
        // (Upright, it is not known which way it would lean.)
        let Some(towards) = row.towards else { continue };
        let (right, ahead) = towards.si().sin_cos();
        let (sin, cos) = row.rake.si().sin_cos();
        let far = LEANS * long;
        m.out.push(Measure {
            way: format!("footing.pile.{n}.rake"),
            name: "Lean of the piles".into(),
            under: Under::Foot(k),
            at: on(far),
            out: [mirrored[0] * cos * right, mirrored[1] * cos * ahead, sin],
            grows: Grows::Turns(far),
            value: row.rake.si(),
            mark: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms;
    use crate::tree;

    const FEET: [[f64; 3]; 4] = [
        [3.0, 3.0, 0.0],
        [-3.0, 3.0, 0.0],
        [-3.0, -3.0, 0.0],
        [3.0, -3.0, 0.0],
    ];

    /// Text by hand: every shape with all its measures, invented.
    const PADS: &str = "id = \"a\"\n[footing]\nlength = \"2.4 m\"\nwidth = \"2.0 m\"\npad_height = \
        \"0.5 m\"\nchimney_width = \"0.6 m\"\ndepth = \"2.0 m\"\nabove_ground = \"0.3 m\"\n\
        [[footing.pile]]\nat = [[\"0.7 m\", \"0.8 m\"]]\nrake = \"15 deg\"\ntowards = \"60 deg\"\n\
        length = \"9 m\"\nbond_length = \"5 m\"\ndiameter = \"200 mm\"\nbar_diameter = \"50 mm\"\n\
        [frame]\nwidth = \"0.5 m\"\nheight = \"0.8 m\"\nunderside = \"1.6 m\"\non_ground = \
        true\norigin = \"assumed\"\n";
    const SLAB: &str = "id = \"a\"\n[slab]\nlength = \"9 m\"\nwidth = \"8.5 m\"\npad_height = \"0.6 \
        m\"\nchimney_diameter = \"0.7 m\"\ndepth = \"1.8 m\"\nabove_ground = \"0.2 m\"\n";
    const BLOCK: &str = "id = \"a\"\n[block]\nlength = \"2.4 m\"\nwidth = \"2.0 m\"\ndepth = \"2.0 \
        m\"\nabove_ground = \"0.2 m\"\n";
    const ROUND: &str = "id = \"a\"\n[block]\ndiameter = \"2.4 m\"\ndepth = \"2.0 m\"\n";
    const POLE: &str = "id = \"a\"\n[embedded]\ndepth = \"2.2 m\"\ndiameter = \"0.4 \
        m\"\nhole_diameter = \"0.8 m\"\n";

    fn of(text: &str, feet: &[[f64; 3]]) -> Vec<Measure> {
        let f: FoundationType = toml::from_str(text).unwrap();
        measures(&f, &f.bodies(feet, None), feet)
    }

    /// Every measure is the file's at its way, has its field, and does what
    /// it says: written as much more, its face lies where it was dragged to.
    #[test]
    fn a_face_goes_where_it_is_dragged_to() {
        const BY: f64 = 0.07;
        let mut seen = std::collections::BTreeSet::new();
        for (text, feet) in [
            (PADS, &FEET[..]),
            (SLAB, &FEET[..]),
            (BLOCK, &[[0.0; 3]][..]),
            (ROUND, &[[0.0; 3]][..]),
            (POLE, &[[0.0; 3]][..]),
        ] {
            let all = of(text, feet);
            for (nr, m) in all.iter().enumerate() {
                seen.insert(m.way.clone());
                assert!(forms::field(forms::FOUNDATION, &m.way).is_some(), "{m:?}");
                let long = m.out.iter().map(|v| v * v).sum::<f64>();
                assert!((long - 1.0).abs() < 1e-12, "{m:?}");
                let mut d: toml_edit::DocumentMut = text.parse().unwrap();
                // (A lean goes round: its face leaves the straight way.)
                let by = if m.is_angle() { 1e-4 } else { BY };
                let value: toml_edit::Value = match m.is_angle() {
                    true => format!("{} deg", m.moved(by).to_degrees()).into(),
                    false => format!("{} m", m.moved(by)).into(),
                };
                tree::set(&mut d, &m.way, value).unwrap();
                let after = &of(&d.to_string(), feet)[nr];
                assert!(after.same(m));
                for i in 0..3 {
                    let wanted = m.at[i] + by * m.out[i];
                    // (The place on a face can go along with its size.)
                    if m.out[i].abs() > 1e-9 {
                        let off = (after.at[i] - wanted).abs();
                        assert!(off < 1e-6, "{} {:?}: off by {off}", m.way, m.under);
                    }
                }
            }
        }
        let known: Vec<&str> = seen.iter().map(String::as_str).collect();
        assert_eq!(
            known,
            [
                "block.above_ground",
                "block.depth",
                "block.diameter",
                "block.length",
                "block.width",
                "embedded.depth",
                "embedded.diameter",
                "embedded.hole_diameter",
                "footing.above_ground",
                "footing.chimney_width",
                "footing.depth",
                "footing.length",
                "footing.pad_height",
                "footing.pile.0.length",
                "footing.pile.0.rake",
                "footing.width",
                "frame.height",
                "frame.underside",
                "frame.width",
                "slab.above_ground",
                "slab.chimney_diameter",
                "slab.depth",
                "slab.length",
                "slab.pad_height",
                "slab.width",
            ]
        );
    }

    /// A pole as thick as the structure's has no diameter of its own to drag.
    #[test]
    fn what_the_file_does_not_give_is_not_dragged() {
        let f: FoundationType = toml::from_str("id = \"a\"\n[embedded]\ndepth = 2\n").unwrap();
        let feet = [[0.0; 3]];
        let all = measures(&f, &f.bodies(&feet, Some(0.4)), &feet);
        let ways: Vec<&str> = all.iter().map(|m| m.way.as_str()).collect();
        assert_eq!(ways, ["embedded.depth"]);
    }
}
