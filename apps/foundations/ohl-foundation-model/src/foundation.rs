// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Types of foundations (`*.ohlfo`, one per file): what is built, no
//! ground and no load.
//!
//! ```toml
//! format = "ohl-foundation"
//! version = 1
//! id = "block-2x2x2.5"
//! name = "Block 2 × 2 × 2.5 m (invented)"
//!
//! [block]                      # exactly one of: embedded, block, footing, slab
//! length = "2 m"               # along the line; or diameter
//! width = "2 m"                # across
//! depth = "2.5 m"              # its underside below the surface
//! above_ground = "0.2 m"
//! socket = { depth = "1.8 m", diameter = "0.5 m" }   # optional: a pole in it
//! contact = "cast_against_ground"   # or "backfilled"; not given is said
//!
//! [concrete]                   # block and footing
//! density = "2400 kg/m3"
//! class = "C25/30"             # optional, words for a norm plugin
//! ```
//!
//! - `[embedded]`: a pole set in the ground itself (`depth`, its
//!   `diameter`, the hole's `hole_diameter`, what it is filled with, its
//!   `bending_stiffness` by depth).
//! - `[block]`: one block of concrete under a structure with one foot.
//! - `[footing]`: one per leg of a pylon, a pad with a chimney; the pit
//!   above the pad is filled again, with `[footing.fill]` where the fill's
//!   own values are known, and micropiles under the pad as `[[footing.pile]]`
//!   ([`crate::piles`]).
//! - `[frame]` beside it: beams that tie the four footings of a pylon to a
//!   closed frame, or two by two ([`Frame`]).
//! - `[slab]`: one pad under all four legs, with the fields of a footing;
//!   its chimneys are the four plinths.
//! - The steel inside, version 2 ([`crate::steel`]): `stub` or `base_plate`,
//!   `chimney_bars`, `pad_bars` and `pile_head_bars` of a footing or a slab,
//!   `base_plate` and `bars` of a block, `bars` of a frame, `[steel]`; what is
//!   said of laps along the bars, version 4 ([`crate::laps`]).
//!
//! How deep a pole must stand, how long it may stand in concrete, the
//! classes a concrete needs are a norm plugin's; it reads these fields.

use ohl_core::units::{Angle, Density, Length, STANDARD_GRAVITY, Stress};
use serde::{Deserialize, Serialize};

use crate::laps::{self, LAPS_SINCE_VERSION};
use crate::origin::{Given, Missing, Origin};
use crate::parts::{self, EntryOrigin, PARTS_SINCE_VERSION, Parts, Taken};
use crate::piles::{self, PileRow};
use crate::problem::{Problem, Problems};
use crate::steel::{
    BasePlate, BeamBars, Cage, HeadBars, PadBars, STEEL_SINCE_VERSION, SteelOfAll, Stub,
};
use crate::units::{BendingStiffness, ForcePerVolume};

/// `format` of a foundation file.
pub const FOUNDATION_FILE_FORMAT: &str = "ohl-foundation";
/// Newest format version read.
pub const FOUNDATION_FILE_VERSION: u32 = 5;
/// The first with [`Frame::ties`].
pub const PAIRS_SINCE_VERSION: u32 = 5;
/// File extension of foundations.
pub const FOUNDATION_FILE_EXTENSION: &str = "ohlfo";

/// A type of foundation. Exactly one of its shapes is given.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoundationType {
    /// `"ohl-foundation"` (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Format version (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// Unique id.
    pub id: String,
    /// Name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Drawing or record it is from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// A pole set in the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedded: Option<Embedded>,
    /// A block under one foot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<Block>,
    /// A pad with a chimney under each leg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footing: Option<Footing>,
    /// Beams between the four footings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Frame>,
    /// One pad under all four legs, a chimney under each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slab: Option<Footing>,
    /// The concrete of a block, footing or slab, and of a frame's beams.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concrete: Option<Concrete>,
    /// The steel of all bars, plates and bolts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steel: Option<SteelOfAll>,
    /// What of it came from the library of foundation parts.
    #[serde(skip)]
    pub taken: Vec<Taken>,
}

/// A pole set in the ground itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Embedded {
    /// The pole's end below the surface.
    pub depth: Length,
    /// The pole's diameter in the ground, the smallest where it changes;
    /// none: the structure's at its ground line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter: Option<Length>,
    /// The hole's diameter; none: driven or as wide as the pole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_diameter: Option<Length>,
    /// What the hole is filled with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Fill>,
    /// The pole's own bending stiffness E·I, by depth, in a straight line
    /// between two depths and the same above the first and below the last;
    /// a depth given twice is a step. None: the structure's at its ground
    /// line, all the way down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bending_stiffness: Vec<StiffnessAt>,
}

/// A pole's bending stiffness at a depth.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StiffnessAt {
    /// Below the surface.
    #[serde(default)]
    pub at: Length,
    /// E·I there.
    pub value: BendingStiffness,
}

