// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The steel inside a foundation: how a leg or a pole is held in the
//! concrete, and the reinforcement (file version 2).
//!
//! ```toml
//! [footing.stub]               # the leg set in the concrete; or base_plate
//! section = "EA-90x8"          # not given: the leg's own profile
//! length = "1.4 m"             # in the concrete, along it
//! follows = "leg"              # its slope; or "upright"
//! [[footing.stub.cleat]]
//! section = "EA-60x6"
//! length = "150 mm"
//! on = "both"                  # flanges: along, across the line, both
//! depth = "0.9 m"              # of its leg that stands out, below the top
//! bolts = 2                    # in each cleat
//! bolt_diameter = "20 mm"
//! bolt_grade = "8.8"
//! bolt_yield_strength = "640 MPa"      # strengths as given, for a design code
//! bolt_tensile_strength = "800 MPa"
//!
//! [footing.base_plate]
//! length = "400 mm"
//! width = "400 mm"
//! thickness = "30 mm"
//! grout = "30 mm"
//! [footing.base_plate.bolts]   # number and circle, rows, or `at`
//! along = 2
//! across = 2
//! spacing_along = "280 mm"
//! spacing_across = "280 mm"
//! diameter = "30 mm"
//! length = "900 mm"
//! end = "plate"
//!
//! [footing.chimney_bars]
//! cover = "50 mm"
//! grade = "B500B"
//! number = 8
//! diameter = "16 mm"
//! foot = "300 mm"              # bent end on the pad's lower bars
//! head = "200 mm"              # bent end at the top, inwards
//! head_as = "hook"             # turned back over itself; or "bend"
//! bend_radius = "40 mm"        # inside every bend of these bars
//! lap = "800 mm"               # starter bars out of the pad beside them
//! links = { diameter = "10 mm", spacing = "200 mm" }
//!
//! [footing.pad_bars]
//! cover = "50 mm"
//! below_along = { diameter = "14 mm", spacing = "150 mm" }
//! below_across = { diameter = "14 mm", spacing = "150 mm" }
//! ```
//!
//! **A value not given is not given**: every key may be left out while a
//! foundation is being defined. What lacks one is not drawn and not counted,
//! and [`crate::inside`] says which one it lacks. No measure is filled in, and
//! none is a value of a standard.

use ohl_core::units::{Area, Density, Length, Stress};
use serde::{Deserialize, Serialize};

use crate::foundation::{Anchorage, Block, Footing, FoundationType, Frame};
use crate::laps::Laps;
use crate::problem::Problems;

/// The first file version with the tables of this module.
pub const STEEL_SINCE_VERSION: u32 = 2;

/// The ways to the tables of this module in a file.
pub const STEEL_TABLES: [&str; 14] = [
    "steel",
    "block.base_plate",
    "block.bars",
    "frame.bars",
    "footing.stub",
    "footing.base_plate",
    "footing.chimney_bars",
    "footing.pad_bars",
    "footing.pile_head_bars",
    "slab.stub",
    "slab.base_plate",
    "slab.chimney_bars",
    "slab.pad_bars",
    "slab.pile_head_bars",
];

macro_rules! table {
    ($(#[$doc:meta])* $name:ident { $($(#[$field_doc:meta])* $([$($attr:tt)*])? $field:ident: $type:ty,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $($(#[$field_doc])* #[serde(default, $($($attr)*)?)] pub $field: $type,)*
        }
    };
}

table! {
    /// The leg set in the concrete.
    Stub {
        /// Its profile, of the section library; empty: the leg's own.
        [skip_serializing_if = "String::is_empty"] section: String,
        /// In the concrete, along it, from the top.
        [skip_serializing_if = "Option::is_none"] length: Option<Length>,
        /// Which way it goes.
        [skip_serializing_if = "Option::is_none"] follows: Option<Follows>,
        /// The plate at its end.
        [skip_serializing_if = "Option::is_none"] end_plate: Option<EndPlate>,
        /// What it bears by.
        [rename = "cleat", skip_serializing_if = "Vec::is_empty"] cleats: Vec<Cleat>,
        /// What the concrete holds on its sides, counted before the cleats and
        /// the plate; none: nothing counted on.
        [skip_serializing_if = "Option::is_none"] bond: Option<Stress>,
        /// Where its steel yields; none: that of the section library.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
    }
}

/// Which way a stub goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Follows {
    /// On with the leg's slope.
    Leg,
    /// Straight down.
    Upright,
}

table! {
    /// A plate across a stub's end.
    EndPlate {
        /// Along the line.
        [skip_serializing_if = "Option::is_none"] length: Option<Length>,
        /// Across the line.
        [skip_serializing_if = "Option::is_none"] width: Option<Length>,
        /// Its thickness.
        [skip_serializing_if = "Option::is_none"] thickness: Option<Length>,
        /// Where its steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
    }
}

table! {
    /// Short angles bolted on a stub's flanges, one leg flat on the flange,
    /// the other standing out into the concrete.
    Cleat {
        /// Its profile, an angle of the section library.
        [skip_serializing_if = "String::is_empty"] section: String,
        /// Along the flange.
        [skip_serializing_if = "Option::is_none"] length: Option<Length>,
        /// On which flange.
        [skip_serializing_if = "Option::is_none"] on: Option<Flange>,
        /// The underside of its leg that stands out, below the top of the
        /// concrete, along the stub.
        [skip_serializing_if = "Option::is_none"] depth: Option<Length>,
        /// How many below each other; none: one.
        [skip_serializing_if = "Option::is_none"] number: Option<u32>,
        /// From one to the next below it.
        [skip_serializing_if = "Option::is_none"] spacing: Option<Length>,
        /// Bolts in each of them.
        [skip_serializing_if = "Option::is_none"] bolts: Option<u32>,
        /// Their diameter.
        [skip_serializing_if = "Option::is_none"] bolt_diameter: Option<Length>,
        /// Their grade, a word.
        [skip_serializing_if = "String::is_empty"] bolt_grade: String,
        /// Where its own steel yields; none: that of the section library.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
        /// Where the bolts' steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] bolt_yield_strength: Option<Stress>,
        /// Where the bolts break; none: not known.
        [skip_serializing_if = "Option::is_none"] bolt_tensile_strength: Option<Stress>,
    }
}

/// How a bar is turned at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Turn {
    /// Square to the bar.
    Bend,
    /// Back beside itself, round half a circle.
    Hook,
}

/// The flanges of a stub a cleat is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flange {
    /// The one that lies along the line.
    Along,
    /// The one that lies across the line.
    Across,
    /// One on each.
    Both,
}

