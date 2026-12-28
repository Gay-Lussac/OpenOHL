// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a foundation takes: bars by diameter and grade, the other steel, the
//! concrete and its formwork ([`FoundationType::quantities`]), of all feet
//! together.
//!
//! - **A bar's length** is that of the line of its middle: round where the
//!   radius of its bends is given, sharp at every bend where it is not (the
//!   real bar is a little shorter). What closes a link (`lap`) is added; not
//!   given, it is not counted, and said.
//! - **Laps** along bars longer than the pieces they come in are added
//!   ([`crate::laps`]); one of its two measures not given, they are not
//!   counted, and said. Nothing given, a bar is one piece.
//! - **Bends** are the corners of that line: a link round a rectangle has
//!   four, a bar with two bent ends two, a round ring none.
//! - **Weights** are volumes times the density given; none is assumed.
//! - **Concrete** is its outer volume, the steel in it not taken off.
//! - **Formwork** is every upright face of the concrete, those against the
//!   ground and those a beam joins too.

use std::f64::consts::{FRAC_PI_4, PI};

use crate::bodies::{Body, Part, Shape};
use crate::foundation::FoundationType;
use crate::inside::{Inside, Profiles, What};

/// Bars alike: the same place, diameter, grade and length.
#[derive(Debug, Clone, PartialEq)]
pub struct Bars {
    /// What they are.
    pub what: What,
    /// Their diameter, m.
    pub diameter: f64,
    /// Their grade (empty: not given).
    pub grade: String,
    /// How many.
    pub number: usize,
    /// One's length, m, with its laps.
    pub each: f64,
    /// How many laps are in it.
    pub laps: usize,
    /// How often one is bent.
    pub bends: usize,
    /// What closes them is not given and not counted.
    pub not_closed: bool,
    /// Their weight, kg (none: no density).
    pub mass: Option<f64>,
}

impl Bars {
    /// The length of all, m.
    pub fn length(&self) -> f64 {
        self.number as f64 * self.each
    }
}

/// All bars of one diameter and grade.
#[derive(Debug, Clone, PartialEq)]
pub struct Diameter {
    /// Theirs, m.
    pub diameter: f64,
    /// Their grade (empty: not given).
    pub grade: String,
    /// Their length, m.
    pub length: f64,
    /// Their bends.
    pub bends: usize,
    /// Their weight, kg.
    pub mass: Option<f64>,
}

/// Other pieces of steel alike.
#[derive(Debug, Clone, PartialEq)]
pub struct Pieces {
    /// What they are.
    pub what: What,
    /// Their profile, size or grade.
    pub made_of: String,
    /// How many.
    pub number: usize,
    /// One's length, m, where it is cut from a profile or a bar.
    pub each: Option<f64>,
    /// Their weight, kg (none: no density or no area).
    pub mass: Option<f64>,
}

/// Concrete bodies alike.
#[derive(Debug, Clone, PartialEq)]
pub struct Concrete {
    /// What they are.
    pub part: Part,
    /// How many.
    pub number: usize,
    /// Their volume, m³.
    pub volume: f64,
    /// Their upright faces, m².
    pub formwork: f64,
}

/// What all of a foundation takes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Quantities {
    /// Feet counted.
    pub feet: usize,
    /// The bars.
    pub bars: Vec<Bars>,
    /// The other steel.
    pub pieces: Vec<Pieces>,
    /// The concrete.
    pub concrete: Vec<Concrete>,
    /// Grout under base plates, m³.
    pub grout: f64,
    /// What is not in it, in words.
    pub not_counted: Vec<String>,
}

impl Quantities {
    /// The bars by diameter and grade.
    pub fn by_diameter(&self) -> Vec<Diameter> {
        let mut out: Vec<Diameter> = Vec::new();
        for b in &self.bars {
            let same = |d: &&mut Diameter| d.diameter == b.diameter && d.grade == b.grade;
            let bends = b.number * b.bends;
            match out.iter_mut().find(same) {
                Some(d) => {
                    d.length += b.length();
                    d.bends += bends;
                    d.mass = d.mass.zip(b.mass).map(|(a, b)| a + b);
                }
                None => out.push(Diameter {
                    diameter: b.diameter,
                    grade: b.grade.clone(),
                    length: b.length(),
                    bends,
                    mass: b.mass,
                }),
            }
        }
        out.sort_by(|a, b| (a.diameter.total_cmp(&b.diameter)).then(a.grade.cmp(&b.grade)));
        out
    }