/// What a pole's hole is filled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    /// The ground dug out, tamped in layers.
    Excavated,
    /// Gravel or stones, tamped in layers.
    Gravel,
    /// Concrete.
    Concrete,
}

/// A block of concrete under one foot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    /// Along the line (with `width`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Length>,
    /// Across the line (with `length`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<Length>,
    /// Round: its diameter (instead of `length` and `width`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter: Option<Length>,
    /// Its underside below the surface.
    pub depth: Length,
    /// Its top above the surface.
    #[serde(default)]
    pub above_ground: Length,
    /// The hole a pole stands in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket: Option<Socket>,
    /// What its sides stand against; none: not given, said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<Contact>,
    /// The plate a pole stands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_plate: Option<BasePlate>,
    /// Its reinforcement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bars: Option<Cage>,
}

/// What the sides of a block or footing stand against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contact {
    /// The concrete cast against the ground as it stands.
    CastAgainstGround,
    /// A pit filled again beside the concrete.
    Backfilled,
}

/// The hole of a block a pole stands in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Socket {
    /// Below the block's top.
    pub depth: Length,
    /// Its diameter.
    pub diameter: Length,
}

/// A pad with a chimney, one per leg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Footing {
    /// The pad along the line.
    pub length: Length,
    /// The pad across the line.
    pub width: Length,
    /// The pad's height.
    pub pad_height: Length,
    /// The chimney's side (square); or `chimney_diameter`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chimney_width: Option<Length>,
    /// The chimney's diameter (round).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chimney_diameter: Option<Length>,
    /// The pad's underside below the surface.
    pub depth: Length,
    /// The chimney's top above the surface.
    #[serde(default)]
    pub above_ground: Length,
    /// What its sides stand against; none: not given, said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<Contact>,
    /// How the leg is held in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchorage: Option<Anchorage>,
    /// What the pit is filled with; none: not known, the ground's values are
    /// taken and that is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<PitFill>,
    /// `false`: the ground under the pad is not counted on, the micropiles
    /// hold the whole load (soft ground that settles away, a pad on fill).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pad_carries: Option<bool>,
    /// Micropiles under the pad, by rows.
    #[serde(default, rename = "pile", skip_serializing_if = "Vec::is_empty")]
    pub piles: Vec<PileRow>,
    /// The leg set in the concrete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stub: Option<Stub>,
    /// Or the plate it stands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_plate: Option<BasePlate>,
    /// The chimney's reinforcement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chimney_bars: Option<Cage>,
    /// The pad's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pad_bars: Option<PadBars>,
    /// That round the heads of the micropiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pile_head_bars: Option<HeadBars>,
}

impl Footing {
    /// The chimney's area in plan, m².
    pub fn chimney_area(&self) -> f64 {
        plan(
            self.chimney_width,
            self.chimney_width,
            self.chimney_diameter,
        )
        .unwrap_or(0.0)
    }
}

/// Which of a structure's four feet the beams tie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TiedFeet {
    /// All four, a beam along each side.
    #[default]
    All,
    /// Two by two, the feet along the line: a beam on the left, one on the right.
    Along,
    /// Two by two, the feet across the line: a beam behind, one ahead.
    Across,
}

impl TiedFeet {
    /// Whether beams run along the line (`ahead`) or across it.
    pub fn has(self, ahead: bool) -> bool {
        match self {
            Self::All => true,
            Self::Along => ahead,
            Self::Across => !ahead,
        }
    }
}

/// Beams that tie the four footings of a structure to a closed frame, one
/// along each side, all alike, or two by two ([`TiedFeet`]); the footings may be as
/// small as the beams are wide, a frame that bears by its beams alone.
///
/// ```toml
/// [frame]
/// width = "0.6 m"
/// height = "0.8 m"
/// underside = "2.0 m"          # below the surface
/// on_ground = true             # false: a gap or soft fill below, it bears nothing
/// ties = "along"               # version 5: two by two along the line; "across"
/// origin = "records"
/// elasticity = "30 GPa"        # of the concrete, uncracked
/// cracked_share = "0.4"        # of the bending stiffness left once cracked
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    /// Width of a beam.
    pub width: Length,
    /// Its height.
    pub height: Length,
    /// Its underside below the surface.
    pub underside: Length,
    /// Whether it lies on ground that carries. `false`: a gap or soft fill
    /// below it, or ground that shrinks or settles away.
    pub on_ground: bool,
    /// Which feet they tie; none: all four.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ties: Option<TiedFeet>,
    /// Where its values come from, unless one says otherwise.
    pub origin: Origin,
    /// The document they are in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The concrete's modulus of elasticity, uncracked; none: not known, the
    /// frame is not calculated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elasticity: Option<Given<Stress>>,
    /// What is left of the stiffness once the concrete has cracked, above 0
    /// to 1; none: not known, calculated uncracked only and said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cracked_share: Option<Given<f64>>,
    /// The beams' reinforcement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bars: Option<BeamBars>,
}