table! {
    /// A plate on anchor bolts.
    BasePlate {
        /// Along the line (with `width`).
        [skip_serializing_if = "Option::is_none"] length: Option<Length>,
        /// Across the line.
        [skip_serializing_if = "Option::is_none"] width: Option<Length>,
        /// Round: its diameter.
        [skip_serializing_if = "Option::is_none"] diameter: Option<Length>,
        /// Its thickness.
        [skip_serializing_if = "Option::is_none"] thickness: Option<Length>,
        /// The grout under it.
        [skip_serializing_if = "Option::is_none"] grout: Option<Length>,
        /// The bolts that hold it.
        [skip_serializing_if = "Option::is_none"] bolts: Option<AnchorBolts>,
        /// Where its steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
        /// What stands down from it into the concrete against a push aside.
        [skip_serializing_if = "Option::is_none"] shear_key: Option<ShearKey>,
    }
}

table! {
    /// The anchor bolts of a base plate, all alike.
    AnchorBolts {
        /// On a circle: how many.
        [skip_serializing_if = "Option::is_none"] number: Option<u32>,
        /// The circle's diameter.
        [skip_serializing_if = "Option::is_none"] circle: Option<Length>,
        /// Round the edge of a rectangle: how many along the line.
        [skip_serializing_if = "Option::is_none"] along: Option<u32>,
        /// How many across it.
        [skip_serializing_if = "Option::is_none"] across: Option<u32>,
        /// From one to the next along the line.
        [skip_serializing_if = "Option::is_none"] spacing_along: Option<Length>,
        /// From one to the next across it.
        [skip_serializing_if = "Option::is_none"] spacing_across: Option<Length>,
        /// One by one: across, along, from the middle of the plate; as they
        /// stand under the leg ahead on the right, mirrored under the others.
        [skip_serializing_if = "Vec::is_empty"] at: Vec<[Length; 2]>,
        /// Their diameter.
        [skip_serializing_if = "Option::is_none"] diameter: Option<Length>,
        /// The area that carries in their thread; none: not known.
        [skip_serializing_if = "Option::is_none"] thread_area: Option<Area>,
        /// Their grade, a word.
        [skip_serializing_if = "String::is_empty"] grade: String,
        /// Where their steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
        /// Where they break; none: not known.
        [skip_serializing_if = "Option::is_none"] tensile_strength: Option<Stress>,
        /// In the concrete, from its top.
        [skip_serializing_if = "Option::is_none"] length: Option<Length>,
        /// What holds them at their end.
        [skip_serializing_if = "Option::is_none"] end: Option<BoltEnd>,
        /// The hook's length, the nut's width, the plate's side.
        [skip_serializing_if = "Option::is_none"] end_size: Option<Length>,
        /// The nut's height, the plate's thickness.
        [skip_serializing_if = "Option::is_none"] end_thickness: Option<Length>,
    }
}

/// What holds an anchor bolt at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoltEnd {
    /// Bent.
    Hook,
    /// A nut.
    Nut,
    /// A square plate.
    Plate,
}

table! {
    /// A shear key under a base plate, a block of steel.
    ShearKey {
        /// Along the line.
        [skip_serializing_if = "Option::is_none"] length: Option<Length>,
        /// Across the line.
        [skip_serializing_if = "Option::is_none"] width: Option<Length>,
        /// Down into the concrete, from its top.
        [skip_serializing_if = "Option::is_none"] depth: Option<Length>,
        /// Where its steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
    }
}

table! {
    /// The bars of a chimney or a block: uprights round it, links round them.
    Cage {
        /// Concrete over the outermost bar.
        [skip_serializing_if = "Option::is_none"] cover: Option<Length>,
        /// The steel's grade, a word.
        [skip_serializing_if = "String::is_empty"] grade: String,
        /// Where its steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
        /// Where it breaks; none: not known.
        [skip_serializing_if = "Option::is_none"] tensile_strength: Option<Stress>,
        /// Uprights, evenly round it.
        [skip_serializing_if = "Option::is_none"] number: Option<u32>,
        /// Their diameter.
        [skip_serializing_if = "Option::is_none"] diameter: Option<Length>,
        /// How far they go into the pad; none: down to its lower bars.
        [skip_serializing_if = "Option::is_none"] into_pad: Option<Length>,
        /// Their bent end at the bottom, pointing outwards.
        [skip_serializing_if = "Option::is_none"] foot: Option<Length>,
        /// Their bent end at the top, pointing inwards, from its last corner.
        [skip_serializing_if = "Option::is_none"] head: Option<Length>,
        /// How it is turned; none: a bend.
        [skip_serializing_if = "Option::is_none"] head_as: Option<Turn>,
        /// The radius inside their bends; none: not known, sharp corners.
        [skip_serializing_if = "Option::is_none"] bend_radius: Option<Length>,
        /// Starter bars as thick come out of the pad beside them, so far up
        /// from its top, and the uprights start there; none: they go into the
        /// pad themselves.
        [skip_serializing_if = "Option::is_none"] lap: Option<Length>,
        /// Of a block: the longest a bar is in one piece; none: nothing is said of laps
        /// ([`crate::laps`]).
        [skip_serializing_if = "Option::is_none"] piece: Option<Length>,
        /// How far two pieces lie beside each other.
        [skip_serializing_if = "Option::is_none"] piece_lap: Option<Length>,
        /// The links round them.
        [skip_serializing_if = "Option::is_none"] links: Option<Links>,
    }
}

table! {
    /// Links alike.
    Links {
        /// Their diameter.
        [skip_serializing_if = "Option::is_none"] diameter: Option<Length>,
        /// From one to the next, at most.
        [skip_serializing_if = "Option::is_none"] spacing: Option<Length>,
        /// What closes each of them, hooks or a lap: length of bar more than
        /// once round.
        [skip_serializing_if = "Option::is_none"] lap: Option<Length>,
    }
}

table! {
    /// The bars of a pad or a slab.
    PadBars {
        /// Concrete over the outermost bar, on every side.
        [skip_serializing_if = "Option::is_none"] cover: Option<Length>,
        /// The steel's grade, a word.
        [skip_serializing_if = "String::is_empty"] grade: String,
        /// Where its steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
        /// Where it breaks; none: not known.
        [skip_serializing_if = "Option::is_none"] tensile_strength: Option<Stress>,
        /// Which bars lie next to the concrete's face; none: those along the
        /// line.
        [skip_serializing_if = "Option::is_none"] outside: Option<Way>,
        /// The longest a bar is in one piece; none: nothing is said of laps
        /// ([`crate::laps`]).
        [skip_serializing_if = "Option::is_none"] piece: Option<Length>,
        /// How far two pieces lie beside each other.
        [skip_serializing_if = "Option::is_none"] piece_lap: Option<Length>,
        /// The radius inside the bends of all four; none: not known, sharp
        /// corners.
        [skip_serializing_if = "Option::is_none"] bend_radius: Option<Length>,
        /// Below, running along the line.
        [skip_serializing_if = "Option::is_none"] below_along: Option<Mat>,
        /// Below, running across it.
        [skip_serializing_if = "Option::is_none"] below_across: Option<Mat>,
        /// Above, running along the line.
        [skip_serializing_if = "Option::is_none"] above_along: Option<Mat>,
        /// Above, running across it.
        [skip_serializing_if = "Option::is_none"] above_across: Option<Mat>,
    }
}