    /// The weight of all bars, kg (none: of one it is not known).
    pub fn bar_mass(&self) -> Option<f64> {
        // (No bars: 0, not the −0 of an empty sum.)
        (self.bars.iter().map(|b| b.mass).sum::<Option<f64>>()).map(|kg| kg + 0.0)
    }

    /// The weight of the other steel, kg.
    pub fn piece_mass(&self) -> Option<f64> {
        (self.pieces.iter().map(|p| p.mass).sum::<Option<f64>>()).map(|kg| kg + 0.0)
    }

    /// The volume of the concrete, m³.
    pub fn volume(&self) -> f64 {
        self.concrete.iter().map(|c| c.volume).sum::<f64>() + 0.0
    }

    /// The formwork, m².
    pub fn formwork(&self) -> f64 {
        self.concrete.iter().map(|c| c.formwork).sum::<f64>() + 0.0
    }
}

/// A body's volume, m³, and its upright faces, m².
fn body(s: &Shape) -> (f64, f64) {
    match s {
        Shape::Box { min, max } => {
            let [x, y, z] = [0, 1, 2].map(|i| max[i] - min[i]);
            (x * y * z, 2.0 * (x + y) * z)
        }
        Shape::Round { from, to, diameter } => {
            let high = (from[2] - to[2]).abs();
            (FRAC_PI_4 * diameter * diameter * high, PI * diameter * high)
        }
    }
}

impl FoundationType {
    /// What it takes under `feet`, all of them together, with the legs'
    /// profiles and those of the section library.
    pub fn quantities(&self, feet: &[[f64; 3]], profiles: &Profiles) -> Quantities {
        let bodies = self.bodies(feet, None);
        self.quantities_of(
            feet.len(),
            &bodies,
            &self.inside_of(feet, &bodies, profiles),
        )
    }