impl Frame {
    /// Which feet the beams tie.
    pub fn tied(&self) -> TiedFeet {
        self.ties.unwrap_or_default()
    }

    fn check(&self, footing: &Footing, out: &mut Problems) {
        out.base = "frame".into();
        for (at, what, v) in [
            ("width", "the frame's width", self.width),
            ("height", "the frame's height", self.height),
            ("underside", "the frame's underside", self.underside),
        ] {
            out.positive(at, what, v.si());
        }
        out.base.clear();
        if self.width > footing.width || self.width > footing.length {
            out.say_with(
                "frame.width",
                &["footing.width", "footing.length"],
                "the frame's beams are wider than the pads",
            );
        }
        if self.underside > footing.depth {
            out.say_with(
                "frame.underside",
                &["footing.depth"],
                "the frame's beams lie deeper than the pads",
            );
        }
        let top = self.underside.si() - self.height.si();
        if top < -footing.above_ground.si() {
            out.say_with(
                "frame.height",
                &["frame.underside", "footing.above_ground"],
                "the frame's beams reach above the chimneys",
            );
        }
        if let Some(e) = &self.elasticity
            && !(e.value.si().is_finite() && e.value.si() > 0.0)
        {
            out.say("frame.elasticity", "the frame's elasticity is not above 0");
        }
        if let Some(s) = &self.cracked_share
            && !(s.value > 0.0 && s.value <= 1.0)
        {
            out.say(
                "frame.cracked_share",
                "the frame's cracked_share from above 0 to 1",
            );
        }
        self.check_steel(out);
    }
}

/// The ground filled back into a footing's pit, all of it above the pad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PitFill {
    /// Where its values come from, unless one says otherwise.
    pub origin: Origin,
    /// The document they are in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// Weight per volume above the groundwater.
    pub weight: Given<ForcePerVolume>,
    /// Weight per volume full of water (without buoyancy); none: as above
    /// the water, which is less (safe side).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_saturated: Option<Given<ForcePerVolume>>,
    /// Effective angle of friction φ'.
    pub friction_angle: Given<Angle>,
}

impl PitFill {
    /// The weight per volume, N/m³, less the water's below it.
    pub fn weight_at(&self, below_water: bool) -> f64 {
        let dry = self.weight.value.si();
        if below_water {
            let full = (self.weight_saturated.as_ref()).map_or(dry, |v| v.value.si());
            (full - crate::units::WATER.si()).max(0.0)
        } else {
            dry
        }
    }

    /// Its base in `out` is the fill's.
    fn check(&self, out: &mut Problems) {
        let (dry, full) = (&self.weight, &self.weight_saturated);
        let good = |v: &Given<ForcePerVolume>| v.value.si().is_finite() && v.value.si() > 0.0;
        for (at, v) in [("weight", Some(dry)), ("weight_saturated", full.as_ref())] {
            if v.is_some_and(|v| !good(v)) {
                out.say(at, "the fill's weight is not above 0");
            }
        }
        if full.as_ref().is_some_and(|v| v.value < dry.value) {
            out.say_with(
                "weight_saturated",
                &["weight"],
                "the fill's weight_saturated is less than its weight",
            );
        }
        if !(0.0..std::f64::consts::FRAC_PI_2).contains(&self.friction_angle.value.si()) {
            out.say(
                "friction_angle",
                "the fill's friction_angle from 0 to below 90 deg",
            );
        }
    }
}

/// How a leg is held in its foundation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchorage {
    /// A stub of the leg set in the concrete.
    Stub,
    /// A base plate on anchor bolts.
    BasePlate,
}

/// The concrete.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Concrete {
    /// Its density with the reinforcement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<Density>,
    /// Its modulus of elasticity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elasticity: Option<Stress>,
    /// Its compressive strength on cylinders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<Stress>,
    /// Its largest aggregate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub largest_aggregate: Option<Length>,
    /// Its class, words for a norm plugin.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub class: String,
}

/// A plan shape.
fn plan(length: Option<Length>, width: Option<Length>, diameter: Option<Length>) -> Option<f64> {
    match (length, width, diameter) {
        (Some(l), Some(w), None) => Some(l.si() * w.si()),
        (None, None, Some(d)) => Some(std::f64::consts::FRAC_PI_4 * d.si().powi(2)),
        _ => None,
    }
}

/// Whether a file with this `format` and `version` is read here.
fn header(format: Option<&str>, version: Option<u32>) -> Result<(), String> {
    ohl_core::files::check_header(
        format,
        version,
        FOUNDATION_FILE_FORMAT,
        FOUNDATION_FILE_VERSION,
        "foundation",
    )
}