/// Which way bars run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// Along the line.
    Along,
    /// Across it.
    Across,
}

table! {
    /// Bars alike beside each other.
    Mat {
        /// Their diameter.
        [skip_serializing_if = "Option::is_none"] diameter: Option<Length>,
        /// From one to the next, at most; or `number`.
        [skip_serializing_if = "Option::is_none"] spacing: Option<Length>,
        /// How many.
        [skip_serializing_if = "Option::is_none"] number: Option<u32>,
        /// Bent at both ends into the pad, so long from its last corner.
        [skip_serializing_if = "Option::is_none"] bent: Option<Length>,
        /// How the ends are turned; none: a bend.
        [skip_serializing_if = "Option::is_none"] bent_as: Option<Turn>,
    }
}

table! {
    /// The bars of the beams between footings, all four alike.
    BeamBars {
        /// Concrete over the outermost bar.
        [skip_serializing_if = "Option::is_none"] cover: Option<Length>,
        /// The steel's grade, a word.
        [skip_serializing_if = "String::is_empty"] grade: String,
        /// Where its steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
        /// Where it breaks; none: not known.
        [skip_serializing_if = "Option::is_none"] tensile_strength: Option<Stress>,
        /// The bars of which beams lie over those of the others, above and
        /// below, where they meet; none: all at the same height, and there
        /// they run into each other.
        [skip_serializing_if = "Option::is_none"] higher: Option<Way>,
        /// The longest a bar is in one piece; none: nothing is said of laps
        /// ([`crate::laps`]).
        [skip_serializing_if = "Option::is_none"] piece: Option<Length>,
        /// How far two pieces lie beside each other.
        [skip_serializing_if = "Option::is_none"] piece_lap: Option<Length>,
        /// The upper bars.
        [skip_serializing_if = "Option::is_none"] above: Option<Row>,
        /// The lower ones.
        [skip_serializing_if = "Option::is_none"] below: Option<Row>,
        /// How far they go on into the pad or chimney at each end.
        [skip_serializing_if = "Option::is_none"] into: Option<Length>,
        /// Their ends there bent towards the middle of the beam's height, so
        /// long from the last corner.
        [skip_serializing_if = "Option::is_none"] bent: Option<Length>,
        /// How they are turned; none: a bend.
        [skip_serializing_if = "Option::is_none"] bent_as: Option<Turn>,
        /// The radius inside the bends; none: not known, sharp corners.
        [skip_serializing_if = "Option::is_none"] bend_radius: Option<Length>,
        /// The links round them.
        [skip_serializing_if = "Option::is_none"] links: Option<Links>,
    }
}

table! {
    /// Bars alike in one layer.
    Row {
        /// How many.
        [skip_serializing_if = "Option::is_none"] number: Option<u32>,
        /// Their diameter.
        [skip_serializing_if = "Option::is_none"] diameter: Option<Length>,
    }
}

table! {
    /// Rings round the head of each micropile, in the pad.
    HeadBars {
        /// The steel's grade, a word.
        [skip_serializing_if = "String::is_empty"] grade: String,
        /// Where its steel yields; none: not known.
        [skip_serializing_if = "Option::is_none"] yield_strength: Option<Stress>,
        /// Where it breaks; none: not known.
        [skip_serializing_if = "Option::is_none"] tensile_strength: Option<Stress>,
        /// Rings above each other.
        [skip_serializing_if = "Option::is_none"] number: Option<u32>,
        /// Diameter of the bar.
        [skip_serializing_if = "Option::is_none"] diameter: Option<Length>,
        /// Diameter of the ring, to the middle of the bar.
        [skip_serializing_if = "Option::is_none"] ring: Option<Length>,
        /// The lowest above the pad's underside, to the middle of the bar.
        [skip_serializing_if = "Option::is_none"] first: Option<Length>,
        /// From one to the next above it.
        [skip_serializing_if = "Option::is_none"] spacing: Option<Length>,
        /// What closes each of them: length of bar more than once round.
        [skip_serializing_if = "Option::is_none"] lap: Option<Length>,
    }
}

table! {
    /// The steel of all bars, plates and bolts.
    SteelOfAll {
        /// Its density.
        [skip_serializing_if = "Option::is_none"] density: Option<Density>,
        /// Its modulus of elasticity.
        [skip_serializing_if = "Option::is_none"] elasticity: Option<Stress>,
    }
}

/// What a foundation has inside, wherever its shape keeps it.
#[derive(Debug, Clone, Copy, Default)]
pub struct InsideParts<'a> {
    /// The leg set in the concrete.
    pub stub: Option<&'a Stub>,
    /// The base plate.
    pub base_plate: Option<&'a BasePlate>,
    /// The bars of the chimney or block.
    pub cage: Option<&'a Cage>,
    /// Those of the pad or slab.
    pub pad: Option<&'a PadBars>,
    /// Those round the micropiles.
    pub heads: Option<&'a HeadBars>,
    /// Those of the beams.
    pub beams: Option<&'a BeamBars>,
    /// What the ways to them start with: `footing`, `slab`, `block`.
    pub base: &'static str,
}

impl Mat {
    /// How many bars over `room` m between the first and the last (none:
    /// neither a number nor a spacing is given, or none fits).
    pub fn count(&self, room: f64) -> Option<usize> {
        // (More than anyone lays is a slip of the keys, not a pad.)
        const MOST: f64 = 2000.0;
        match (self.number, self.spacing) {
            (Some(n), None) if n > 0 && f64::from(n) <= MOST => Some(n as usize),
            (None, Some(s)) if s.si() > 0.0 && room >= 0.0 => {
                let n = (room / s.si() - 1e-6).ceil().max(0.0) + 1.0;
                (n <= MOST).then_some(n as usize)
            }
            _ => None,
        }
    }
}

impl BoltEnd {
    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Hook => "hook",
            Self::Nut => "nut",
            Self::Plate => "plate",
        }
    }
}

