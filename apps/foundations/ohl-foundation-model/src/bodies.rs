// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation's bodies in space, from its measures alone: what a drawing
//! needs ([`FoundationType::bodies`]). Coordinates are those of the
//! structure's feet: x right of the line, y ahead, z up, m.

use ohl_core::units::Length;

use crate::foundation::{Fill, FoundationType};

/// What a body is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// A block of concrete.
    Block,
    /// The pad of a footing.
    Pad,
    /// The slab under all legs.
    Slab,
    /// What leads from the pad up to the leg.
    Chimney,
    /// A beam between two footings.
    Beam,
    /// A pole's end in the ground.
    Pole,
    /// What its hole is filled with; true: concrete.
    Fill(bool),
    /// A micropile.
    Pile,
}

/// The shape of a body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Upright, its sides along x and y.
    Box {
        /// The lowest corner.
        min: [f64; 3],
        /// The highest.
        max: [f64; 3],
    },
    /// Round, between two points on its axis.
    Round {
        /// One end.
        from: [f64; 3],
        /// The other.
        to: [f64; 3],
        /// Its diameter.
        diameter: f64,
    },
}

/// A body of a foundation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// The foot it stands under, by index (none: of all of them).
    pub foot: Option<usize>,
    /// What it is.
    pub part: Part,
    /// Its shape.
    pub shape: Shape,
}

/// An upright box about `middle`, `size` across and along, between two
/// levels.
fn upright(middle: [f64; 2], size: [f64; 2], bottom: f64, top: f64) -> Shape {
    let at = |s: f64, z: f64| {
        [
            middle[0] + s * size[0] / 2.0,
            middle[1] + s * size[1] / 2.0,
            z,
        ]
    };
    Shape::Box {
        min: at(-1.0, bottom),
        max: at(1.0, top),
    }
}

fn round([x, y]: [f64; 2], diameter: f64, bottom: f64, top: f64) -> Shape {
    Shape::Round {
        from: [x, y, top],
        to: [x, y, bottom],
        diameter,
    }
}

/// Which way what is given under the leg ahead on the right points under the
/// foot at `foot`, across and along: mirrored under the others.
pub(crate) fn outwards(foot: [f64; 3]) -> [f64; 2] {
    [0, 1].map(|i| if foot[i] < -1e-6 { -1.0 } else { 1.0 })
}

/// Round with `diameter`, else square with `side`.
fn either(
    at: [f64; 2],
    side: Option<Length>,
    diameter: Option<Length>,
    bottom: f64,
    top: f64,
) -> Option<Shape> {
    match (diameter, side) {
        (Some(d), _) => Some(round(at, d.si(), bottom, top)),
        (None, Some(s)) => Some(upright(at, [s.si(); 2], bottom, top)),
        (None, None) => None,
    }
}

impl FoundationType {
    /// How far the surface of the ground lies under the foot, m.
    pub fn above_ground(&self) -> f64 {
        (self.block.as_ref().map(|b| b.above_ground))
            .or(self.footing.as_ref().map(|f| f.above_ground))
            .or(self.slab.as_ref().map(|f| f.above_ground))
            .map_or(0.0, Length::si)
    }

    /// Its bodies under `feet`, the points where the structure's legs or its
    /// pole meet it. `pole`: the pole's diameter at the ground, for a type
    /// that does not give its own.
    ///
    /// What does not fit the feet is left out, not moved: a frame's beams and
    /// a slab need four feet on the corners of a rectangle along and across
    /// the line (the calculation refuses others and says so).
    pub fn bodies(&self, feet: &[[f64; 3]], pole: Option<f64>) -> Vec<Body> {
        let mut out = Vec::new();
        for (k, &foot) in feet.iter().enumerate() {
            self.under(foot, pole, &mut |part, shape| {
                out.push(Body {
                    foot: Some(k),
                    part,
                    shape,
                });
            });
        }
        if let Some([low, high]) = on_corners(feet) {
            self.between(low, high, &mut |part, shape| {
                out.push(Body {
                    foot: None,
                    part,
                    shape,
                });
            });
        }
        out
    }