impl FoundationType {
    /// Parses and checks a file that names no entry of a library: one that
    /// does is refused.
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::parse_with(text, &Parts::default())
    }

    /// Parses and checks a file, the entries it names taken from `parts`.
    pub fn parse_with(text: &str, parts: &Parts) -> Result<Self, String> {
        let values: Option<toml::Table> = toml::from_str(text).ok();
        // (First: of a file of a newer program its version is said, not the
        // first word that is not known here.)
        if let Some(v) = &values {
            let version = v.get("version").and_then(toml::Value::as_integer);
            header(
                v.get("format").and_then(toml::Value::as_str),
                version.and_then(|v| u32::try_from(v).ok()),
            )?;
        }
        let new = values.as_ref().is_some_and(parts::needs_version);
        let laps = values.as_ref().is_some_and(laps::needs_version);
        let f: Self = match values {
            Some(mut values) if new && parts::has_names(&values) => {
                let id = values.get("id").and_then(toml::Value::as_str);
                let id = id.unwrap_or_default().to_owned();
                let filled = parts::fill(&mut values, parts);
                if let Some(p) = filled.problems.first() {
                    return Err(format!("foundation {id}: {}: {p}", p.at));
                }
                let mut f: Self =
                    toml::Value::Table(values)
                        .try_into()
                        .map_err(|e: toml::de::Error| {
                            format!("foundation {id}: {}", e.to_string().trim())
                        })?;
                f.taken = filled.taken;
                f
            }
            _ => toml::from_str(text).map_err(|e| e.to_string())?,
        };
        if f.has_steel() && f.version.is_some_and(|v| v < STEEL_SINCE_VERSION) {
            return Err(format!(
                "foundation {}: the steel inside it needs version = {STEEL_SINCE_VERSION}",
                f.id
            ));
        }
        if new && f.version.is_some_and(|v| v < PARTS_SINCE_VERSION) {
            return Err(format!(
                "foundation {}: a name of the library, a thread's area or a bar's tensile strength \
                 needs version = {PARTS_SINCE_VERSION}",
                f.id
            ));
        }
        if laps && f.version.is_some_and(|v| v < LAPS_SINCE_VERSION) {
            return Err(format!(
                "foundation {}: `piece` and `piece_lap`, the laps along its bars, need version = \
                 {LAPS_SINCE_VERSION}",
                f.id
            ));
        }
        if f.frame.as_ref().is_some_and(|b| b.ties.is_some())
            && f.version.is_some_and(|v| v < PAIRS_SINCE_VERSION)
        {
            return Err(format!(
                "foundation {}: `ties` of its [frame] needs version = {PAIRS_SINCE_VERSION}",
                f.id
            ));
        }
        f.check().map_err(|e| format!("foundation {}: {e}", f.id))?;
        Ok(f)
    }

    /// Whether it can be built: one shape, its parts fitting each other. The
    /// error is the first of [`Self::problems`].
    pub fn check(&self) -> Result<(), String> {
        self.found().first()
    }

    /// All that keeps it from being built, each with the value it is said of.
    pub fn problems(&self) -> Vec<Problem> {
        self.found().all
    }

    fn found(&self) -> Problems {
        let mut out = Problems::default();
        if self.id.trim().is_empty() {
            out.say("id", "no id");
        }
        let shapes = [
            self.embedded.is_some(),
            self.block.is_some(),
            self.footing.is_some(),
            self.slab.is_some(),
        ];
        if shapes.iter().filter(|s| **s).count() != 1 {
            out.say(
                "",
                "exactly one of [embedded], [block], [footing] and [slab]",
            );
        }
        if let Some(e) = &self.embedded {
            e.check(&mut out);
            if self.concrete.is_some() {
                out.say("concrete", "[concrete] belongs to a block or a footing");
            }
            if self.steel.is_some() {
                out.say("steel", "[steel] belongs to a block or a footing");
            }
        }
        if let Some(b) = &self.block {
            b.check(&mut out);
        }
        out.base.clear();
        if let Some(d) = self.steel.as_ref().and_then(|s| s.density) {
            out.positive("steel.density", "the steel's density", d.si());
        }
        let concrete = self.concrete.as_ref();
        for (at, what, v) in [
            (
                "steel.elasticity",
                "the steel's elasticity",
                self.steel.as_ref().and_then(|s| s.elasticity),
            ),
            (
                "concrete.elasticity",
                "the concrete's elasticity",
                concrete.and_then(|c| c.elasticity),
            ),
            (
                "concrete.strength",
                "the concrete's strength",
                concrete.and_then(|c| c.strength),
            ),
        ] {
            if let Some(v) = v {
                out.positive(at, what, v.si());
            }
        }
        if let Some(d) = concrete.and_then(|c| c.largest_aggregate) {
            out.positive(
                "concrete.largest_aggregate",
                "the largest aggregate",
                d.si(),
            );
        }
        if let Some(f) = &self.frame {
            match &self.footing {
                Some(footing) => f.check(footing, &mut out),
                None => out.say("frame", "a [frame] ties footings: it needs a [footing]"),
            }
        }
        if self.slab.as_ref().is_some_and(|s| !s.piles.is_empty()) {
            out.say(
                "slab.pile",
                "micropiles under a [slab] are not calculated yet",
            );
        }
        for (base, f) in [("footing", &self.footing), ("slab", &self.slab)] {
            if let Some(f) = f {
                base.clone_into(&mut out.base);
                f.check(&mut out);
            }
        }
        out.base.clear();
        out
    }

    /// The entries of the library it takes values from that are nothing to
    /// build on yet, each once: its list and id in words, and why.
    pub fn entries_to_confirm(&self) -> Vec<(String, EntryOrigin)> {
        let mut out = Vec::new();
        for t in &self.taken {
            if let Some(o) = t.origin.filter(|o| o.to_confirm()) {
                let entry = (format!("{} {}", t.list.words(), t.id), o);
                if !out.contains(&entry) {
                    out.push(entry);
                }
            }
        }
        out
    }

    /// What has still to be confirmed at the site, in words.
    pub fn to_confirm(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (entry, o) in self.entries_to_confirm() {
            out.push(format!("{entry} of foundation {} ({})", self.id, o.words()));
        }
        if let Some(f) = &self.frame {
            for (what, given) in [
                ("elasticity", f.elasticity.as_ref().map(|v| v.origin)),
                ("cracked_share", f.cracked_share.as_ref().map(|v| v.origin)),
            ] {
                let origin = given.map(|o| o.unwrap_or(f.origin));
                if let Some(o) = origin.filter(|o| o.to_confirm()) {
                    let words = o.words();
                    out.push(format!("frame of foundation {}: {what} ({words})", self.id));
                }
            }
        }
        let Some(f) = self.footing.as_ref().or(self.slab.as_ref()) else {
            return out;
        };
        if let Some(fill) = &f.fill {
            let saturated = fill.weight_saturated.as_ref();
            for (what, given) in [
                ("weight", Some(fill.weight.origin)),
                ("saturated weight", saturated.map(|v| v.origin)),
                ("friction angle", Some(fill.friction_angle.origin)),
            ] {
                let Some(o) = given.map(|o| o.unwrap_or(fill.origin)) else {
                    continue;
                };
                if o.to_confirm() {
                    out.push(format!(
                        "fill of foundation {}: {what} ({})",
                        self.id,
                        o.words()
                    ));
                }
            }
        }
        for (k, row) in f.piles.iter().enumerate() {
            if let Some(t) = row.tested.as_ref().filter(|t| t.origin.to_confirm()) {
                out.push(format!(
                    "pile {} of foundation {}: load test ({})",
                    row.title(k),
                    self.id,
                    t.origin.words()
                ));
            }
        }
        out
    }

    /// Its underside below the surface, m.
    pub fn depth(&self) -> f64 {
        self.embedded
            .as_ref()
            .map(|e| e.depth)
            .or(self.block.as_ref().map(|b| b.depth))
            .or(self.footing.as_ref().map(|f| f.depth))
            .or(self.slab.as_ref().map(|f| f.depth))
            .map_or(0.0, Length::si)
    }

    /// A slab as one footing under the middle of its four legs: the same pad,
    /// and one chimney as large in plan as the four together (twice their
    /// width), without what is inside. None: it is no slab.
    #[must_use]
    pub fn slab_as_footing(&self) -> Option<Self> {
        let slab = self.slab.as_ref()?;
        let twice = |v: Option<Length>| v.map(|v| Length::from_si(2.0 * v.si()));
        Some(Self {
            footing: Some(Footing {
                chimney_width: twice(slab.chimney_width),
                chimney_diameter: twice(slab.chimney_diameter),
                stub: None,
                base_plate: None,
                chimney_bars: None,
                pad_bars: None,
                pile_head_bars: None,
                ..slab.clone()
            }),
            slab: None,
            ..self.clone()
        })
    }

    /// The volume of its concrete, m³, without a frame's beams: all of it, and what of it lies more
    /// than `below` m under the surface (the part in the groundwater).
    pub fn concrete_volume(&self, below: f64) -> (f64, f64) {
        // Upright prisms: area, top and underside (depths; above the
        // surface negative), and +1 for concrete, −1 for a hole in it.
        let mut parts: Vec<(f64, f64, f64, f64)> = Vec::new();
        if let Some(b) = &self.block {
            let area = plan(b.length, b.width, b.diameter).unwrap_or(0.0);
            let top = -b.above_ground.si();
            parts.push((area, top, b.depth.si(), 1.0));
            if let Some(s) = b.socket {
                let hole = plan(None, None, Some(s.diameter)).unwrap_or(0.0);
                parts.push((hole, top, top + s.depth.si(), -1.0));
            }
        }
        if let Some(f) = &self.footing {
            let pad_top = f.depth.si() - f.pad_height.si();
            parts.push((f.length.si() * f.width.si(), pad_top, f.depth.si(), 1.0));
            parts.push((f.chimney_area(), -f.above_ground.si(), pad_top, 1.0));
        }
        parts.iter().fold((0.0, 0.0), |(all, under), p| {
            let (area, top, bottom, sign) = *p;
            let wet = (bottom - top.max(below)).max(0.0);
            (
                all + sign * area * (bottom - top),
                under + sign * area * wet,
            )
        })
    }

    /// The weight of its concrete, N, less the water it displaces with the
    /// groundwater `water` m deep (none: none reaches it).
    pub fn weight(&self, water: Option<f64>) -> Result<f64, Missing> {
        let (all, wet) = self.concrete_volume(water.unwrap_or(f64::INFINITY));
        if all == 0.0 {
            return Ok(0.0);
        }
        let density = self
            .concrete
            .as_ref()
            .and_then(|c| c.density)
            .ok_or_else(|| Missing {
                what: "density of its concrete".into(),
                of: format!("foundation {}", self.id),
            })?;
        Ok(all * density.si() * STANDARD_GRAVITY - wet * crate::units::WATER.si())
    }
}