impl AnchorBolts {
    /// Where they are, across and along from the middle of the plate, m, as
    /// under the leg ahead on the right. Empty: the pattern is not complete.
    pub fn places(&self) -> Vec<[f64; 2]> {
        if !self.at.is_empty() {
            return self.at.iter().map(|p| p.map(Length::si)).collect();
        }
        if let (Some(n), Some(d)) = (self.number, self.circle) {
            let n = n.min(200);
            // None on the axes of a circle of four: as in a square plate.
            return (0..n)
                .map(|k| {
                    let turn = std::f64::consts::TAU * (f64::from(k) + 0.5) / f64::from(n);
                    [turn.sin(), turn.cos()].map(|v| v * d.si() / 2.0)
                })
                .collect();
        }
        let (Some(along), Some(across)) = (self.along, self.across) else {
            return Vec::new();
        };
        let (along, across) = (along.min(100), across.min(100));
        let step = |n: u32, s: Option<Length>| if n < 2 { Some(0.0) } else { s.map(Length::si) };
        let (Some(y), Some(x)) = (
            step(along, self.spacing_along),
            step(across, self.spacing_across),
        ) else {
            return Vec::new();
        };
        let off = |k: u32, n: u32, s: f64| (f64::from(k) - (f64::from(n) - 1.0) / 2.0) * s;
        let rim = |k: u32, n: u32| k == 0 || k + 1 == n;
        (0..along)
            .flat_map(|j| (0..across).map(move |i| (i, j)))
            .filter(|(i, j)| rim(*i, across) || rim(*j, along))
            .map(|(i, j)| [off(i, across, x), off(j, along, y)])
            .collect()
    }
}

impl FoundationType {
    /// What it has inside.
    pub fn inside_parts(&self) -> InsideParts<'_> {
        if let Some(b) = &self.block {
            return InsideParts {
                base_plate: b.base_plate.as_ref(),
                cage: b.bars.as_ref(),
                base: "block",
                ..InsideParts::default()
            };
        }
        let (f, base) = match (&self.footing, &self.slab) {
            (Some(f), _) => (f, "footing"),
            (None, Some(f)) => (f, "slab"),
            (None, None) => return InsideParts::default(),
        };
        InsideParts {
            stub: f.stub.as_ref(),
            base_plate: f.base_plate.as_ref(),
            cage: f.chimney_bars.as_ref(),
            pad: f.pad_bars.as_ref(),
            heads: f.pile_head_bars.as_ref(),
            beams: self.frame.as_ref().and_then(|f| f.bars.as_ref()),
            base,
        }
    }

    /// Whether a table of this module is used: file version 2.
    pub fn has_steel(&self) -> bool {
        self.steel.is_some() || self.has_inside()
    }

    /// Whether anything is inside: more than the steel's density.
    pub fn has_inside(&self) -> bool {
        let p = self.inside_parts();
        p.stub.is_some()
            || p.base_plate.is_some()
            || p.cage.is_some()
            || p.pad.is_some()
            || p.heads.is_some()
            || p.beams.is_some()
    }
}

impl Footing {
    /// How the leg is held: the word, or what is defined.
    pub fn held_by(&self) -> Option<Anchorage> {
        (self.anchorage)
            .or(self.stub.as_ref().map(|_| Anchorage::Stub))
            .or(self.base_plate.as_ref().map(|_| Anchorage::BasePlate))
    }

    /// Whether what it has inside can be built. Its base in `out` is
    /// `footing` or `slab`.
    pub(crate) fn check_steel(&self, out: &mut Problems) {
        let side = (self.chimney_width.or(self.chimney_diameter)).map_or(0.0, Length::si);
        let body = Body {
            size: [side; 2],
            round: self.chimney_diameter.is_some(),
            high: self.depth.si() + self.above_ground.si(),
            pad: Some(self.pad_height.si()),
            measures: &["chimney_width", "chimney_diameter"],
            called: "chimney",
        };
        if self.stub.is_some() && self.base_plate.is_some() {
            out.say_with(
                "base_plate",
                &["stub"],
                "a leg is held by a stub or by a base plate",
            );
        }
        if let Some(word) = self.anchorage {
            let other = match word {
                Anchorage::Stub => self.base_plate.is_some() && self.stub.is_none(),
                Anchorage::BasePlate => self.stub.is_some() && self.base_plate.is_none(),
            };
            if other {
                out.say_with(
                    "anchorage",
                    &["stub", "base_plate"],
                    "it says the other one of what is defined below",
                );
            }
        }
        let base = out.base.clone();
        let at = |key: &str, out: &mut Problems, check: &dyn Fn(&mut Problems)| {
            out.base = format!("{base}.{key}");
            check(out);
            out.base.clone_from(&base);
        };
        if let Some(s) = &self.stub {
            at("stub", out, &|out| s.check(&body, &base, out));
        }
        if let Some(p) = &self.base_plate {
            at("base_plate", out, &|out| p.check(&body, &base, out));
        }
        if let Some(c) = &self.chimney_bars {
            at("chimney_bars", out, &|out| c.check(&body, &base, out));
        }
        if let Some(p) = &self.pad_bars {
            let size = [self.width.si(), self.length.si(), self.pad_height.si()];
            at("pad_bars", out, &|out| p.check(size, &base, out));
        }
        if let Some(h) = &self.pile_head_bars {
            if self.piles.is_empty() {
                out.say("pile_head_bars", "no micropiles for them to go round");
            }
            let high = self.pad_height.si();
            at("pile_head_bars", out, &|out| h.check(high, &base, out));
        }
    }
}

impl Block {
    /// Whether what it has inside can be built. Its base in `out` is `block`.
    pub(crate) fn check_steel(&self, out: &mut Problems) {
        let d = self.diameter.map(Length::si);
        let body = Body {
            size: [self.width, self.length].map(|v| v.map(Length::si).or(d).unwrap_or(0.0)),
            round: d.is_some(),
            high: self.depth.si() + self.above_ground.si(),
            pad: None,
            measures: &["length", "width", "diameter"],
            called: "block",
        };
        if self.socket.is_some() && self.base_plate.is_some() {
            out.say_with(
                "base_plate",
                &["socket"],
                "a pole stands in a hole or on a base plate",
            );
        }
        if let Some(p) = &self.base_plate {
            "block.base_plate".clone_into(&mut out.base);
            p.check(&body, "block", out);
        }
        if let Some(c) = &self.bars {
            "block.bars".clone_into(&mut out.base);
            c.check(&body, "block", out);
            if c.into_pad.is_some() {
                out.say("into_pad", "a block has no pad below it");
            }
            if c.lap.is_some() {
                out.say("lap", "a block has no pad that starter bars come out of");
            }
            // (What of the block its hole leaves for them.)
            if let (Some(s), Some(least)) = (self.socket, c.least_inset()) {
                let side = body.size[0].min(body.size[1]);
                if s.diameter.si() / 2.0 > side / 2.0 - least {
                    out.say("", "the bars run into the hole for the pole");
                    out.also_with(
                        ["socket.diameter", "length", "width", "diameter"]
                            .map(|m| format!("block.{m}")),
                    );
                }
            }
        }
        "block".clone_into(&mut out.base);
    }
}