    /// The same where each foot stands `higher` above its surface than given,
    /// m: as deep below its own surface, its chimney so much longer.
    pub fn bodies_higher(&self, feet: &[[f64; 3]], higher: &[f64], pole: Option<f64>) -> Vec<Body> {
        if higher.iter().all(|h| *h == 0.0) {
            return self.bodies(feet, pole);
        }
        let more = |k: usize| higher.get(k).copied().unwrap_or(0.0);
        let lower: Vec<[f64; 3]> = (feet.iter().enumerate())
            .map(|(k, [x, y, z])| [*x, *y, z - more(k)])
            .collect();
        let mut out = self.bodies(&lower, pole);
        for b in &mut out {
            let more = b.foot.filter(|_| b.part == Part::Chimney).map_or(0.0, more);
            match &mut b.shape {
                Shape::Box { max, .. } => max[2] += more,
                Shape::Round { from, to, .. } => {
                    let top = if from[2] > to[2] { from } else { to };
                    top[2] += more;
                }
            }
        }
        out
    }

    /// What stands under one foot.
    fn under(&self, foot: [f64; 3], pole: Option<f64>, put: &mut impl FnMut(Part, Shape)) {
        let at = [foot[0], foot[1]];
        let surface = foot[2] - self.above_ground();
        let depth = |d: Length| surface - d.si();
        if let Some(e) = &self.embedded {
            let own = e.diameter.map(Length::si).or(pole);
            if let Some(d) = own {
                put(Part::Pole, round(at, d, depth(e.depth), surface));
            }
            if let Some(h) = e.hole_diameter.filter(|h| own.is_none_or(|d| h.si() > d)) {
                let concrete = e.fill == Some(Fill::Concrete);
                put(
                    Part::Fill(concrete),
                    round(at, h.si(), depth(e.depth), surface),
                );
            }
        }
        if let Some(b) = &self.block {
            let (bottom, top) = (depth(b.depth), foot[2]);
            match (b.length, b.width, b.diameter) {
                (Some(l), Some(w), _) => {
                    put(Part::Block, upright(at, [w.si(), l.si()], bottom, top));
                }
                (_, _, Some(d)) => put(Part::Block, round(at, d.si(), bottom, top)),
                _ => {}
            }
        }
        if let Some(f) = &self.footing {
            let bottom = depth(f.depth);
            let pad_top = bottom + f.pad_height.si();
            put(
                Part::Pad,
                upright(at, [f.width.si(), f.length.si()], bottom, pad_top),
            );
            if let Some(c) = either(at, f.chimney_width, f.chimney_diameter, pad_top, foot[2]) {
                put(Part::Chimney, c);
            }
            // The rows are given under the leg ahead on the right.
            let out = outwards(foot);
            for row in &f.piles {
                let axis = row.axis();
                for head in &row.at {
                    let from = [
                        foot[0] + out[0] * head[0].si(),
                        foot[1] + out[1] * head[1].si(),
                        bottom,
                    ];
                    let long = row.length.si();
                    put(
                        Part::Pile,
                        Shape::Round {
                            from,
                            to: [
                                from[0] + out[0] * axis[0] * long,
                                from[1] + out[1] * axis[1] * long,
                                from[2] - axis[2] * long,
                            ],
                            diameter: row.diameter.si(),
                        },
                    );
                }
            }
        }
        if let Some(s) = &self.slab
            && let Some(c) = either(
                at,
                s.chimney_width,
                s.chimney_diameter,
                depth(s.depth) + s.pad_height.si(),
                foot[2],
            )
        {
            put(Part::Chimney, c);
        }
    }