/// Said where `above_ground` is not finite or below 0.
fn above(out: &mut Problems, v: Length) {
    if !(v.si().is_finite() && v.si() >= 0.0) {
        out.say("above_ground", "above_ground is below 0");
    }
}

impl Embedded {
    fn check(&self, out: &mut Problems) {
        "embedded".clone_into(&mut out.base);
        out.positive("depth", "depth", self.depth.si());
        if let Some(d) = self.diameter {
            out.positive("diameter", "diameter", d.si());
        }
        if let Some(d) = self.hole_diameter {
            out.positive("hole_diameter", "hole_diameter", d.si());
            if self.diameter.is_some_and(|p| p > d) {
                out.say_with(
                    "hole_diameter",
                    &["diameter"],
                    "the hole is narrower than the pole",
                );
            }
        }
        let mut last = 0.0;
        for (k, s) in self.bending_stiffness.iter().enumerate() {
            let (at, v) = (s.at.si(), s.value.si());
            if !(at.is_finite() && at >= last) {
                out.say(
                    &format!("bending_stiffness.{k}.at"),
                    "the depths of bending_stiffness go down from the surface",
                );
            }
            if !(v.is_finite() && v > 0.0) {
                out.say(
                    &format!("bending_stiffness.{k}.value"),
                    "bending_stiffness is not above 0",
                );
            }
            last = at;
        }
        out.base.clear();
    }
}