impl Frame {
    /// Whether its bars fit. Its base in `out` is not set.
    pub(crate) fn check_steel(&self, out: &mut Problems) {
        let Some(b) = &self.bars else { return };
        "frame.bars".clone_into(&mut out.base);
        bar_strengths(out, b.yield_strength, b.tensile_strength);
        Laps::new(b.piece, b.piece_lap).check(out);
        given(
            out,
            &[
                ("cover", "the cover", b.cover),
                ("into", "into", b.into),
                ("bent", "the bent end", b.bent),
                ("bend_radius", "the radius of the bends", b.bend_radius),
            ],
        );
        b.links.iter().for_each(|l| l.check("links", out));
        let link = (b.links.as_ref())
            .and_then(|l| l.diameter)
            .map_or(0.0, Length::si);
        let mut high = 0.0;
        for (key, row) in [("above", &b.above), ("below", &b.below)] {
            let Some(row) = row else { continue };
            given(
                out,
                &[(&format!("{key}.diameter"), "the diameter", row.diameter)],
            );
            if row.number.is_some_and(|n| n < 2) {
                out.say(
                    &format!("{key}.number"),
                    "a beam has two bars at least, one in each corner of the links",
                );
            }
            let (Some(n), Some(d), Some(c)) = (row.number, row.diameter, b.cover) else {
                continue;
            };
            high += d.si();
            let bent = b.bent.map(|l| Bent {
                length: l,
                turn: b.bent_as,
                keys: ["bent", "bend_radius"],
            });
            if let Some(bent) = bent {
                let room = self.height.si() - 2.0 * (c.si() + link);
                bent.check(b.bend_radius, d, Some((room, "the beam")), out);
            }
            let room = self.width.si() - 2.0 * (c.si() + link);
            let need = f64::from(n) * d.si();
            if need > room + 1e-9 {
                out.say_with(
                    &format!("{key}.number"),
                    &[&format!("{key}.diameter"), "cover", "links.diameter"],
                    do_not_fit(n, d, room),
                );
                out.also_with(["frame.width".to_owned()]);
            }
        }
        if let Some(c) = b.cover
            && 2.0 * (c.si() + link) + high > self.height.si() + 1e-9
        {
            out.say_with(
                "cover",
                &["links.diameter", "above.diameter", "below.diameter"],
                "the bars above and below and their cover are higher than the beam",
            );
            out.also_with(["frame.height".to_owned()]);
        }
        out.base.clear();
    }
}

/// The concrete a leg or a pole is held in.
struct Body<'a> {
    /// Across, along, m.
    size: [f64; 2],
    round: bool,
    /// From its top to the underside, m.
    high: f64,
    /// Height of the pad that is the lower part of it.
    pad: Option<f64>,
    /// The keys of its measures.
    measures: &'a [&'a str],
    called: &'a str,
}

impl Body<'_> {
    /// Whether the point `p` with `r` round it is in it, seen from above.
    fn holds(&self, p: [f64; 2], r: f64) -> bool {
        if self.round {
            p[0].hypot(p[1]) + r <= self.size[0] / 2.0 + 1e-9
        } else {
            (0..2).all(|i| p[i].abs() + r <= self.size[i] / 2.0 + 1e-9)
        }
    }

    /// Whether a rectangle `size` about its middle is in it.
    fn holds_plate(&self, size: [f64; 2]) -> bool {
        if self.round {
            size[0].hypot(size[1]) <= self.size[0] + 1e-9
        } else {
            (0..2).all(|i| size[i] <= self.size[i] + 1e-9)
        }
    }

    fn ways(&self, base: &str) -> Vec<String> {
        let high = ["depth", "above_ground"];
        (self.measures.iter().chain(&high))
            .map(|m| format!("{base}.{m}"))
            .collect()
    }
}

/// A length in mm, in words.
pub fn mm(v: f64) -> String {
    let v = (v * 1e4).round() / 10.0;
    format!("{v} mm")
}

fn do_not_fit(n: u32, d: Length, room: f64) -> String {
    let need = f64::from(n) * d.si();
    format!(
        "{n} bars of {} are {} side by side: {} is there",
        mm(d.si()),
        mm(need),
        mm(room.max(0.0))
    )
}

/// Each of `values` above 0 where it is given.
fn given(out: &mut Problems, values: &[(&str, &str, Option<Length>)]) {
    for (at, what, v) in values {
        if let Some(v) = v {
            out.positive(at, what, v.si());
        }
    }
}

/// Each strength in `values` above 0 where it is given; none breaks before it
/// yields: `both` are the keys of the two, yield first.
fn strengths(out: &mut Problems, values: &[(&str, &str, Option<Stress>)], both: Option<[&str; 2]>) {
    for (at, what, v) in values {
        if let Some(v) = v {
            out.positive(at, what, v.si());
        }
    }
    let of = |key: &str| values.iter().find(|v| v.0 == key).and_then(|v| v.2);
    if let Some([yields, breaks]) = both
        && let (Some(y), Some(b)) = (of(yields), of(breaks))
        && b < y
    {
        out.say_with(breaks, &[yields], "the bolts would break before they yield");
    }
}

/// The same of bars.
fn bar_strengths(out: &mut Problems, yields: Option<Stress>, breaks: Option<Stress>) {
    const BREAKS: &str = "tensile_strength";
    let both = [
        (YIELDS[0], YIELDS[1], yields),
        (BREAKS, "the tensile strength", breaks),
    ];
    strengths(out, &both, None);
    if yields.zip(breaks).is_some_and(|(y, b)| b < y) {
        out.say_with(
            BREAKS,
            &[YIELDS[0]],
            "the bars would break before they yield",
        );
    }
}

/// The key and the words of a yield strength.
const YIELDS: [&str; 2] = ["yield_strength", "the yield strength"];

/// The radius of the middle of a bar of `d` whose bends have `inside`, m.
pub(crate) fn bend_radius(inside: Option<Length>, d: Length) -> Option<f64> {
    Some(inside?.si() + d.si() / 2.0)
}

/// A bent end as it is given.
struct Bent<'a> {
    length: Length,
    turn: Option<Turn>,
    /// The keys of its length and its radius.
    keys: [&'a str; 2],
}

impl Bent<'_> {
    /// Whether a bar of `d` can be bent so, its bend or hook in the height
    /// `room` of what it is in.
    fn check(
        &self,
        radius: Option<Length>,
        d: Length,
        room: Option<(f64, &str)>,
        out: &mut Problems,
    ) {
        let [length, inside] = self.keys;
        let Some(r) = bend_radius(radius, d) else {
            return;
        };
        if self.length.si() < r - 1e-9 {
            out.say_with(
                length,
                &[inside],
                format!("shorter than its bend, {} from the corner", mm(r)),
            );
        }
        if let Some((room, called)) = room
            && self.turn == Some(Turn::Hook)
            && 2.0 * r + d.si() > room + 1e-9
        {
            out.say_with(
                inside,
                &[length],
                format!(
                    "a hook so round is {} high: {} is there in {called}",
                    mm(2.0 * r + d.si()),
                    mm(room.max(0.0))
                ),
            );
        }
    }
}