    /// What ties four feet on the corners `low` and `high` of a rectangle.
    fn between(&self, low: [f64; 3], high: [f64; 3], put: &mut impl FnMut(Part, Shape)) {
        let surface = low[2] - self.above_ground();
        let middle = [0, 1].map(|i| (low[i] + high[i]) / 2.0);
        if let Some(s) = &self.slab {
            let bottom = surface - s.depth.si();
            put(
                Part::Slab,
                upright(
                    middle,
                    [s.width.si(), s.length.si()],
                    bottom,
                    bottom + s.pad_height.si(),
                ),
            );
        }
        let (Some(b), Some(f)) = (&self.frame, &self.footing) else {
            return;
        };
        // Clear between the pads where it lies in them, else between the
        // chimneys: a beam stops where the body it is cast to begins.
        let bottom = surface - b.underside.si();
        let top = bottom + b.height.si();
        let pad_top = surface - f.depth.si() + f.pad_height.si();
        let into = |pad: Length| {
            if bottom < pad_top - 1e-9 {
                pad.si() / 2.0
            } else {
                (f.chimney_width.or(f.chimney_diameter)).map_or(0.0, |c| c.si() / 2.0)
            }
        };
        let wide = b.width.si();
        for i in [0, 1] {
            let long = high[i] - low[i] - 2.0 * into([f.width, f.length][i]);
            if long <= 0.0 {
                continue;
            }
            let mut size = [wide; 2];
            size[i] = long;
            for side in [low, high] {
                let mut at = middle;
                at[1 - i] = side[1 - i];
                put(Part::Beam, upright(at, size, bottom, top));
            }
        }
    }
}