impl Block {
    fn check(&self, out: &mut Problems) {
        "block".clone_into(&mut out.base);
        out.positive("depth", "depth", self.depth.si());
        for (what, v) in [
            ("length", self.length),
            ("width", self.width),
            ("diameter", self.diameter),
        ] {
            if let Some(v) = v {
                out.positive(what, what, v.si());
            }
        }
        let area = plan(self.length, self.width, self.diameter);
        if area.is_none() {
            out.say("", "a block takes length and width, or diameter");
        }
        above(out, self.above_ground);
        if let Some(s) = self.socket {
            out.positive("socket.depth", "socket depth", s.depth.si());
            out.positive("socket.diameter", "socket diameter", s.diameter.si());
            let least = self.diameter.or(self
                .length
                .zip(self.width)
                .map(|(l, w)| if l < w { l } else { w }));
            const NOT: &str = "the socket does not fit into the block";
            if s.depth.si() >= self.depth.si() + self.above_ground.si() {
                out.say_with("socket.depth", &["depth", "above_ground"], NOT);
            }
            let hole = plan(None, None, Some(s.diameter));
            if least.is_some_and(|l| s.diameter >= l)
                || hole.zip(area).is_some_and(|(hole, all)| hole >= all)
            {
                out.say_with("socket.diameter", &["length", "width", "diameter"], NOT);
            }
        }
        self.check_steel(out);
        out.base.clear();
    }
}