fn some(out: &mut Problems, at: &str, what: &str, n: Option<u32>) {
    if n == Some(0) {
        out.say(at, format!("{what} from 1"));
    }
}

impl Stub {
    fn check(&self, body: &Body, base: &str, out: &mut Problems) {
        given(out, &[("length", "the stub's length", self.length)]);
        strengths(
            out,
            &[
                ("bond", "the bond", self.bond),
                (YIELDS[0], YIELDS[1], self.yield_strength),
            ],
            None,
        );
        if let Some(l) = self.length
            && l.si() > body.high + 1e-9
        {
            out.say(
                "length",
                format!(
                    "the stub is longer than the concrete is high, {}",
                    mm(body.high)
                ),
            );
            out.also_with(body.ways(base));
        }
        if let Some(p) = &self.end_plate {
            given(
                out,
                &[
                    ("end_plate.length", "the plate's length", p.length),
                    ("end_plate.width", "the plate's width", p.width),
                    ("end_plate.thickness", "the plate's thickness", p.thickness),
                ],
            );
            strengths(
                out,
                &[("end_plate.yield_strength", YIELDS[1], p.yield_strength)],
                None,
            );
            let in_pad =
                (self.length.zip(body.pad)).is_some_and(|(l, pad)| l.si() > body.high - pad + 1e-9);
            if let (Some(l), Some(w), false) = (p.length, p.width, in_pad)
                && !body.holds_plate([w.si(), l.si()])
            {
                out.say_with(
                    "end_plate.width",
                    &["end_plate.length", "length"],
                    "the end plate is wider than the chimney",
                );
                out.also_with(body.ways(base));
            }
        }
        for (k, c) in self.cleats.iter().enumerate() {
            c.check(k, self.length, body, base, out);
        }
    }
}

impl Cleat {
    /// The depths of those below each other, m; empty: not known.
    pub fn depths(&self) -> Vec<f64> {
        let n = self.number.unwrap_or(1).min(100);
        match (self.depth, self.spacing) {
            (Some(d), _) if n == 1 => vec![d.si()],
            (Some(d), Some(s)) => (0..n).map(|k| d.si() + f64::from(k) * s.si()).collect(),
            _ => Vec::new(),
        }
    }

    fn check(&self, k: usize, stub: Option<Length>, body: &Body, base: &str, out: &mut Problems) {
        let way = |key: &str| format!("cleat.{k}.{key}");
        for (key, what, v) in [
            ("length", "the cleat's length", self.length),
            ("depth", "the cleat's depth", self.depth),
            ("spacing", "the cleats' spacing", self.spacing),
            ("bolt_diameter", "the bolts' diameter", self.bolt_diameter),
        ] {
            given(out, &[(&way(key), what, v)]);
        }
        let [own, yields, breaks] = [
            "yield_strength",
            "bolt_yield_strength",
            "bolt_tensile_strength",
        ]
        .map(way);
        strengths(
            out,
            &[
                (&own, YIELDS[1], self.yield_strength),
                (
                    &yields,
                    "the bolts' yield strength",
                    self.bolt_yield_strength,
                ),
                (
                    &breaks,
                    "the bolts' tensile strength",
                    self.bolt_tensile_strength,
                ),
            ],
            Some([&yields, &breaks]),
        );
        some(out, &way("number"), "the number", self.number);
        some(out, &way("bolts"), "the bolts", self.bolts);
        if let (Some(last), Some(l)) = (self.depths().last(), stub)
            && *last > l.si() + 1e-9
        {
            out.say_with(
                &way("depth"),
                &["length", &way("number"), &way("spacing")],
                format!(
                    "a cleat {} deep is below the stub's end at {}",
                    mm(*last),
                    mm(l.si())
                ),
            );
        }
        if let Some(l) = self.length {
            let wide = body.size[0].min(body.size[1]);
            if l.si() > wide + 1e-9 {
                out.say(
                    &way("length"),
                    format!("the cleat is longer than the chimney is wide, {}", mm(wide)),
                );
                out.also_with(body.ways(base));
            }
        }
        if let (Some(n), Some(d), Some(l)) = (self.bolts, self.bolt_diameter, self.length)
            && f64::from(n) * d.si() > l.si()
        {
            out.say_with(
                &way("bolts"),
                &[&way("bolt_diameter"), &way("length")],
                "the bolts do not fit beside each other on the cleat",
            );
        }
    }
}

impl BasePlate {
    fn check(&self, body: &Body, base: &str, out: &mut Problems) {
        given(
            out,
            &[
                ("length", "the plate's length", self.length),
                ("width", "the plate's width", self.width),
                ("diameter", "the plate's diameter", self.diameter),
                ("thickness", "the plate's thickness", self.thickness),
                ("grout", "the grout", self.grout),
            ],
        );
        strengths(out, &[(YIELDS[0], YIELDS[1], self.yield_strength)], None);
        if self.diameter.is_some() && (self.length.is_some() || self.width.is_some()) {
            out.say_with(
                "diameter",
                &["length", "width"],
                "a plate takes length and width, or diameter",
            );
        }
        let size = [self.width, self.length].map(|v| v.or(self.diameter).map(Length::si));
        if let [Some(w), Some(l)] = size {
            let fits = match self.diameter {
                Some(_) => body.holds([0.0; 2], w / 2.0),
                None => body.holds_plate([w, l]),
            };
            if !fits {
                let at = if self.diameter.is_some() {
                    "diameter"
                } else {
                    "width"
                };
                out.say_with(
                    at,
                    &["length", "width"],
                    format!("the plate is wider than the {}", body.called),
                );
                out.also_with(body.ways(base));
            }
        }
        if let Some(b) = &self.bolts {
            b.check(self, size, body, base, out);
        }
        if let Some(k) = &self.shear_key {
            given(
                out,
                &[
                    ("shear_key.length", "the key's length", k.length),
                    ("shear_key.width", "the key's width", k.width),
                    ("shear_key.depth", "the key's depth", k.depth),
                ],
            );
            strengths(
                out,
                &[("shear_key.yield_strength", YIELDS[1], k.yield_strength)],
                None,
            );
            for (key, v, plate) in [("width", k.width, size[0]), ("length", k.length, size[1])] {
                if let (Some(v), Some(p)) = (v, plate)
                    && v.si() > p
                {
                    out.say_with(
                        &format!("shear_key.{key}"),
                        &[key, "diameter"],
                        "the shear key is wider than the plate",
                    );
                }
            }
            if k.depth.is_some_and(|d| d.si() > body.high) {
                out.say(
                    "shear_key.depth",
                    "the shear key is deeper than the concrete",
                );
                out.also_with(body.ways(base));
            }
        }
    }
}