    /// The same of its `bodies` under `feet` feet and what is `inside` them.
    pub fn quantities_of(&self, feet: usize, bodies: &[Body], inside: &Inside) -> Quantities {
        let mut out = Quantities {
            feet,
            ..Quantities::default()
        };
        let density = (self.steel.as_ref())
            .and_then(|s| s.density)
            .map(|d| d.si());
        for b in &inside.bars {
            let said = self.laps(b.what);
            let laps = said.count(b.length);
            if said.given() && laps.is_none() {
                out.lacks(if said.piece.is_none() {
                    "laps along the bars: the longest piece is not given"
                } else {
                    "laps along the bars longer than one piece: how far two pieces lie beside \
                     each other is not given"
                });
            }
            let laps = laps.unwrap_or(0);
            let long = b.length + laps as f64 * said.lap.unwrap_or(0.0);
            let same = |o: &&mut Bars| {
                o.what == b.what
                    && o.diameter == b.diameter
                    && o.grade == b.grade
                    && o.bends == b.bends
                    && o.laps == laps
                    && (o.each - long).abs() < 5e-4
            };
            let mass = density.map(|d| d * FRAC_PI_4 * b.diameter * b.diameter * long);
            match out.bars.iter_mut().find(same) {
                Some(o) => {
                    o.number += 1;
                    o.mass = o.mass.zip(mass).map(|(a, b)| a + b);
                }
                None => out.bars.push(Bars {
                    what: b.what,
                    diameter: b.diameter,
                    grade: b.grade.clone(),
                    number: 1,
                    each: long,
                    laps,
                    bends: b.bends,
                    not_closed: b.not_closed,
                    mass,
                }),
            }
        }
        out.bars.sort_by_key(|b| b.what);
        for p in &inside.pieces {
            if p.what == What::Grout {
                out.grout += p.volume.unwrap_or(0.0);
                continue;
            }
            // (A hook is the bolt's own end.)
            let mass = (p.volume.zip(p.density.or(density))).map(|(v, d)| v * d);
            let same = |o: &&mut Pieces| {
                let each = match (o.each, p.length) {
                    (Some(a), Some(b)) => (a - b).abs() < 5e-4,
                    (a, b) => a == b,
                };
                o.what == p.what && o.made_of == p.made_of && each
            };
            match out.pieces.iter_mut().find(same) {
                Some(o) => {
                    o.number += 1;
                    o.mass = o.mass.zip(mass).map(|(a, b)| a + b);
                }
                None => out.pieces.push(Pieces {
                    what: p.what,
                    made_of: p.made_of.clone(),
                    number: 1,
                    each: p.length,
                    mass,
                }),
            }
        }
        out.pieces.sort_by_key(|p| p.what);
        for b in bodies {
            if !matches!(
                b.part,
                Part::Block
                    | Part::Pad
                    | Part::Slab
                    | Part::Chimney
                    | Part::Beam
                    | Part::Fill(true)
            ) {
                continue;
            }
            let (mut volume, mut formwork) = body(&b.shape);
            if b.part == Part::Block
                && let Some(s) = self.block.as_ref().and_then(|b| b.socket)
            {
                volume -= FRAC_PI_4 * s.diameter.si().powi(2) * s.depth.si();
            }
            if let Part::Fill(_) = b.part {
                // (Round the pole, cast in its hole.)
                let pole = (self.embedded.as_ref()).and_then(|e| Some((e.diameter?, e.depth)));
                match pole {
                    Some((d, high)) => volume -= FRAC_PI_4 * d.si().powi(2) * high.si(),
                    None => out.lacks("the pole in its hole: its diameter is not given here"),
                }
                formwork = 0.0;
            }
            match out.concrete.iter_mut().find(|c| c.part == b.part) {
                Some(c) => {
                    c.number += 1;
                    c.volume += volume;
                    c.formwork += formwork;
                }
                None => out.concrete.push(Concrete {
                    part: b.part,
                    number: 1,
                    volume,
                    formwork,
                }),
            }
        }
        let on_corners = out
            .concrete
            .iter()
            .any(|c| matches!(c.part, Part::Slab | Part::Beam));
        if (self.slab.is_some() || self.frame.is_some()) && !on_corners {
            out.lacks("the slab or the beams: the feet are not on the corners of a rectangle");
        }
        if bodies.iter().any(|b| b.part == Part::Pile) {
            out.lacks("the micropiles, their steel and their grout");
        }
        if out.bars.iter().any(|b| b.not_closed) {
            out.lacks("what closes the links and rings, hooks or a lap: its length is not given");
        }
        let weightless = (out.bars.iter().any(|b| b.mass.is_none()))
            || out.pieces.iter().any(|p| p.mass.is_none());
        if weightless {
            out.lacks("weights where the density of the steel is not given");
        }
        let heads = (inside.pieces.iter()).any(|p| p.what == What::AnchorBolt);
        if heads {
            out.lacks("nuts and washers over the base plate");
        }
        if (inside.pieces.iter()).any(|p| p.what == What::CleatBolt) {
            out.lacks("heads and nuts of the cleats' bolts");
        }
        for o in &inside.open {
            // (What is drawn all the same is not left out here.)
            if o.text.starts_with("not drawn") || o.text.contains("section library") {
                out.lacks(&o.text);
            }
        }
        if self.embedded.is_none() {
            // (A pole set in a block is held without steel.)
            let set_in = self.block.as_ref().is_some_and(|b| b.socket.is_some());
            let p = self.inside_parts();
            if !self.has_inside() {
                out.lacks("reinforcement and the leg's or pole's hold: nothing of them is given");
            } else if p.cage.is_none() && p.pad.is_none() && p.beams.is_none() {
                out.lacks("reinforcement: no bars");
            } else if p.stub.is_none() && p.base_plate.is_none() && !set_in {
                out.lacks("the leg's or pole's hold: no stub, plate or bolts");
            }
        }
        out
    }
}

impl Quantities {
    fn lacks(&mut self, text: &str) {
        if !self.not_counted.iter().any(|t| t == text) {
            self.not_counted.push(text.to_owned());
        }
    }
}

impl Part {
    /// One of them, in words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Pad => "pad",
            Self::Slab => "slab",
            Self::Chimney => "chimney",
            Self::Beam => "beam",
            Self::Pole => "pole",
            Self::Fill(_) => "fill of the hole",
            Self::Pile => "micropile",
        }
    }
}