impl Footing {
    /// Its base in `out` is `footing` or `slab`.
    fn check(&self, out: &mut Problems) {
        for (what, v) in [
            ("length", self.length),
            ("width", self.width),
            ("pad_height", self.pad_height),
            ("depth", self.depth),
        ] {
            out.positive(what, what, v.si());
        }
        above(out, self.above_ground);
        match (self.chimney_width, self.chimney_diameter) {
            (Some(s), None) | (None, Some(s)) => {
                let at = if self.chimney_width.is_some() {
                    "chimney_width"
                } else {
                    "chimney_diameter"
                };
                out.positive(at, "the chimney's width", s.si());
                if s > self.length || s > self.width {
                    out.say_with(
                        at,
                        &["length", "width"],
                        "the chimney is wider than its pad",
                    );
                }
            }
            _ => out.say("", "a chimney takes chimney_width or chimney_diameter"),
        }
        if self.pad_height > self.depth {
            out.say_with(
                "pad_height",
                &["depth"],
                "the pad is higher than it lies deep",
            );
        }
        let base = out.base.clone();
        if let Some(fill) = &self.fill {
            out.base = format!("{base}.fill");
            fill.check(out);
        }
        out.base.clone_from(&base);
        piles::check(&self.piles, [self.width.si(), self.length.si()], out);
        out.base = base;
        if self.pad_carries == Some(false) && self.piles.is_empty() {
            out.say(
                "pad_carries",
                "pad_carries = false: without micropiles nothing else carries the footing",
            );
        }
        self.check_steel(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: &str = r#"
        id = "b"
        [block]
        length = "2 m"
        width = "1.5 m"
        depth = "2.5 m"
        above_ground = "0.5 m"
        contact = "backfilled"
        [concrete]
        density = "2400 kg/m3"
    "#;

    const FRAMED: &str = r#"
        id = "t"
        [footing]
        length = "2 m"
        width = "2 m"
        pad_height = "0.5 m"
        chimney_width = "0.8 m"
        depth = "2.5 m"
        [frame]
        width = "0.6 m"
        height = "0.8 m"
        underside = "2.5 m"
        on_ground = false
        origin = "assumed"
        elasticity = { value = "30 GPa", origin = "test" }
        cracked_share = 0.4
        [concrete]
        density = "2400 kg/m3"
    "#;

    const POLE: &str = r#"
        id = "p"
        [embedded]
        depth = "2 m"
        diameter = "0.3 m"
        hole_diameter = "0.6 m"
        fill = "gravel"
        bending_stiffness = [{ value = "20 MN m2" }, { at = "2 m", value = "30 MN m2" }]
    "#;

    const FOOTING: &str = r#"
        id = "f"
        [footing]
        length = "3 m"
        width = "3 m"
        pad_height = "0.5 m"
        chimney_width = "0.8 m"
        depth = "2.5 m"
        above_ground = "0.3 m"
        anchorage = "stub"
        [concrete]
        density = "2400 kg/m3"
    "#;

    #[test]
    fn a_blocks_weight_and_buoyancy_by_hand() {
        let f = FoundationType::parse(BLOCK).unwrap();
        // 2 × 1.5 × 3 = 9 m³.
        assert!((f.concrete_volume(f64::INFINITY).0 - 9.0).abs() < 1e-12);
        let dry = 9.0 * 2400.0 * STANDARD_GRAVITY;
        assert!((f.weight(None).unwrap() - dry).abs() < 1e-6);
        // Water at 1 m: 1.5 m of it in the water, 4.5 m³.
        let wet = dry - 4.5 * 1000.0 * STANDARD_GRAVITY;
        assert!((f.weight(Some(1.0)).unwrap() - wet).abs() < 1e-6);
        // Water at the surface: not the part above it.
        let flooded = dry - 7.5 * 1000.0 * STANDARD_GRAVITY;
        assert!((f.weight(Some(0.0)).unwrap() - flooded).abs() < 1e-6);
    }

    #[test]
    fn a_socket_is_a_hole_in_the_block() {
        let text = BLOCK.replace(
            "above_ground = \"0.5 m\"",
            "above_ground = \"0.5 m\"\nsocket = { depth = \"1.8 m\", diameter = \"0.5 m\" }",
        );
        let f = FoundationType::parse(&text).unwrap();
        let hole = std::f64::consts::FRAC_PI_4 * 0.25 * 1.8;
        assert!((f.concrete_volume(f64::INFINITY).0 - (9.0 - hole)).abs() < 1e-12);
        let e = FoundationType::parse(&text.replace("1.8 m", "3 m")).unwrap_err();
        assert!(e.contains("does not fit"), "{e}");
    }

    #[test]
    fn a_footings_volume_by_hand() {
        let f = FoundationType::parse(FOOTING).unwrap();
        // Pad 4.5 m³, chimney 0.64 × (2.0 + 0.3) = 1.472 m³.
        assert!((f.concrete_volume(f64::INFINITY).0 - 5.972).abs() < 1e-12);
        // 1 m deep and below: the pad and 1 m of the chimney.
        assert!((f.concrete_volume(1.0).1 - 5.14).abs() < 1e-12);
        assert_eq!(f.depth(), 2.5);
    }

    #[test]
    fn a_slab_is_one_footing_with_four_chimneys_in_one() {
        let f = FoundationType::parse(&FOOTING.replace("[footing]", "[slab]")).unwrap();
        assert!(f.footing.is_none() && f.depth() == 2.5);
        let one = f.slab_as_footing().unwrap();
        one.check().unwrap();
        // The pad once, the chimney four times.
        assert!((one.concrete_volume(f64::INFINITY).0 - (4.5 + 4.0 * 1.472)).abs() < 1e-12);
        assert!(one.slab_as_footing().is_none());
    }

    #[test]
    fn a_frames_values_are_confirmed_by_their_origin() {
        let f = FoundationType::parse(FRAMED).unwrap();
        assert_eq!(
            f.to_confirm(),
            ["frame of foundation t: cracked_share (assumed, to be confirmed)"]
        );
    }

    #[test]
    fn which_feet_the_beams_tie_needs_its_version() {
        assert_eq!(FRAMED.matches("[frame]").count(), 1);
        let with = |head: &str| {
            let text = FRAMED.replace("[frame]", "[frame]\nties = \"along\"");
            FoundationType::parse(&format!("format = \"ohl-foundation\"\n{head}\n{text}"))
        };
        let f = with("version = 5").unwrap();
        let tied = f.frame.as_ref().unwrap().tied();
        assert!(tied.has(true) && !tied.has(false));
        assert_eq!(FoundationType::parse(&toml::to_string(&f).unwrap()), Ok(f));
        let e = with("version = 4").unwrap_err();
        assert!(e.contains("needs version = 5"), "{e}");
        let all = FoundationType::parse(FRAMED).unwrap();
        assert_eq!(all.frame.as_ref().unwrap().tied(), TiedFeet::All);
        assert!(!toml::to_string(&all).unwrap().contains("ties"));
    }

    #[test]
    fn a_footings_fill_has_its_own_values() {
        let text = FOOTING.replace(
            "[concrete]",
            "[footing.fill]\norigin = \"assumed\"\nweight = \"17 kN/m3\"\n\
             friction_angle = { value = \"28 deg\", origin = \"test\" }\n[concrete]",
        );
        let f = FoundationType::parse(&text).unwrap();
        let fill = f.footing.as_ref().unwrap().fill.as_ref().unwrap();
        assert_eq!(fill.weight_at(false), 17e3);
        // No saturated weight: 17 less the water's.
        assert!((fill.weight_at(true) - (17e3 - 1000.0 * STANDARD_GRAVITY)).abs() < 1.0);
        assert_eq!(
            f.to_confirm(),
            ["fill of foundation f: weight (assumed, to be confirmed)"]
        );
        let again = FoundationType::parse(&toml::to_string(&f).unwrap()).unwrap();
        assert_eq!(again, f);
        for (from, to) in [("17 kN", "-1 kN"), ("28 deg", "95 deg")] {
            let e = FoundationType::parse(&text.replace(from, to)).unwrap_err();
            assert!(e.contains("the fill's"), "{e}");
        }
    }

    #[test]
    fn a_pole_in_the_ground_has_no_concrete_and_a_missing_density_is_said() {
        let e = FoundationType::parse(POLE).unwrap();
        assert_eq!(e.weight(Some(0.0)), Ok(0.0));
        let b = FoundationType::parse(&BLOCK.replace("density = \"2400 kg/m3\"", "")).unwrap();
        let m = b.weight(None).unwrap_err().to_string();
        assert_eq!(m, "foundation b: no density of its concrete given");
    }

    #[test]
    fn what_cannot_be_built_is_refused() {
        for (text, from, to, says) in [
            (POLE, "0.6 m", "0.2 m", "narrower than the pole"),
            (POLE, "at = \"2 m\"", "at = \"-1 m\"", "go down"),
            (POLE, "30 MN m2", "0 MN m2", "bending_stiffness is not"),
            (POLE, "30 MN m2", "30 MN m", "kN m2 or MN m2"),
            (BLOCK, "width = \"1.5 m\"", "", "length and width"),
            (BLOCK, "2.5 m", "-1 m", "above 0"),
            (BLOCK, "above_ground", "over_ground", "unknown field"),
            (FOOTING, "0.8 m", "3.5 m", "wider than its pad"),
            (FOOTING, "\"0.5 m\"", "\"2.6 m\"", "higher than"),
            (FOOTING, "chimney_width = \"0.8 m\"", "", "chimney_width or"),
            (FRAMED, "\"0.6 m\"", "\"2.1 m\"", "wider than the pads"),
            (
                FRAMED,
                "underside = \"2.5",
                "underside = \"2.6",
                "deeper than",
            ),
            (
                FRAMED,
                "underside = \"2.5",
                "underside = \"0.7",
                "above the",
            ),
            (FRAMED, "= 0.4", "= 0", "cracked_share from"),
            (FRAMED, "30 GPa", "0 GPa", "elasticity is not"),
            (FRAMED, "[footing]", "[slab]", "needs a [footing]"),
            (
                BLOCK,
                "[concrete]",
                "[embedded]\ndepth = \"2 m\"\n[concrete]",
                "exactly one",
            ),
        ] {
            assert!(text.contains(from));
            let e = FoundationType::parse(&text.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains(says), "{from} → {to}: {e}");
        }
        for text in [POLE, BLOCK, FOOTING, FRAMED] {
            let f = FoundationType::parse(text).unwrap();
            let again = FoundationType::parse(&toml::to_string(&f).unwrap()).unwrap();
            assert_eq!(again, f);
        }
    }
}