impl AnchorBolts {
    fn check(
        &self,
        plate: &BasePlate,
        size: [Option<f64>; 2],
        body: &Body,
        base: &str,
        out: &mut Problems,
    ) {
        let own = out.base.clone();
        out.base = format!("{own}.bolts");
        for (at, what, v) in [
            ("circle", "the circle", self.circle),
            ("spacing_along", "the spacing", self.spacing_along),
            ("spacing_across", "the spacing", self.spacing_across),
            ("diameter", "the bolts' diameter", self.diameter),
            ("length", "the bolts' length", self.length),
            ("end_size", "the size of the end", self.end_size),
            ("end_thickness", "its thickness", self.end_thickness),
        ] {
            given(out, &[(at, what, v)]);
        }
        if let Some(a) = self.thread_area {
            out.positive("thread_area", "the thread's area", a.si());
            if (self.diameter)
                .is_some_and(|d| a.si() > std::f64::consts::FRAC_PI_4 * d.si().powi(2))
            {
                out.say_with(
                    "thread_area",
                    &["diameter"],
                    "the thread's area is more than the whole bolt's",
                );
            }
        }
        strengths(
            out,
            &[
                (YIELDS[0], YIELDS[1], self.yield_strength),
                (
                    "tensile_strength",
                    "the tensile strength",
                    self.tensile_strength,
                ),
            ],
            Some([YIELDS[0], "tensile_strength"]),
        );
        some(out, "number", "the number", self.number);
        some(out, "along", "the number", self.along);
        some(out, "across", "the number", self.across);
        let patterns = [
            self.number.is_some() || self.circle.is_some(),
            self.along.is_some()
                || self.across.is_some()
                || self.spacing_along.is_some()
                || self.spacing_across.is_some(),
            !self.at.is_empty(),
        ];
        if patterns.iter().filter(|p| **p).count() > 1 {
            out.say(
                "",
                "anchor bolts are given on a circle, in rows, or one by one",
            );
        }
        let measures = [
            "at",
            "number",
            "circle",
            "along",
            "across",
            "spacing_along",
            "spacing_across",
            "diameter",
        ];
        // Where it is said: at the pattern used.
        let at = match patterns {
            [true, ..] => "circle",
            [_, true, _] => "spacing_across",
            _ => "at",
        };
        let r = self.diameter.map_or(0.0, |d| d.si() / 2.0);
        let places = self.places();
        let in_plate = |p: &[f64; 2]| match (plate.diameter, size) {
            (Some(d), _) => p[0].hypot(p[1]) + r <= d.si() / 2.0 + 1e-9,
            (None, [Some(w), Some(l)]) => {
                p[0].abs() + r <= w / 2.0 + 1e-9 && p[1].abs() + r <= l / 2.0 + 1e-9
            }
            _ => true,
        };
        let of_plate = || ["length", "width", "diameter"].map(|m| format!("{own}.{m}"));
        if places.iter().any(|p| !in_plate(p)) {
            out.say_with(at, &measures, "a bolt is not within the plate");
            out.also_with(of_plate());
        } else if places.iter().any(|p| !body.holds(*p, r)) {
            out.say_with(
                at,
                &measures,
                format!("a bolt is outside the {}", body.called),
            );
            out.also_with(body.ways(base));
        }
        let near = (places.iter().enumerate()).any(|(k, p)| {
            (places[..k].iter()).any(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < 2.0 * r - 1e-9)
        });
        if near {
            out.say_with(at, &measures, "two bolts are in the same place");
        }
        if let Some(l) = self.length
            && l.si() > body.high + 1e-9
        {
            out.say(
                "length",
                format!(
                    "the bolts are longer than the concrete is high, {}",
                    mm(body.high)
                ),
            );
            out.also_with(body.ways(base));
        }
        out.base = own;
    }
}

impl Links {
    fn check(&self, at: &str, out: &mut Problems) {
        given(
            out,
            &[
                (&format!("{at}.diameter"), "the diameter", self.diameter),
                (&format!("{at}.spacing"), "the spacing", self.spacing),
                (&format!("{at}.lap"), "the lap", self.lap),
            ],
        );
        if let (Some(d), Some(s)) = (self.diameter, self.spacing)
            && s < d
        {
            out.say_with(
                &format!("{at}.spacing"),
                &[&format!("{at}.diameter")],
                "closer than the bars are thick",
            );
        }
    }
}

impl Cage {
    /// From the face of the concrete to the inside of the uprights, m.
    pub(crate) fn least_inset(&self) -> Option<f64> {
        Some(self.upright_inset()? + self.diameter?.si() / 2.0)
    }

    /// From the face of the concrete to the middle of the uprights, m.
    pub fn upright_inset(&self) -> Option<f64> {
        let link = (self.links.as_ref())
            .and_then(|l| l.diameter)
            .map_or(0.0, Length::si);
        Some(self.cover?.si() + link + self.diameter?.si() / 2.0)
    }

    /// The same of the starter bars, inside the uprights.
    pub fn starter_inset(&self) -> Option<f64> {
        Some(self.upright_inset()? + self.diameter?.si())
    }