/// The lowest and highest corner of four feet that stand on those of a
/// rectangle along and across the line, at one height.
fn on_corners(feet: &[[f64; 3]]) -> Option<[[f64; 3]; 2]> {
    const OFF: f64 = 1e-3;
    if feet.len() != 4 {
        return None;
    }
    let ends = |f: fn(f64, f64) -> f64, from: f64| {
        [0, 1, 2].map(|i| feet.iter().map(|p| p[i]).fold(from, f))
    };
    let (low, high) = (
        ends(f64::min, f64::INFINITY),
        ends(f64::max, f64::NEG_INFINITY),
    );
    let there =
        |x: f64, y: f64| (feet.iter()).any(|p| (p[0] - x).abs() <= OFF && (p[1] - y).abs() <= OFF);
    let all = [low[0], high[0]]
        .iter()
        .all(|x| there(*x, low[1]) && there(*x, high[1]));
    (all && high[2] - low[2] <= OFF && high[0] - low[0] > OFF && high[1] - low[1] > OFF)
        .then_some([low, high])
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEET: [[f64; 3]; 4] = [
        [-3.0, -2.0, 1.0],
        [3.0, -2.0, 1.0],
        [3.0, 2.0, 1.0],
        [-3.0, 2.0, 1.0],
    ];

    fn of(text: &str) -> FoundationType {
        FoundationType::parse(text).unwrap()
    }

    /// The volume of a body, m³.
    fn volume(s: &Shape) -> f64 {
        match s {
            Shape::Box { min, max } => (0..3).map(|i| max[i] - min[i]).product(),
            Shape::Round { from, to, diameter } => {
                let long = (0..3).map(|i| (to[i] - from[i]).powi(2)).sum::<f64>();
                long.sqrt() * std::f64::consts::FRAC_PI_4 * diameter * diameter
            }
        }
    }

    const PADS: &str = r#"
        id = "p"
        [footing]
        length = "1.6 m"
        width = "2 m"
        pad_height = "0.5 m"
        chimney_width = "0.6 m"
        depth = "2 m"
        above_ground = "0.3 m"
        [concrete]
        density = "2400 kg/m3"
    "#;

    /// The volume drawn is the volume weighed.
    #[test]
    fn the_bodies_hold_the_concrete_that_is_weighed() {
        for text in [
            PADS,
            "id = \"b\"\n[block]\nlength = \"2 m\"\nwidth = \"1.5 m\"\ndepth = \"2.5 m\"\n\
             above_ground = \"0.5 m\"",
            "id = \"r\"\n[block]\ndiameter = \"1.5 m\"\ndepth = \"2.5 m\"",
        ] {
            let f = of(text);
            let bodies = f.bodies(&FEET, None);
            let drawn: f64 = bodies.iter().map(|b| volume(&b.shape)).sum();
            let one = f.concrete_volume(0.0).0;
            assert!((drawn - 4.0 * one).abs() < 1e-9, "{drawn} against {one}");
        }
    }

    /// By hand: the surface 0.3 m under the foot at 1 m, so at 0.7 m; the
    /// underside at −1.3 m, the pad's top at −0.8 m; 2 m across the line.
    #[test]
    fn a_pad_stands_where_its_measures_say() {
        let bodies = of(PADS).bodies(&FEET[..1], None);
        assert_eq!(bodies.len(), 2);
        let Shape::Box { min, max } = bodies[0].shape else {
            panic!("a pad is a box");
        };
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-12);
        assert!(near(min, [-4.0, -2.8, -1.3]), "{min:?}");
        assert!(near(max, [-2.0, -1.2, -0.8]), "{max:?}");
        let Shape::Box { max, .. } = bodies[1].shape else {
            panic!("a square chimney is a box");
        };
        assert!(near(max, [-2.7, -1.7, 1.0]), "{max:?}");
    }

    /// Beams run from pad to pad where they lie in them, from chimney to
    /// chimney above; feet that are no rectangle get none.
    #[test]
    fn beams_tie_the_four_footings() {
        for (underside, across, along) in [("2 m", 4.0, 2.4), ("1.4 m", 5.4, 3.4)] {
            let f = of(&format!(
                "{PADS}\n[frame]\nwidth = \"0.4 m\"\nheight = \"0.6 m\"\n\
                 underside = \"{underside}\"\non_ground = false\norigin = \"records\""
            ));
            let bodies = f.bodies(&FEET, None);
            let beams: Vec<_> = bodies.iter().filter(|b| b.part == Part::Beam).collect();
            assert_eq!(beams.len(), 4);
            assert!(beams.iter().all(|b| b.foot.is_none()));
            let sum: f64 = beams.iter().map(|b| volume(&b.shape)).sum();
            let by_hand = 0.4 * 0.6 * 2.0 * (across + along);
            assert!((sum - by_hand).abs() < 1e-9, "{sum} against {by_hand}");
            let mut moved = FEET;
            moved[0][0] += 0.1;
            let none = f.bodies(&moved, None);
            assert!(none.iter().all(|b| b.part != Part::Beam));
        }
    }

    /// A raked pile goes outwards under every leg.
    #[test]
    fn raked_piles_go_outwards_under_every_leg() {
        let f = of(&format!(
            "{PADS}\n[[footing.pile]]\nat = [[\"0.5 m\", \"0.4 m\"]]\nrake = \"10 deg\"\n\
             towards = \"45 deg\"\nlength = \"8 m\"\nbond_length = \"5 m\"\ndiameter = \"0.2 m\"\n\
             bar_diameter = \"40 mm\"\nbar_yield = \"500 MPa\""
        ));
        let bodies = f.bodies(&FEET, None);
        let piles: Vec<_> = bodies.iter().filter(|b| b.part == Part::Pile).collect();
        assert_eq!(piles.len(), 4);
        for p in piles {
            let foot = FEET[p.foot.unwrap()];
            let Shape::Round { from, to, .. } = p.shape else {
                panic!("a pile is round");
            };
            for i in 0..2 {
                assert!(from[i] * foot[i] > foot[i] * foot[i], "the head outwards");
                assert!(to[i].abs() > from[i].abs(), "the toe further out");
            }
            assert!((from[2] - -1.3).abs() < 1e-12);
            assert!((from[2] - to[2] - 8.0 * 10f64.to_radians().cos()).abs() < 1e-12);
        }
    }

    /// A pole takes the structure's diameter where the type gives none, in
    /// its hole.
    #[test]
    fn a_pole_in_its_hole() {
        let f = of(
            "id = \"e\"\n[embedded]\ndepth = \"2 m\"\nhole_diameter = \"0.8 m\"\n\
             fill = \"concrete\"",
        );
        let feet = [[0.0; 3]];
        let parts =
            |pole| -> Vec<Part> { (f.bodies(&feet, pole).iter()).map(|b| b.part).collect() };
        assert_eq!(parts(Some(0.35)), [Part::Pole, Part::Fill(true)]);
        assert_eq!(parts(None), [Part::Fill(true)]);
    }
}