    fn check(&self, body: &Body, base: &str, out: &mut Problems) {
        given(
            out,
            &[
                ("cover", "the cover", self.cover),
                ("diameter", "the diameter", self.diameter),
                ("into_pad", "into_pad", self.into_pad),
                ("foot", "the bent end", self.foot),
                ("head", "the bent end", self.head),
                ("bend_radius", "the radius of the bends", self.bend_radius),
                ("lap", "the lap", self.lap),
            ],
        );
        bar_strengths(out, self.yield_strength, self.tensile_strength);
        let laps = Laps::new(self.piece, self.piece_lap);
        laps.check(out);
        if body.pad.is_some() && laps.given() {
            let at = if self.piece.is_some() {
                "piece"
            } else {
                "piece_lap"
            };
            out.say(
                at,
                "the upright bars of a chimney lap beside starter bars: `lap` says how far",
            );
        }
        for (length, turn, key) in [(self.foot, None, "foot"), (self.head, self.head_as, "head")] {
            if let (Some(length), Some(d)) = (length, self.diameter) {
                let keys = [key, "bend_radius"];
                Bent { length, turn, keys }.check(self.bend_radius, d, None, out);
            }
        }
        if let (Some(lap), Some(pad)) = (self.lap, body.pad)
            && lap.si() > body.high - pad - self.cover.map_or(0.0, Length::si) + 1e-9
        {
            out.say_with(
                "lap",
                &["cover"],
                "the starter bars come out of the top of the chimney",
            );
            out.also_with(body.ways(base));
        }
        some(out, "number", "the number", self.number);
        if let Some(l) = &self.links {
            l.check("links", out);
        }
        if let Some(n) = self.number {
            if !body.round && !n.is_multiple_of(4) {
                out.say(
                    "number",
                    "round a square: 4, 8, 12, \u{2026}, one in each corner and as many on every \
                     side",
                );
            } else if body.round && n < 3 {
                out.say("number", "round a circle: three at least");
            }
        }
        if let (Some(into), Some(pad)) = (self.into_pad, body.pad)
            && into.si() > pad + 1e-9
        {
            out.say(
                "into_pad",
                format!("more than the pad is high, {}", mm(pad)),
            );
            out.also_with([format!("{base}.pad_height")]);
        }
        // (Starter bars lie inside them.)
        let inset = if self.lap.is_some() {
            self.starter_inset()
        } else {
            self.upright_inset()
        };
        let (Some(inset), Some(d)) = (inset, self.diameter) else {
            return;
        };
        let wide = body.size[0].min(body.size[1]);
        let between = wide - 2.0 * inset;
        let depends = &["diameter", "links.diameter", "number"];
        if between < d.si() {
            out.say_with(
                "cover",
                depends,
                format!("no room for the bars: the {} is {}", body.called, mm(wide)),
            );
            out.also_with(body.ways(base));
            return;
        }
        let Some(n) = self.number.filter(|n| *n >= 3) else {
            return;
        };
        let step = if body.round {
            between * (std::f64::consts::PI / f64::from(n)).sin()
        } else {
            between / f64::from((n / 4).max(1))
        };
        if step < d.si() - 1e-9 {
            out.say_with(
                "number",
                &["diameter", "cover", "links.diameter"],
                format!(
                    "{n} bars of {} do not fit round it: {} from one to the next",
                    mm(d.si()),
                    mm(step)
                ),
            );
            out.also_with(body.ways(base));
        }
    }
}

impl PadBars {
    /// The four mats with their keys: below along, below across, above along,
    /// above across.
    pub fn mats(&self) -> [(&'static str, bool, Way, Option<&Mat>); 4] {
        [
            ("below_along", false, Way::Along, self.below_along.as_ref()),
            (
                "below_across",
                false,
                Way::Across,
                self.below_across.as_ref(),
            ),
            ("above_along", true, Way::Along, self.above_along.as_ref()),
            (
                "above_across",
                true,
                Way::Across,
                self.above_across.as_ref(),
            ),
        ]
    }

    /// `size`: across, along, high.
    fn check(&self, size: [f64; 3], base: &str, out: &mut Problems) {
        bar_strengths(out, self.yield_strength, self.tensile_strength);
        given(
            out,
            &[
                ("cover", "the cover", self.cover),
                ("bend_radius", "the radius of the bends", self.bend_radius),
            ],
        );
        Laps::new(self.piece, self.piece_lap).check(out);
        let mut high = 0.0;
        for (key, _, way, mat) in self.mats() {
            let Some(m) = mat else { continue };
            let at = |k: &str| format!("{key}.{k}");
            given(
                out,
                &[
                    (&at("diameter"), "the diameter", m.diameter),
                    (&at("spacing"), "the spacing", m.spacing),
                    (&at("bent"), "the bent end", m.bent),
                ],
            );
            some(out, &at("number"), "the number", m.number);
            if m.number.is_some() && m.spacing.is_some() {
                out.say_with(
                    &at("number"),
                    &[&at("spacing")],
                    "a number or a spacing, not both",
                );
            }
            let (Some(d), Some(c)) = (m.diameter, self.cover) else {
                continue;
            };
            high += d.si();
            // The side they lie beside each other on.
            let (side, measure) = match way {
                Way::Along => (size[0], "width"),
                Way::Across => (size[1], "length"),
            };
            let room = side - 2.0 * c.si();
            let n = m.count(room - d.si()).unwrap_or(0) as f64;
            if n * d.si() > room + 1e-9 && n > 0.0 {
                let (key, what) = match m.number {
                    Some(n) => ("number", do_not_fit(n, d, room)),
                    None => ("spacing", "closer than the bars are thick".to_owned()),
                };
                out.say_with(&at(key), &[&at("diameter"), "cover"], what);
                out.also_with([format!("{base}.{measure}")]);
            }
            if let Some(length) = m.bent {
                let keys = [&*at("bent"), "bend_radius"];
                let room = size[2] - 2.0 * c.si();
                Bent {
                    length,
                    turn: m.bent_as,
                    keys,
                }
                .check(self.bend_radius, d, Some((room, "the pad")), out);
            }
            if let Some(b) = m.bent.filter(|_| m.bent_as != Some(Turn::Hook))
                && b.si() > size[2] - 2.0 * c.si() + 1e-9
            {
                out.say_with(
                    &at("bent"),
                    &["cover"],
                    format!(
                        "longer than the pad less its cover, {}",
                        mm(size[2] - 2.0 * c.si())
                    ),
                );
                out.also_with([format!("{base}.pad_height")]);
            }
        }
        if let Some(c) = self.cover
            && high > 0.0
            && 2.0 * c.si() + high > size[2] + 1e-9
        {
            out.say_with(
                "cover",
                &[
                    "below_along.diameter",
                    "below_across.diameter",
                    "above_along.diameter",
                    "above_across.diameter",
                ],
                "the bars and their cover are higher than the pad",
            );
            out.also_with([format!("{base}.pad_height")]);
        }
    }
}

impl HeadBars {
    fn check(&self, high: f64, base: &str, out: &mut Problems) {
        bar_strengths(out, self.yield_strength, self.tensile_strength);
        for (at, what, v) in [
            ("diameter", "the diameter", self.diameter),
            ("ring", "the ring", self.ring),
            ("first", "the height of the lowest", self.first),
            ("spacing", "the spacing", self.spacing),
            ("lap", "the lap", self.lap),
        ] {
            given(out, &[(at, what, v)]);
        }
        some(out, "number", "the number", self.number);
        let last = self.levels().last().copied();
        let r = self.diameter.map_or(0.0, |d| d.si() / 2.0);
        if last.is_some_and(|z| z + r > high + 1e-9) {
            out.say_with(
                "number",
                &["first", "spacing", "diameter"],
                format!("the highest ring is above the pad, {} high", mm(high)),
            );
            out.also_with([format!("{base}.pad_height")]);
        }
    }

    /// The heights of the rings above the pad's underside, m; empty: not
    /// known.
    pub fn levels(&self) -> Vec<f64> {
        let (Some(n), Some(first)) = (self.number, self.first) else {
            return Vec::new();
        };
        let n = n.min(200);
        match self.spacing {
            _ if n == 1 => vec![first.si()],
            Some(s) => (0..n).map(|k| first.si() + f64::from(k) * s.si()).collect(),
            None => Vec::new(),
        }
    }
}
