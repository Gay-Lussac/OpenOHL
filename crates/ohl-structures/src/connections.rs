// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The connections of a tower's members at its joints (structure file
//! version 9, 2026-11-02; [Joint details of towers], stage 1): one
//! `[[connection]]` per member end that says more than the member's own
//! design data, and the `[[plate]]`s (gusset plates) members bolt onto.
//!
//! ```toml
//! [[connection]]
//! member = "D12"          # the member …
//! joint = "N7"            # … at its end at this joint
//! kind = "bolted"         # bolted (default), welded, pinned, fixed
//! onto = "L3"             # a member meeting at the joint, or a plate
//! leg = "long"            # the angle's leg bolted: long, short, both, none
//! bolts = { count = 2, diameter = "16 mm", hole = "17.5 mm", grade = "8.8" }
//! # or a bolt of a library: bolts = { count = 2, bolt = "M16-8.8" }
//! gauge_lines = 1        # 1 to 3
//! gauges = ["30 mm"]      # from the heel along the bolted leg, per line
//! pitch = "50 mm"
//! end_distance = "30 mm"
//! edge_distance = "25 mm"
//! # rolled_edge = false  # the leg's toe flame-cut or sheared (none: an angle's own leg
//! #   rolled, a plate's edge sheared, 2026-11-26)
//! # bolt_points = [["30 mm", "30 mm"], ["80 mm", "30 mm"]]  # instead of
//! #   the layout: along the member from the joint, across from the heel
//! # leg = "both" lays the layout on both legs, the bolts shared (the leg
//! #   on what it bolts onto first); other_leg_points (2026-11-05) gives
//! #   the other leg's bolts by hand, as bolt_points (theirs: the leg on
//! #   what it bolts onto)
//! # other_onto = "P2"   # with leg = "both" (2026-11-08): the plate the other
//! #   leg bolts onto, when not the same as onto — a second plate at 90°,
//! #   or a plate welded to the first (none: both legs onto `onto`)
//! # eccentric = true / restrained = false   # given instead of worked out
//! # cut = "40 mm"   # where the steel stops from the work point (below 0,
//! #                 # version 32: past it, the end lapped onto what it bolts onto; none:
//! #   worked out so it fits); the axis still runs to the work point
//! # shift = "15 mm"  # the end moved sideways to fit (none: 0); its force
//! #   then passes beside the work point: an eccentricity, analysed
//! # face = "outside"  # where on what it bolts onto (2026-11-05): outside
//! #   (default), inside (the inside face of its leg), nested (an angle
//! #   heel into heel inside the other: a lap joint, one shear plane)
//! # shares_bolt = "D7"  # version 33 (2026-11-29): its one bolt is also the
//! #   one bolt of D7's end at this joint, on the other face of the flange
//! #   both bolt onto — one bolt through the three plies (D7's end names
//! #   this member the same way)
//! # stacked_on = "D7"  # version 35 (2026-12-02): its leg lies on the leg of
//! #   D7's end at this joint, on the same face of the flange both bolt
//! #   onto, their one bolts at the same place — one bolt through the three
//! #   plies (this end's leg, D7's leg, the flange)
//!
//! [[connection]]          # one part through the joint (2026-11-05):
//! member = "L1"           #   no bolts, the two members in line, of the
//! joint = "N2"            #   same section, roll and reference
//! kind = "continuous"
//! onto = "L2"
//!
//! [[splice]]              # covers bolting members together (2026-11-05)
//! id = "S1"
//! joint = "N2"
//! members = ["L1", "L2"]
//! [[splice.cover]]        # per leg (long, short; none: the member's
//! face = "outer"          #   flat part) outer and/or inner: two on a
//! leg = "long"            #   leg, two shear planes
//! thickness = "8 mm"
//! # material = "S355"; outline = [...] as a plate's
//!
//! [[plate]]
//! id = "G1"
//! joint = "N7"
//! thickness = "10 mm"
//! material = "S355"       # optional
//! # outline = [["0 m", "0 m", "10 m"], …]   # local axes; none: around
//! #   the bolts of the connections onto it
//!
//! [[plate]]
//! id = "G2"
//! joint = "N7"
//! thickness = "10 mm"
//! welded_to = ["G1"]      # welded to these plates of the same joint: one
//! #   welded plate (an assembly) reaching every member bolted there
//!
//! [[plate.weld]]          # a weld of this plate to another (2026-11-04,
//! to = "G1"               #   still version 9): welds it to G1 as welded_to
//! size = "6 mm"           #   does; the fillet's throat a (SIA 263 6.3.2.6)
//! length = "220 mm"       # none: the seam's length from the geometry
//! kind = "fillet"         # fillet (default) or full_penetration
//! sides = 2               # fillets: 1 (one side) or 2 (both sides of the
//! #   plate; 2026-11-25, version 28); none: not known — the check takes
//! #   the worse of one and two
//!
//! [plate.leg_bolts]       # the plate's own bolts onto the joint's leg
//! member = "L3"           #   (2026-11-19, version 20): a member of the
//! leg = "long"            #   leg at the joint (running on through it:
//! bolts = { count = 2, diameter = "16 mm", grade = "8.8" }   # either
//! bolt_points = [["-40 mm", "35 mm"], ["40 mm", "35 mm"]]    # piece)
//! #   On a built-up member of angles the plate names (`on`): through the
//! #   flange of the angle the plate lies on, across it from that angle's
//! #   heel, no `leg` (2026-12-03, no format change).
//! # angle = 2            # (2026-12-05, version 36) on a built-up member:
//! #   the angle the bolts pass through, by its place among the section's
//! #   angles from 1, with `leg` that angle's flange (none: the angle the
//! #   plate's first member faces, as before)
//!
//! [plate.also_bolts]      # its own bolts onto a second member (2026-11-24,
//! member = "H2"           #   version 26): a level plate lying on the level
//! leg = "short"           #   legs of two horizontals meeting at the joint,
//! bolts = { count = 2, diameter = "16 mm", grade = "8.8" }   # held by both
//! bolt_points = [["60 mm", "35 mm"], ["110 mm", "35 mm"]]    # (as leg_bolts)
//!
//! [[plate]]
//! id = "G3"
//! joint = "N7"
//! thickness = "8 mm"
//! on = "D4"               # the member whose flange it lies on (2026-11-20,
//! #   version 23; none: the joint's leg)
//! outline = [["0 m", "0 m", "10 m"], …]   # its flat in its members' plane
//!
//! [[plate]]               # the second plate of a member end lying
//! id = "G4"               #   between two plates (2026-11-27, version 31,
//! joint = "N7"            #   the automatic joint layout's L33): on the
//! thickness = "8 mm"      #   other face of D12's bolted leg, D12's bolts
//! outline = [["0 m", "0 m", "10 m"], …]   # through G1, D12 and it
//!
//! [plate.paired]
//! plate = "G1"            # the first plate (D12's `onto`)
//! member = "D12"          # the end lying between the two
//! packing = "6 mm"        # between the plates where they hold each other
//! #   (none: the end's leg thickness)
//! bolts = { count = 2, diameter = "16 mm", grade = "8.8" }   # its own bolts
//! bolt_points = [["90 mm", "35 mm"], ["140 mm", "35 mm"]]   # through it,
//! #   the packing and G1: along the member from the joint's work point and
//! #   across its leg from the heel, nearer the joint than the end's steel
//!
//! [plate.bend]            # bent from another plate of the joint
//! to = "G1"               #   (2026-11-19, version 22): G1 and G3 are the
//! angle = "90 deg"        #   two flats of one bent plate; the angle it
//! inner_radius = "16 mm"  #   turns through, its inside bend radius and
//! line = [["0 m", "0 m", "10 m"], ["0.1 m", "0 m", "10 m"]]   # the bend
//! #   line (where the two flats' middle planes meet, local axes)
//! ```
//!
//! A plate's **own bolts onto the leg** (`[plate.leg_bolts]`, 2026-11-19,
//! [`PlateLegBolts`]) hold it where the leg has no bolts of its own onto
//! it — a leg running on through the joint (`kind = "continuous"`): each
//! bolt along the member from the joint's work point (negative: past the
//! joint, on the piece running on) and across its flange from the heel.
//!
//! A plate's **own bolts onto a second member** (`[plate.also_bolts]`,
//! 2026-11-24, the automatic joint layout's L20, [`TypePlate::also_bolts`])
//! hold it on that member too: a level plate lying on the level legs of two
//! horizontals meeting at the joint (its `leg_bolts` onto the one it is
//! `on`, these onto the other), carrying plan and hip ends that lie on
//! neither member's own flange. Given as `[plate.leg_bolts]` (the member,
//! its leg, the bolts, each along that member from the joint's work point
//! and across its flange from the heel); the joints' own checks take both
//! as the plate's holding bolts.
//!
//! A **bent plate** (`[plate.bend]`, 2026-11-19, the automatic joint
//! layout's step J2b, [`TypeBend`]) is one plate folded along a line: its
//! two flats are two plates of the joint, the second naming the first with
//! the bend's angle, inside radius and line. The two are one part (its
//! weight from the developed area; never welded, never one assembly of
//! welded plates): each flat is checked as a flat plate with the members
//! bolted onto it ([`StructureType::bent_pairs`]).
//!
//! A **second plate** (`[plate.paired]`, 2026-11-27, the automatic joint
//! layout's L33, [`PlatePaired`]) lies on the other face of a member end's
//! bolted leg, the end between it and the first plate (the end's `onto`),
//! the end's bolts through both: two shear planes — but only where the
//! second plate is held to the first by its own bolts through a packing
//! (as thick as the end's leg) nearer the joint than the end's steel; a
//! second plate without them carries no force of its own (one plane,
//! said).
//!
//! A **welded plate** is several plates welded together so that every
//! member bolting onto the joint reaches one of them (decided 2026-11-04).
//! The relation is given on either plate (`welded_to`) and read both ways;
//! the plates joined by it, directly or through others, are one assembly
//! ([`StructureType::welded_assemblies`]). Files of 2026-11-03 gave a
//! plate `kind = "welded"` (then: welded onto the joint's leg): still
//! read, the joint's plates of that kind taken as one welded assembly
//! (one alone: a plate), said by [`StructureType::connection_notes`].
//!
//! A **crossing bolt** (`[[crossing]]`, 2026-12-10, structure file
//! version 39, the automatic joint layout's L34 question 77,
//! [`TypeCrossing`]) joins two members' runs where they cross, each
//! running on through the joint as one part (`kind = "continuous"`):
//! one bolt through the two legs whose faces face each other, a
//! packing between them where they do not touch.
//!
//! ```toml
//! [[crossing]]
//! joint = "N9"
//! members = ["X1", "X2"]  # one piece of each run (meeting at the joint)
//! bolts = { count = 1, diameter = "16 mm", grade = "8.8" }
//! packing = "4 mm"        # none: the legs touch
//! ```
//!
//! What a connection does not give is taken from the member's
//! `[member.design]` (the same at both ends) by the structure
//! application, which shows each value as given, worked out or assumed.
//! The ASCE 10-97 check reads them (stage 4.1 and 4.2 of the roadmap,
//! 2026-11-02; `ohl_structures_fe::member_ends`): each end's eccentricity
//! and restraint, its bolts (a library bolt's strengths) for the bolt
//! shear, bearing and net section at that end. A member without
//! connections computes as before.
//!
//! References are not refused when they lead nowhere (a member removed
//! by a generator's rebuild, a joint deleted): [`StructureType::connection_notes`]
//! says which connections and plates are left over, and they are kept.
//!
//! [Joint details of towers]: https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/joint-details.md

use ohl_core::units::{Angle, Length};
use serde::Deserialize;

use crate::structures::StructureType;

/// The most gauge lines a connection may have (bolt rows along the leg;
/// three on wide legs, decided 2026-11-03).
pub const MAX_GAUGE_LINES: u32 = 3;

/// The file version that brings connections and plates.
pub const CONNECTIONS_VERSION: u32 = 9;

/// How a member end is held at its joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    /// Bolted (onto a member or a plate).
    #[default]
    Bolted,
    /// Welded.
    Welded,
    /// A pin: free to turn.
    Pinned,
    /// Held against turning (a rigid joint).
    Fixed,
    /// One part through the joint (2026-11-05): the member runs on into
    /// `onto` (in line, the same section, roll and reference); no bolts.
    Continuous,
}

impl ConnectionKind {
    /// Every kind, in the order offered.
    pub const ALL: [ConnectionKind; 5] = [
        ConnectionKind::Bolted,
        ConnectionKind::Welded,
        ConnectionKind::Pinned,
        ConnectionKind::Fixed,
        ConnectionKind::Continuous,
    ];

    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bolted => "bolted",
            Self::Welded => "welded",
            Self::Pinned => "pinned",
            Self::Fixed => "fixed",
            Self::Continuous => "continuous",
        }
    }
}

/// The leg of an angle a member end is bolted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoltedLeg {
    /// Both legs (the whole section takes the force).
    Both,
    /// The long leg.
    Long,
    /// The short leg.
    Short,
    /// No leg bolted.
    None,
}

impl BoltedLeg {
    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Long => "long",
            Self::Short => "short",
            Self::None => "none",
        }
    }
}

/// Where a member end sits on the member it bolts onto (2026-11-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    /// On the outside face of its leg (the default, as before).
    #[default]
    Outside,
    /// On the inside face of its leg.
    Inside,
    /// An angle heel into heel inside the other (a lap joint): bolted by
    /// one leg or both, one shear plane.
    Nested,
}

impl Face {
    /// Every face, in the order offered.
    pub const ALL: [Face; 3] = [Face::Outside, Face::Inside, Face::Nested];

    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Outside => "outside",
            Self::Inside => "inside",
            Self::Nested => "nested",
        }
    }
}

/// The side of a member's leg a splice's cover lies on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverFace {
    /// On the outer face (an angle's heel side).
    Outer,
    /// On the inner face.
    Inner,
}

impl CoverFace {
    /// Both, in the order offered.
    pub const ALL: [CoverFace; 2] = [CoverFace::Outer, CoverFace::Inner];

    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Outer => "outer",
            Self::Inner => "inner",
        }
    }
}

/// The leg of an angle a splice's cover lies on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverLeg {
    /// The long leg.
    Long,
    /// The short leg.
    Short,
}

impl CoverLeg {
    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Long => "long",
            Self::Short => "short",
        }
    }
}

/// A cover of a splice (`[[splice.cover]]`): a flat plate on one face of
/// the members' leg.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeCover {
    /// Outer or inner.
    pub face: CoverFace,
    /// The angle's leg (none: the member's flat part, or a section that is
    /// no angle).
    #[serde(default)]
    pub leg: Option<CoverLeg>,
    /// Thickness.
    pub thickness: Length,
    /// Material (none: not given).
    #[serde(default)]
    pub material: Option<String>,
    /// Its outline in local axes (none: around the bolts onto it).
    #[serde(default)]
    pub outline: Vec<[Length; 3]>,
}

/// Covers bolting members together at a joint (`[[splice]]`,
/// 2026-11-05, still structure file version 9): each member end bolts
/// onto it (`onto` its id) with its own bolts; the bolts pass through
/// the member's leg and the covers on that leg, one shear plane per
/// cover.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeSplice {
    /// Id, unique among the splices, plates and members.
    pub id: String,
    /// The joint it is at.
    pub joint: String,
    /// The members it joins (meeting at the joint).
    #[serde(default)]
    pub members: Vec<String>,
    /// Its covers.
    #[serde(default, rename = "cover")]
    pub covers: Vec<TypeCover>,
}

impl TypeSplice {
    /// The covers on `leg` (an angle's; none: a member's flat part):
    /// those given for that leg and those given for no leg.
    pub fn covers_on(&self, leg: Option<CoverLeg>) -> Vec<&TypeCover> {
        self.covers
            .iter()
            .filter(|c| c.leg.is_none() || c.leg == leg)
            .collect()
    }

    /// The shear planes of a bolt through `leg` and its covers: one per
    /// cover (at least one).
    pub fn shear_planes(&self, leg: Option<CoverLeg>) -> u32 {
        (self.covers_on(leg).len() as u32).max(1)
    }
}

/// A bolt where two members' runs cross at a joint (`[[crossing]]`,
/// 2026-12-10, structure file version 39, [`CROSSING_VERSION`]; the
/// automatic joint layout's L34, decided 2026-12-10 with question 77):
/// each of the two members runs on through the joint as one part
/// (`kind = "continuous"` with its other piece there); the bolts pass
/// through the two legs whose faces face each other, and through the
/// packing between them where they do not touch. Which legs is worked out
/// (the faces facing each other); the bolt lies where the two legs'
/// first gauge lines cross.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeCrossing {
    /// The joint it is at.
    pub joint: String,
    /// The two members crossing: one piece of each run, both meeting at
    /// the joint.
    pub members: Vec<String>,
    /// The bolts (one, of the members' design data, as the automatic
    /// layout gives it).
    pub bolts: ConnectionBolts,
    /// The packing between the two legs, its thickness (none: the legs
    /// touch).
    #[serde(default)]
    pub packing: Option<Length>,
}

/// The structure file version of a crossing bolt (`[[crossing]]`,
/// 2026-12-10, the automatic joint layout's L34 question 77): a file is
/// written at 39 only when it has one.
pub const CROSSING_VERSION: u32 = 39;

/// The most two members may turn from in line and still be one
/// continuous part, degrees (decided 2026-11-05).
pub const CONTINUOUS_ANGLE_DEG: f64 = 1.0;

/// The bolts of a member end: a bolt of a library (`bolt`) and what is
/// typed here (overriding the library's).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionBolts {
    /// How many.
    pub count: u32,
    /// A bolt of the bolt libraries, by id ([`crate::bolts`]).
    #[serde(default)]
    pub bolt: Option<String>,
    /// Diameter (none: the library bolt's; one of them needed).
    #[serde(default)]
    pub diameter: Option<Length>,
    /// Hole diameter (none: not given).
    #[serde(default)]
    pub hole: Option<Length>,
    /// Grade, as the standard names it (`"8.8"`, `"A394 type 0"`…).
    #[serde(default)]
    pub grade: Option<String>,
    /// Shear planes per bolt (none: not given).
    #[serde(default)]
    pub shear_planes: Option<u32>,
    /// The threads in the shear plane (none: not given).
    #[serde(default)]
    pub threads_in_shear: Option<bool>,
}

/// A member end at a joint (`[[connection]]`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeConnection {
    /// The member.
    pub member: String,
    /// The joint at one of its ends.
    pub joint: String,
    /// How it is held (none: bolted).
    #[serde(default)]
    pub kind: Option<ConnectionKind>,
    /// What it bolts onto: a member meeting at the joint or a plate.
    #[serde(default)]
    pub onto: Option<String>,
    /// The angle's leg it bolts by.
    #[serde(default)]
    pub leg: Option<BoltedLeg>,
    /// Its bolts.
    #[serde(default)]
    pub bolts: Option<ConnectionBolts>,
    /// Gauge lines: 1 to [`MAX_GAUGE_LINES`].
    #[serde(default)]
    pub gauge_lines: Option<u32>,
    /// The gauge of each line, from the heel along the bolted leg.
    #[serde(default)]
    pub gauges: Vec<Length>,
    /// Between bolts along a gauge line.
    #[serde(default)]
    pub pitch: Option<Length>,
    /// From the member's end to the first bolt.
    #[serde(default)]
    pub end_distance: Option<Length>,
    /// From the bolts to the edge of the leg.
    #[serde(default)]
    pub edge_distance: Option<Length>,
    /// The leg's edge is rolled (true) or sheared / flame-cut (false); none:
    /// a member's own leg of a rolled angle profile rolled, any other part
    /// (a plate) sheared, the larger minimum edge distance (the
    /// decision of 2026-11-25; sheared for every part from 2026-11-03 until
    /// then; `ohl_structures_fe::bolt_rules::sheared_edge`).
    #[serde(default)]
    pub rolled_edge: Option<bool>,
    /// Each bolt where it is, instead of the layout: along the member from
    /// the joint, across the bolted leg from the heel.
    #[serde(default)]
    pub bolt_points: Vec<[Length; 2]>,
    /// With `leg = "both"`: the bolts on the other leg where they are, as
    /// `bolt_points` (along the member from the joint, across that leg
    /// from the heel); `bolt_points` are then those on the leg lying on
    /// what it bolts onto (2026-11-05: bolts on both sides of the
    /// corner).
    #[serde(default)]
    pub other_leg_points: Vec<[Length; 2]>,
    /// With `leg = "both"`: the plate the other leg bolts onto when not
    /// `onto` (2026-11-08: a member bolted onto two plates at 90°, apart
    /// or welded to each other); none: both legs onto `onto`.
    #[serde(default)]
    pub other_onto: Option<String>,
    /// Eccentric, given (none: worked out from the leg bolted).
    #[serde(default)]
    pub eccentric: Option<bool>,
    /// Held against turning, given (none: worked out from the bolts).
    #[serde(default)]
    pub restrained: Option<bool>,
    /// The eccentricity, given (none: from the gauge and the section).
    #[serde(default)]
    pub eccentricity: Option<Length>,
    /// Where the member's steel stops, from the joint's work point along
    /// the member (none: worked out so it fits — before the outstanding
    /// leg of what it bolts onto). The member's axis still runs to the
    /// work point: the forces meet there (decided 2026-11-02).
    #[serde(default)]
    pub cut: Option<Length>,
    /// A sideways shift of the member's end, so it fits (on a gusset plate,
    /// beside another member): across the member, towards what it bolts
    /// onto (the onto member's direction from the joint, else the joint's
    /// leg, less its part along the member: [`shift_direction`]), m;
    /// negative the other way. None: 0 — the axis runs to the work point.
    /// Its force then passes beside the work point: an eccentricity the
    /// analysis takes into account (decided 2026-11-02).
    #[serde(default)]
    pub shift: Option<Length>,
    /// Where it sits on what it bolts onto (2026-11-05; none: outside).
    #[serde(default)]
    pub face: Option<Face>,
    /// Its one bolt is shared (2026-11-29, structure file version 33,
    /// [`SHARED_BOLT_VERSION`]; the automatic joint layout's L34, the
    /// decision 2 of 2026-11-28: "one bolt through two redundants and
    /// the host"): the member named has an end at this joint on the other
    /// face of the flange both bolt onto, its one bolt at the same place —
    /// **one bolt through the three plies** (this end's leg, the flange,
    /// the other end's leg). That end names this member the same way. Each
    /// end keeps its own layout, its own force and its one shear plane (its
    /// face of the flange); the bolt is drawn and counted once, its grip
    /// through all three. None: its bolts are its own.
    #[serde(default)]
    pub shares_bolt: Option<String>,
    /// Its leg lies on another end's leg (2026-12-02, structure file
    /// version 35, [`STACKED_ON_VERSION`]; the automatic joint layout's
    /// L34, decision 25 of 2026-11-29: two light ends stacked on one face,
    /// a detailing practice's option): the member named has an end at this
    /// joint on the same face of the flange both bolt onto, flat on the
    /// flange; this end lies on that end's leg, their one bolts at the
    /// same place — **one bolt through the three plies** (this end's leg,
    /// the other end's leg, the flange). This end keeps its own layout
    /// and its one shear plane (between the two legs) under its own force;
    /// the plane next to the flange carries both ends' forces, taken as
    /// the sum of their sizes. The bolt is drawn and counted once (by this
    /// end, its head on it), its grip through all three. None: it lies on
    /// what it bolts onto.
    #[serde(default)]
    pub stacked_on: Option<String>,
}

/// The direction a member end's `shift` is measured in: across the
/// member (`along`, unit, from the joint), towards `towards` (unit, from
/// the joint: the direction of what it bolts onto), its part along the
/// member removed. None: they run in line.
pub fn shift_direction(along: [f64; 3], towards: [f64; 3]) -> Option<[f64; 3]> {
    let d = along[0] * towards[0] + along[1] * towards[1] + along[2] * towards[2];
    let u = [
        towards[0] - d * along[0],
        towards[1] - d * along[1],
        towards[2] - d * along[2],
    ];
    let l = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    (l > 1e-6).then(|| [u[0] / l, u[1] / l, u[2] / l])
}

/// How a gusset plate was held on the joint's leg (2026-11-03), still read:
/// since 2026-11-04 the joint's plates of kind `welded` are read as one
/// welded assembly ([`TypePlate::welded_to`]) and the kind is no longer
/// written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlateKind {
    /// Bolted onto the leg.
    #[default]
    Bolted,
    /// Welded onto the leg.
    Welded,
}

impl PlateKind {
    /// Every kind, in the order offered.
    pub const ALL: [PlateKind; 2] = [PlateKind::Bolted, PlateKind::Welded];

    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bolted => "bolted",
            Self::Welded => "welded",
        }
    }
}

/// How two plates are welded (`[[plate.weld]] kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeldKind {
    /// A fillet weld (the default): its size is the throat a.
    #[default]
    Fillet,
    /// A full penetration butt weld: as strong as the weaker plate (SIA
    /// 263 6.3.3.4), not checked.
    FullPenetration,
}

impl WeldKind {
    /// Every kind, in the order offered.
    pub const ALL: [WeldKind; 2] = [WeldKind::Fillet, WeldKind::FullPenetration];

    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fillet => "fillet",
            Self::FullPenetration => "full_penetration",
        }
    }

    /// In words, for the tables.
    pub fn words(self) -> &'static str {
        match self {
            Self::Fillet => "fillet",
            Self::FullPenetration => "full penetration",
        }
    }
}

/// A weld of a plate to another plate of its joint (`[[plate.weld]]`,
/// 2026-11-04, still structure file version 9): it welds the two as
/// `welded_to` does, with its size and length. A pair welded by
/// `welded_to` alone has no size: not checked (said).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeWeld {
    /// The other plate.
    pub to: String,
    /// The fillet's throat a (SIA 263 6.3.2.6, Figure 34: the height of
    /// the triangle inscribed in the weld's section); none: not given,
    /// the weld not checked.
    #[serde(default)]
    pub size: Option<Length>,
    /// Its length (the whole length welded, both sides together when
    /// welded on both; none: the seam's length where the two plates meet,
    /// worked out from the geometry, one side).
    #[serde(default)]
    pub length: Option<Length>,
    /// Fillet (none) or full penetration.
    #[serde(default)]
    pub kind: Option<WeldKind>,
    /// How many fillets (2026-11-25, structure file version 28, roadmap
    /// O44 J7b, the decision of 2026-11-19): 1, one fillet on one
    /// side of the plate; 2, a fillet on each side. None: not known — the
    /// weld check takes the worse of one fillet and two (on the safe side:
    /// a file of before reads as it did, never with a higher capacity).
    /// With 2 a given `length` is both fillets together, each half of it;
    /// none given, each fillet the seam's length.
    #[serde(default)]
    pub sides: Option<u32>,
}

impl TypeWeld {
    /// Its kind (fillet when not given).
    pub fn kind(&self) -> WeldKind {
        self.kind.unwrap_or_default()
    }
}

/// The structure file version of a weld's sides (`[[plate.weld]] sides`,
/// 2026-11-25, roadmap O44 J7b): a file is written at 28 only when a weld
/// gives them.
pub const WELD_SIDES_VERSION: u32 = 28;

/// The structure file version of a plate's own bolts onto the joint's
/// leg (`[plate.leg_bolts]`, 2026-11-19): a file is written at 20 only
/// when a plate gives them.
pub const PLATE_LEG_BOLTS_VERSION: u32 = 20;

/// A plate's own bolts onto the joint's leg (`[plate.leg_bolts]`,
/// 2026-11-19, structure file version 20; the decision of
/// 2026-11-19): how the plate is held where the leg has no bolts of its
/// own onto it — a leg running on through the joint
/// (`kind = "continuous"`) has none at that end. The joints' own checks
/// take them as the plate's holding bolts and the leg's bearing under
/// them.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlateLegBolts {
    /// The member of the joint's leg the plate bolts onto: one meeting at
    /// the joint (the leg running on through it: either piece).
    pub member: String,
    /// The angle's leg (flange) the plate lies on (none: the one whose
    /// face is the plate's, worked out). `both` and `none` are not taken.
    #[serde(default)]
    pub leg: Option<BoltedLeg>,
    /// On a built-up member of angles: the angle the bolts pass through,
    /// by its place among the section's angles (`[[section.part]]`), from
    /// 1 — with [`Self::leg`], that angle's flange (2026-12-05, structure
    /// file version 36, [`PLATE_LEG_BOLTS_ANGLE_VERSION`]; the automatic
    /// joint layout's L34, decided 2026-12-04 with question 50 (a): a bent
    /// plate round an angle of a built-up member, whose flat on that
    /// angle's other leg carries no member to say which angle it is).
    /// None: the angle the plate's first member faces, as before.
    #[serde(default)]
    pub angle: Option<u32>,
    /// The bolts (their `count` is how many `bolt_points` give).
    pub bolts: ConnectionBolts,
    /// Each bolt where it is: along the member from the joint's work point
    /// (negative: past the joint, on the piece running on through it) and
    /// across its flange from the heel.
    pub bolt_points: Vec<[Length; 2]>,
}

/// The structure file version of a bent plate (`[plate.bend]`,
/// 2026-11-19, the automatic joint layout's J2b): a file is written at 22
/// only when a plate gives one (21 is the bolt grade's).
pub const PLATE_BEND_VERSION: u32 = 22;

/// The structure file version of the member a plate lies on (`on`,
/// 2026-11-20, the automatic joint layout's L2): a file is written at 23
/// only when a plate names one.
pub const PLATE_ON_VERSION: u32 = 23;

/// The structure file version of the member whose end bolts hold a plate
/// (a plate's `held_by`, 2026-11-22, the automatic joint layout's L14): a
/// file is written at 24 only when a plate names one.
pub const PLATE_HELD_BY_VERSION: u32 = 24;

/// The structure file version of a plate lying between the angles of the
/// built-up member it is on (a plate's `between`, 2026-11-22, the
/// automatic joint layout's L15): a file is written at 25 only when a plate
/// says so.
pub const PLATE_BETWEEN_VERSION: u32 = 25;

/// The structure file version of a plate's own bolts onto a second member
/// (`[plate.also_bolts]`, 2026-11-24, the automatic joint layout's L20: a
/// level plate across two horizontals): a file is written at 26 only when
/// a plate gives them.
pub const PLATE_ALSO_BOLTS_VERSION: u32 = 26;

/// The structure file version of a second plate on the other face of a
/// member end's bolted leg (`[plate.paired]`, 2026-11-27, the automatic
/// joint layout's L33): a file is written at 31 only when a plate gives
/// one.
pub const PLATE_PAIRED_VERSION: u32 = 31;

/// The structure file version of a member end's `cut` **below 0**
/// (2026-11-28, the automatic joint layout's L34, lap first): the end's
/// steel runs past the work point by that much along the member — a light
/// bracing or redundant member lapped onto the flange of the member it
/// bolts onto (to its heel or root fillet), its bolts on that flange.
/// Before, a cut below 0 was refused. The member's axis still runs to the
/// work point (the analysis is unchanged by it).
pub const CUT_BELOW_ZERO_VERSION: u32 = 32;

/// The structure file version of a member end's `shares_bolt`
/// (2026-11-29, the automatic joint layout's L34: one bolt through two
/// light ends on the two faces of the flange they bolt onto,
/// [`TypeConnection::shares_bolt`]). A file is written at 33 only when an
/// end gives one; an older program refuses such a file (rather than draw
/// and count two bolts in one hole).
pub const SHARED_BOLT_VERSION: u32 = 33;

/// The structure file version of a member end's `stacked_on` (2026-12-02,
/// the automatic joint layout's L34, decision 25: two light ends stacked
/// on one face of the flange they bolt onto, one bolt through both legs
/// and the flange, [`TypeConnection::stacked_on`]). A file is written at
/// 35 only when an end gives one; an older program refuses such a file
/// (rather than draw the two ends in the same place with two bolts in one
/// hole).
pub const STACKED_ON_VERSION: u32 = 35;

/// The structure file version of the angle of a built-up member a plate's
/// own bolts pass through (`[plate.leg_bolts]` `angle`, 2026-12-05, the
/// automatic joint layout's L34, question 50 (a): a bent plate round an
/// angle of a built-up member, [`PlateLegBolts::angle`]). A file is
/// written at 36 only when a plate's bolts name one; an older program
/// refuses such a file (rather than draw the bolts through another angle).
pub const PLATE_LEG_BOLTS_ANGLE_VERSION: u32 = 36;

/// The second plate of a member end lying between two plates
/// (`[plate.paired]`, 2026-11-27, structure file version 31, the
/// automatic joint layout's L33; the decision of that day: "if you
/// have two plates, one on each side it's two sided"): this plate lies on
/// the other face of `member`'s bolted leg at the joint, the end between it
/// and `plate` (the end's `onto`), the end's bolts through all three. It
/// is held by its own bolts through a packing into `plate`, nearer the
/// joint than the end's steel: only then does it carry a share of the
/// end's force (the end's bolts in two shear planes); without them, one
/// plane (said).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatePaired {
    /// The first plate: the end's `onto`, a plate of the same joint.
    pub plate: String,
    /// The member whose end lies between the two plates.
    pub member: String,
    /// The packing between the two plates where they hold each other (none:
    /// the end's leg thickness).
    #[serde(default)]
    pub packing: Option<Length>,
    /// Its own bolts through it, the packing and the first plate (none: not
    /// held — one shear plane at the end).
    #[serde(default)]
    pub bolts: Option<ConnectionBolts>,
    /// Each of those bolts where it is: along the member from the joint's
    /// work point and across its bolted leg from the heel (nearer the joint
    /// than the end's steel).
    #[serde(default)]
    pub bolt_points: Vec<[Length; 2]>,
}

impl PlatePaired {
    /// It is held by bolts of its own into the first plate.
    pub fn held(&self) -> bool {
        self.bolts.as_ref().is_some_and(|b| b.count > 0)
    }
}

/// A plate bent from another plate of its joint (`[plate.bend]`,
/// 2026-11-19, structure file version 22): the two are the two flats of
/// one bent plate, folded along `line`. Read as one part (its weight from
/// the developed area); each flat checked as a flat plate with the members
/// bolted onto it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeBend {
    /// The other flat (a plate of the same joint).
    pub to: String,
    /// The angle the plate turns through at the bend (0 < angle < 180°;
    /// 0 would be flat).
    pub angle: Angle,
    /// The inside bend radius.
    pub inner_radius: Length,
    /// The bend line: two points where the two flats' middle planes meet,
    /// local axes (none: worked out from the two outlines).
    #[serde(default)]
    pub line: Vec<[Length; 3]>,
}

/// A gusset plate at a joint (`[[plate]]`); a joint may have several.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypePlate {
    /// Id, unique among the plates and not a member's.
    pub id: String,
    /// The joint it is at.
    pub joint: String,
    /// Thickness.
    pub thickness: Length,
    /// Material (none: not given).
    #[serde(default)]
    pub material: Option<String>,
    /// Its outline in local axes (none: around the bolts onto it).
    #[serde(default)]
    pub outline: Vec<[Length; 3]>,
    /// The member whose flange it lies on (2026-11-20, version 23, the
    /// automatic joint layout's L2: a plate on a bracing member's flange at
    /// a joint whose leg is another member); none: the joint's leg, worked
    /// out as before.
    #[serde(default)]
    pub on: Option<String>,
    /// Bolted or welded onto the joint's leg (2026-11-03; none: bolted).
    /// Read only: `welded` plates of a joint form one welded assembly
    /// (2026-11-04, [`StructureType::welded_assemblies`]).
    #[serde(default)]
    pub kind: Option<PlateKind>,
    /// The plates of the same joint it is welded to (2026-11-04, still
    /// structure file version 9: one welded plate made of several, so that
    /// every member bolted at the joint reaches one); given on either
    /// plate, read both ways.
    #[serde(default)]
    pub welded_to: Vec<String>,
    /// Its welds to other plates of the joint with their size and length
    /// (`[[plate.weld]]`, 2026-11-04, still version 9); each welds the two
    /// as `welded_to` does.
    #[serde(default, rename = "weld")]
    pub welds: Vec<TypeWeld>,
    /// Its own bolts onto the joint's leg (`[plate.leg_bolts]`, 2026-11-19,
    /// version 20; none: held only by the bolts of the leg's member ends
    /// onto it, as before).
    #[serde(default)]
    pub leg_bolts: Option<PlateLegBolts>,
    /// Bent from another plate of the joint: the two are one bent plate
    /// (`[plate.bend]`, 2026-11-19, version 22; none: a flat plate).
    #[serde(default)]
    pub bend: Option<TypeBend>,
    /// The member whose own end bolts onto it hold it (2026-11-22, version
    /// 24, the automatic joint layout's L14: where nothing runs through the
    /// joint, the base member's end bolted onto the gusset that lies on its
    /// flange, its bolts the gusset's holding bolts); none: held as before
    /// (the joint's leg, or `leg_bolts`).
    #[serde(default)]
    pub held_by: Option<String>,
    /// It lies between the angles of the built-up member it is `on`
    /// (2026-11-22, version 25, the automatic joint layout's L15): in the
    /// gap between two of its angles, as thick as that gap — its own bolts
    /// onto that member (`leg_bolts`) pass through the plate and the angle
    /// on each of its faces where one lies there. False: on the angle of
    /// that member facing its members, as before.
    #[serde(default)]
    pub between: bool,
    /// Its own bolts onto a second member of the joint
    /// (`[plate.also_bolts]`, 2026-11-24, version 26, the automatic joint
    /// layout's L20: a level plate lying on the level legs of two
    /// horizontals, held by both — `leg_bolts` onto the one it is `on`,
    /// these onto the other); none: held as before.
    #[serde(default)]
    pub also_bolts: Option<PlateLegBolts>,
    /// The second plate of a member end lying between two plates
    /// (`[plate.paired]`, 2026-11-27, version 31, the automatic joint
    /// layout's L33): which end, the first plate, its packing and its own
    /// bolts into the first plate; none: a plate as before.
    #[serde(default)]
    pub paired: Option<PlatePaired>,
}

impl TypePlate {
    /// How it is held (bolted when not given).
    pub fn kind(&self) -> PlateKind {
        self.kind.unwrap_or_default()
    }

    /// The plates it names as welded to it: `welded_to` and its welds'
    /// `to`, each once.
    pub fn welded_ids(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for x in self
            .welded_to
            .iter()
            .chain(self.welds.iter().map(|w| &w.to))
        {
            if !out.contains(&x.as_str()) {
                out.push(x.as_str());
            }
        }
        out
    }
}

impl TypeConnection {
    /// How it is held (bolted when not given).
    pub fn kind(&self) -> ConnectionKind {
        self.kind.unwrap_or_default()
    }

    /// Where it sits (outside when not given).
    pub fn face(&self) -> Face {
        self.face.unwrap_or_default()
    }
}

impl StructureType {
    /// Why `member` cannot run on through `joint` into `onto` as one part
    /// (none: it can): both meet there, in line within
    /// [`CONTINUOUS_ANGLE_DEG`], of the same section, roll and reference.
    pub fn continuous_problem(&self, member: &str, onto: &str, joint: &str) -> Option<String> {
        continuous_problem_in(&Scan(self), member, onto, joint)
    }

    /// The member `member` runs on into through `joint` as one part
    /// (`kind = "continuous"` given on either end, the other end not
    /// saying otherwise, and [`Self::continuous_problem`] none).
    pub fn continuous_with(&self, member: &str, joint: &str) -> Option<&str> {
        continuous_with_in(&Scan(self), member, joint)
    }

    /// An index of the structure's connections, members and joints by
    /// their names (O44 L35, 2026-12-06): [`ConnectionIndex::connection`],
    /// [`ConnectionIndex::continuous_with`] and
    /// [`ConnectionIndex::continuous_problem`] answer as this structure's
    /// own methods do, each without going through every connection. It
    /// borrows the structure, so the structure cannot change while it is
    /// kept: build it for a pass that reads many ends, drop it before an
    /// edit.
    pub fn connection_index(&self) -> ConnectionIndex<'_> {
        ConnectionIndex::new(self)
    }
}

/// How the connection rules find what they read: by going through the
/// structure's lists ([`Scan`]) or by its index ([`ConnectionIndex`]). Each
/// answer is the first in the file's order, as `Iterator::find` gives it.
trait Lookup<'a> {
    /// The connection of `member` at `joint`.
    fn connection(&self, member: &str, joint: &str) -> Option<&'a TypeConnection>;
    /// The first connection at `joint` running on into `member`
    /// (`kind = "continuous"`, `onto = member`).
    fn continuous_into(&self, joint: &str, member: &str) -> Option<&'a TypeConnection>;
    /// The first member `id` with an end at `joint`.
    fn member_at(&self, id: &str, joint: &str) -> Option<&'a crate::structures::TypeMember>;
    /// The first joint `id`.
    fn node(&self, id: &str) -> Option<&'a crate::structures::TypeNode>;
}

/// The lookups by going through the structure's lists.
struct Scan<'a>(&'a StructureType);

impl<'a> Lookup<'a> for Scan<'a> {
    fn connection(&self, member: &str, joint: &str) -> Option<&'a TypeConnection> {
        self.0
            .connections
            .iter()
            .find(|c| c.member == member && c.joint == joint)
    }
    fn continuous_into(&self, joint: &str, member: &str) -> Option<&'a TypeConnection> {
        self.0.connections.iter().find(|c| {
            c.joint == joint
                && c.kind() == ConnectionKind::Continuous
                && c.onto.as_deref() == Some(member)
        })
    }
    fn member_at(&self, id: &str, joint: &str) -> Option<&'a crate::structures::TypeMember> {
        self.0
            .members
            .iter()
            .find(|m| m.id == id && m.nodes.iter().any(|n| n == joint))
    }
    fn node(&self, id: &str) -> Option<&'a crate::structures::TypeNode> {
        self.0.nodes.iter().find(|n| n.id == id)
    }
}

/// The structure's connections, members and joints by their names, built
/// once ([`StructureType::connection_index`]); its answers are those of the
/// structure's own methods (the first in the file's order), each found
/// without going through the lists.
pub struct ConnectionIndex<'a> {
    t: &'a StructureType,
    /// (member, joint) → the connections of that end in the file's order.
    ends: std::collections::HashMap<(&'a str, &'a str), Vec<usize>>,
    /// (joint, member) → the first connection at the joint running on
    /// into the member.
    into: std::collections::HashMap<(&'a str, &'a str), usize>,
    /// A member's name → its members in the file's order.
    members: std::collections::HashMap<&'a str, Vec<usize>>,
    /// A joint's name → the first joint of that name.
    nodes: std::collections::HashMap<&'a str, usize>,
    /// A plate's name → the first plate of that name.
    plates: std::collections::HashMap<&'a str, usize>,
    /// The plates as (name, joint).
    plates_at: std::collections::HashSet<(&'a str, &'a str)>,
    /// (name, joint) → the first splice of that name at the joint.
    splices: std::collections::HashMap<(&'a str, &'a str), usize>,
}

impl<'a> ConnectionIndex<'a> {
    fn new(t: &'a StructureType) -> Self {
        let mut ends = std::collections::HashMap::with_capacity(t.connections.len());
        let mut into = std::collections::HashMap::new();
        for (i, c) in t.connections.iter().enumerate() {
            ends.entry((c.member.as_str(), c.joint.as_str()))
                .or_insert_with(Vec::new)
                .push(i);
            if c.kind() == ConnectionKind::Continuous
                && let Some(o) = c.onto.as_deref()
            {
                into.entry((c.joint.as_str(), o)).or_insert(i);
            }
        }
        let mut members: std::collections::HashMap<&str, Vec<usize>> =
            std::collections::HashMap::with_capacity(t.members.len());
        for (i, m) in t.members.iter().enumerate() {
            members.entry(m.id.as_str()).or_default().push(i);
        }
        let mut nodes = std::collections::HashMap::with_capacity(t.nodes.len());
        for (i, n) in t.nodes.iter().enumerate() {
            nodes.entry(n.id.as_str()).or_insert(i);
        }
        let mut plates = std::collections::HashMap::with_capacity(t.plates.len());
        let mut plates_at = std::collections::HashSet::with_capacity(t.plates.len());
        for (i, p) in t.plates.iter().enumerate() {
            plates.entry(p.id.as_str()).or_insert(i);
            plates_at.insert((p.id.as_str(), p.joint.as_str()));
        }
        let mut splices = std::collections::HashMap::with_capacity(t.splices.len());
        for (i, x) in t.splices.iter().enumerate() {
            splices
                .entry((x.id.as_str(), x.joint.as_str()))
                .or_insert(i);
        }
        Self {
            t,
            ends,
            into,
            members,
            nodes,
            plates,
            plates_at,
            splices,
        }
    }

    /// The connections of `member` at `joint`, in the file's order.
    fn ends_of(&self, member: &str, joint: &str) -> Vec<&'a TypeConnection> {
        self.ends.get(&(member, joint)).map_or_else(Vec::new, |v| {
            v.iter().map(|&i| &self.t.connections[i]).collect()
        })
    }

    /// The first member `id`.
    fn member(&self, id: &str) -> Option<&'a crate::structures::TypeMember> {
        self.members.get(id).map(|v| &self.t.members[v[0]])
    }

    /// A member `id` ends at `joint`.
    fn meets(&self, id: &str, joint: &str) -> bool {
        self.member_at(id, joint).is_some()
    }

    /// A plate `id` at `joint`.
    fn plate_at(&self, id: &str, joint: &str) -> bool {
        self.plates_at.contains(&(id, joint))
    }

    /// As [`StructureType::connection`].
    pub fn connection(&self, member: &str, joint: &str) -> Option<&'a TypeConnection> {
        Lookup::connection(self, member, joint)
    }

    /// As [`StructureType::continuous_with`].
    pub fn continuous_with(&self, member: &str, joint: &str) -> Option<&'a str> {
        continuous_with_in(self, member, joint)
    }

    /// As [`StructureType::continuous_problem`].
    pub fn continuous_problem(&self, member: &str, onto: &str, joint: &str) -> Option<String> {
        continuous_problem_in(self, member, onto, joint)
    }
}

impl<'a> Lookup<'a> for ConnectionIndex<'a> {
    fn connection(&self, member: &str, joint: &str) -> Option<&'a TypeConnection> {
        let i = *self.ends.get(&(member, joint))?.first()?;
        Some(&self.t.connections[i])
    }
    fn continuous_into(&self, joint: &str, member: &str) -> Option<&'a TypeConnection> {
        self.into
            .get(&(joint, member))
            .map(|&i| &self.t.connections[i])
    }
    fn member_at(&self, id: &str, joint: &str) -> Option<&'a crate::structures::TypeMember> {
        self.members.get(id)?.iter().find_map(|&i| {
            let m = &self.t.members[i];
            m.nodes.iter().any(|n| n == joint).then_some(m)
        })
    }
    fn node(&self, id: &str) -> Option<&'a crate::structures::TypeNode> {
        self.nodes.get(id).map(|&i| &self.t.nodes[i])
    }
}

/// [`StructureType::continuous_problem`] by the lookups `l`.
fn continuous_problem_in<'a>(
    l: &impl Lookup<'a>,
    member: &str,
    onto: &str,
    joint: &str,
) -> Option<String> {
    if member == onto {
        return Some("it cannot run on into itself".into());
    }
    let (Some(a), Some(b)) = (l.member_at(member, joint), l.member_at(onto, joint)) else {
        return Some(format!("{member} and {onto} do not both meet at {joint}"));
    };
    let at = |id: &str| l.node(id).map(|n| n.point.map(|v| v.si()));
    let away = |m: &crate::structures::TypeMember| {
        let far = if m.nodes[0] == joint {
            &m.nodes[1]
        } else {
            &m.nodes[0]
        };
        let (p, q) = (at(joint)?, at(far)?);
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        (l > 1e-9).then(|| d.map(|v| v / l))
    };
    let (Some(u), Some(v)) = (away(a), away(b)) else {
        return Some("a joint without a position".into());
    };
    // In line: they leave the joint in opposite directions.
    let cos = -(u[0] * v[0] + u[1] * v[1] + u[2] * v[2]);
    let angle = cos.clamp(-1.0, 1.0).acos().to_degrees();
    if angle > CONTINUOUS_ANGLE_DEG {
        return Some(format!(
            "{member} and {onto} turn {angle:.1}° at {joint} (at most {CONTINUOUS_ANGLE_DEG}°)"
        ));
    }
    if a.section.is_none() || a.section != b.section {
        return Some(format!("{member} and {onto} are not of the same section"));
    }
    if a.roll != b.roll || a.reference != b.reference || a.orientation != b.orientation {
        return Some(format!(
            "{member} and {onto} are not turned alike (roll, reference)"
        ));
    }
    None
}

/// [`StructureType::continuous_with`] by the lookups `l`.
fn continuous_with_in<'a>(l: &impl Lookup<'a>, member: &str, joint: &str) -> Option<&'a str> {
    let onto = match l.connection(member, joint) {
        Some(c) if c.kind() == ConnectionKind::Continuous => c.onto.as_deref()?,
        Some(c) if c.kind.is_some() => return None,
        _ => l
            .continuous_into(joint, member)
            .map(|c| c.member.as_str())?,
    };
    // The other end not saying otherwise.
    if let Some(o) = l.connection(onto, joint) {
        let agrees = o.kind.is_none()
            || (o.kind() == ConnectionKind::Continuous && o.onto.as_deref() == Some(member));
        if !agrees {
            return None;
        }
    }
    continuous_problem_in(l, member, onto, joint)
        .is_none()
        .then_some(onto)
}

impl StructureType {
    /// The ends of checked members without a joint detail, as (member,
    /// joint), in the members' order (decided 2026-11-11: none, on a full
    /// design, is level 4, [`crate::Detail::Joints`]). An end has its
    /// joint detail when the file gives a `[[connection]]` for it
    /// ([`Self::connection`]: bolted onto a leg, a plate or a splice), or
    /// when it runs on through the joint as one part with a member whose
    /// end there says so ([`Self::continuous_with`]) — the two ways an end
    /// gets its design data in the member check. A modelling member
    /// (`check = false`) and a cable need none.
    pub fn ends_without_joint_details(&self) -> Vec<(&str, &str)> {
        let mut have: std::collections::HashSet<(&str, &str)> = self
            .connections
            .iter()
            .map(|c| (c.member.as_str(), c.joint.as_str()))
            .collect();
        let ix = self.connection_index();
        for c in &self.connections {
            if c.kind() == ConnectionKind::Continuous
                && let Some(onto) = ix.continuous_with(&c.member, &c.joint)
            {
                have.insert((onto, c.joint.as_str()));
            }
        }
        let mut out = Vec::new();
        for m in &self.members {
            if m.check == Some(false) || m.kind.as_deref() == Some("cable") {
                continue;
            }
            for j in &m.nodes {
                if !have.contains(&(m.id.as_str(), j.as_str())) {
                    out.push((m.id.as_str(), j.as_str()));
                }
            }
        }
        out
    }

    /// Where a run's self-weight comes from once every joint is defined
    /// (`self_weight_from`, default the envelope; 2026-11-19).
    pub fn self_weight_from(&self) -> crate::structures::SelfWeightFrom {
        self.self_weight_from.unwrap_or_default()
    }

    /// Whether the calculation takes the joint details: asked for
    /// (`joint_details = true`) on a level 4 structure. Asked for below
    /// level 4 it is not applied ([`Self::joint_details_not_applied`]).
    pub fn joint_details_taken(&self) -> bool {
        self.joint_details == Some(true) && self.detail() == crate::Detail::Joints
    }

    /// Why `joint_details = true` is not applied (none: it is applied, or
    /// not asked for): the structure is not level 4.
    pub fn joint_details_not_applied(&self) -> Option<String> {
        if self.joint_details != Some(true) || self.detail() == crate::Detail::Joints {
            return None;
        }
        Some(if let Some(why) = self.level_note() {
            // Provisional bolts (decided 2026-11-18): level 3 until none is.
            format!(
                "joint details asked for (joint_details = true) but not taken: {why}; members \
                 checked in the simple form"
            )
        } else if self.model.is_some() || self.pole.is_some() {
            "joint details asked for (joint_details = true) but not taken: a pole or a \
             separate model has no level 4; members checked in the simple form"
                .to_owned()
        } else if self.detail() < crate::Detail::Design {
            "joint details asked for (joint_details = true) but not taken: the structure is \
             not a full design; members checked in the simple form"
                .to_owned()
        } else {
            format!(
                "joint details asked for (joint_details = true) but not taken: {} member \
                 end(s) without a joint detail (level 3, not 4); members checked in the simple \
                 form",
                self.ends_without_joint_details().len()
            )
        })
    }

    /// The splice `id` at `joint`, if the file gives one.
    pub fn splice(&self, id: &str, joint: &str) -> Option<&TypeSplice> {
        self.splices.iter().find(|s| s.id == id && s.joint == joint)
    }

    /// The connection of `member` at `joint`, if the file gives one.
    pub fn connection(&self, member: &str, joint: &str) -> Option<&TypeConnection> {
        Scan(self).connection(member, joint)
    }

    /// The weld between plates `a` and `b` given with its data
    /// (`[[plate.weld]]` on either), if any.
    pub fn weld_between(&self, a: &str, b: &str) -> Option<&TypeWeld> {
        self.plates.iter().find_map(|p| {
            let other = if p.id == a {
                b
            } else if p.id == b {
                a
            } else {
                return None;
            };
            p.welds.iter().find(|w| w.to == other)
        })
    }

    /// The bent plates at `joint` (2026-11-19): each plate bent from
    /// another of the joint (`[plate.bend]`) with that other — (the flat
    /// naming the bend, the flat it is bent from) — in the file's order;
    /// a bend naming no plate of the joint, itself, or an angle outside
    /// 0–180° left out (said by [`StructureType::connection_notes`]).
    pub fn bent_pairs(&self, joint: &str) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for p in self.plates.iter().filter(|p| p.joint == joint) {
            let Some(b) = &p.bend else { continue };
            let ok = self
                .plates
                .iter()
                .any(|q| q.id == b.to && q.joint == joint && q.id != p.id);
            let deg = b.angle.si().to_degrees();
            if ok && deg > 0.0 && deg < 180.0 && !out.iter().any(|(x, y)| x == &b.to && y == &p.id)
            {
                out.push((p.id.clone(), b.to.clone()));
            }
        }
        out
    }

    /// The welded assemblies at `joint`: the plates joined by `welded_to`
    /// (either way, directly or through others; only plates of that joint),
    /// and the joint's plates of the 2026-11-03 `kind = "welded"` together;
    /// each in the file's order, a plate welded to none alone. Every plate
    /// of the joint is in exactly one.
    pub fn welded_assemblies(&self, joint: &str) -> Vec<Vec<String>> {
        let here: Vec<&TypePlate> = self.plates.iter().filter(|p| p.joint == joint).collect();
        let n = here.len();
        let mut root: Vec<usize> = (0..n).collect();
        fn find(root: &mut [usize], i: usize) -> usize {
            let mut i = i;
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        let join = |root: &mut Vec<usize>, a: usize, b: usize| {
            let (ra, rb) = (find(root, a), find(root, b));
            if ra != rb {
                root[ra.max(rb)] = ra.min(rb);
            }
        };
        let welded: Vec<usize> = (0..n)
            .filter(|&i| here[i].kind() == PlateKind::Welded)
            .collect();
        for w in welded.windows(2) {
            join(&mut root, w[0], w[1]);
        }
        for (i, p) in here.iter().enumerate() {
            for o in p.welded_ids() {
                if let Some(k) = here.iter().position(|q| q.id == o) {
                    join(&mut root, i, k);
                }
            }
        }
        let mut out: Vec<(usize, Vec<String>)> = Vec::new();
        for (i, p) in here.iter().enumerate() {
            let r = find(&mut root, i);
            match out.iter_mut().find(|x| x.0 == r) {
                Some(x) => x.1.push(p.id.clone()),
                None => out.push((r, vec![p.id.clone()])),
            }
        }
        out.into_iter().map(|x| x.1).collect()
    }

    /// The connections and plates whose references lead nowhere (kept,
    /// not used): one line each.
    pub fn connection_notes(&self) -> Vec<String> {
        // (O44 L35) Every lookup by the index: the same answers as going
        // through the lists, the first in the file's order.
        let ix = self.connection_index();
        let mut out = Vec::new();
        for c in &self.connections {
            let at = format!("connection of {} at {}", c.member, c.joint);
            match ix.member(&c.member) {
                None => out.push(format!("{at}: no member {} (kept, not used)", c.member)),
                Some(m) if !m.nodes.contains(&c.joint) => out.push(format!(
                    "{at}: the member does not end at joint {} (kept, not used)",
                    c.joint
                )),
                Some(_) => {}
            }
            if let Some(o) = &c.onto {
                let member = ix.meets(o, &c.joint);
                let plate = ix.plate_at(o, &c.joint);
                let splice = ix
                    .splices
                    .get(&(o.as_str(), c.joint.as_str()))
                    .map(|&i| &self.splices[i]);
                if !member && !plate && splice.is_none() {
                    out.push(format!(
                        "{at}: onto {o}: no member meeting at the joint, plate or splice there"
                    ));
                }
                if let Some(s) = splice
                    && !s.members.contains(&c.member)
                {
                    out.push(format!("{at}: onto splice {o}, which does not join it"));
                }
                if c.kind() == ConnectionKind::Continuous && plate | splice.is_some() {
                    out.push(format!(
                        "{at}: continuous onto {o}, a plate or splice: computed as bolted onto it"
                    ));
                }
            }
            if c.kind() == ConnectionKind::Continuous {
                match &c.onto {
                    None => out.push(format!(
                        "{at}: continuous into no member (onto): computed as a splice"
                    )),
                    Some(o) if ix.member(o).is_some() => {
                        if let Some(why) = ix.continuous_problem(&c.member, o, &c.joint) {
                            out.push(format!("{at}: not one part ({why}): computed as a splice"));
                        } else if ix.continuous_with(&c.member, &c.joint).is_none() {
                            out.push(format!(
                                "{at}: the connection of {o} there says otherwise: computed as a \
                                 splice"
                            ));
                        }
                    }
                    Some(_) => {}
                }
                if c.bolts.is_some() {
                    out.push(format!("{at}: continuous: its bolts not used"));
                }
            }
            if let Some(o) = &c.other_onto {
                if c.leg != Some(BoltedLeg::Both) {
                    out.push(format!(
                        "{at}: other_onto without leg = \"both\" (kept, not used)"
                    ));
                } else if !ix.plate_at(o, &c.joint) {
                    out.push(format!(
                        "{at}: other_onto {o}: no plate there (a plate only; kept, not used)"
                    ));
                } else if c.onto.as_ref() == Some(o) {
                    out.push(format!("{at}: other_onto {o}: the same as onto"));
                }
            }
            if !c.other_leg_points.is_empty() && c.leg != Some(BoltedLeg::Both) {
                out.push(format!(
                    "{at}: other_leg_points without leg = \"both\" (kept, not used)"
                ));
            }
        }
        for s in &self.splices {
            if ix.node(&s.joint).is_none() {
                out.push(format!(
                    "splice {}: no joint {} (kept, not used)",
                    s.id, s.joint
                ));
            }
            for m in &s.members {
                if !ix.meets(m, &s.joint) {
                    out.push(format!(
                        "splice {}: {m} does not meet at joint {} (kept, not used)",
                        s.id, s.joint
                    ));
                }
            }
            if s.covers.is_empty() {
                out.push(format!("splice {}: no covers", s.id));
            }
        }
        // (Version 39) A crossing bolt: both members meeting at its joint,
        // each running on through it, not one run.
        for c in &self.crossings {
            let at = format!("crossing at {} ({})", c.joint, c.members.join(", "));
            if ix.node(&c.joint).is_none() {
                out.push(format!("{at}: no joint {} (kept, not used)", c.joint));
                continue;
            }
            for m in &c.members {
                if !ix.meets(m, &c.joint) {
                    out.push(format!(
                        "{at}: {m} does not meet at joint {} (kept, not used)",
                        c.joint
                    ));
                } else if ix.continuous_with(m, &c.joint).is_none() {
                    out.push(format!(
                        "{at}: {m} does not run on through joint {} as one part (kept, not used)",
                        c.joint
                    ));
                }
            }
            if let [a, b] = c.members.as_slice()
                && ix.continuous_with(a, &c.joint) == Some(b.as_str())
            {
                out.push(format!("{at}: {a} and {b} are one run (kept, not used)"));
            }
        }
        for p in &self.plates {
            if ix.node(&p.joint).is_none() {
                out.push(format!(
                    "plate {}: no joint {} (kept, not used)",
                    p.id, p.joint
                ));
            }
            if let Some(m) = &p.on
                && !ix.meets(m, &p.joint)
            {
                out.push(format!(
                    "plate {}: on {m}: it does not meet at joint {} (the joint's leg taken)",
                    p.id, p.joint
                ));
            }
            if let Some(q) = &p.paired {
                let first = q.plate != p.id && ix.plate_at(&q.plate, &p.joint);
                let end = ix
                    .ends_of(&q.member, &p.joint)
                    .into_iter()
                    .find(|c| c.onto.as_deref() == Some(q.plate.as_str()));
                if !first {
                    out.push(format!(
                        "plate {}: paired with {}: no other plate there (kept, not used)",
                        p.id, q.plate
                    ));
                } else if end.is_none() {
                    out.push(format!(
                        "plate {}: paired: the end of {} at joint {} does not bolt onto {} (kept, \
                         not used)",
                        p.id, q.member, p.joint, q.plate
                    ));
                } else if end.is_some_and(|c| c.leg == Some(BoltedLeg::Both)) {
                    out.push(format!(
                        "plate {}: paired: {} is bolted by both legs (kept, not used)",
                        p.id, q.member
                    ));
                } else if !q.held() {
                    out.push(format!(
                        "plate {}: second plate of {} without bolts of its own into {}: it \
                         carries no force (one shear plane)",
                        p.id, q.member, q.plate
                    ));
                }
            }
            if p.between && p.on.is_none() {
                out.push(format!(
                    "plate {}: between, but it names no member it is on (kept, not used)",
                    p.id
                ));
            }
            if let Some(m) = &p.held_by {
                let meets = ix.meets(m, &p.joint);
                let onto = ix
                    .ends_of(m, &p.joint)
                    .into_iter()
                    .any(|c| c.onto.as_deref() == Some(p.id.as_str()));
                if !meets {
                    out.push(format!(
                        "plate {}: held_by {m}: it does not meet at joint {} (kept, not used)",
                        p.id, p.joint
                    ));
                } else if !onto {
                    out.push(format!(
                        "plate {}: held_by {m}: its end at joint {} does not bolt onto the plate \
                         (kept, not used)",
                        p.id, p.joint
                    ));
                }
            }
            if let Some(l) = &p.leg_bolts {
                if !ix.meets(&l.member, &p.joint) {
                    out.push(format!(
                        "plate {}: leg_bolts onto {}: it does not meet at joint {} (kept, not used)",
                        p.id, l.member, p.joint
                    ));
                }
                if l.bolt_points.is_empty() {
                    out.push(format!(
                        "plate {}: leg_bolts without bolt_points (kept, not used)",
                        p.id
                    ));
                } else if l.bolts.count as usize != l.bolt_points.len() {
                    out.push(format!(
                        "plate {}: leg_bolts count {} but {} bolt_points: the points taken",
                        p.id,
                        l.bolts.count,
                        l.bolt_points.len()
                    ));
                }
                if matches!(l.leg, Some(BoltedLeg::Both | BoltedLeg::None)) {
                    out.push(format!(
                        "plate {}: leg_bolts leg = \"{}\": long or short only (worked out instead)",
                        p.id,
                        l.leg.map_or("", |x| x.as_str())
                    ));
                }
                // (Version 36) The angle of a built-up member: counted
                // from 1.
                if l.angle == Some(0) {
                    out.push(format!(
                        "plate {}: leg_bolts angle = 0: the angles are counted from 1 (the angle \
                         the plate's first member faces taken instead)",
                        p.id
                    ));
                }
            }
            if let Some(l) = &p.also_bolts {
                if !ix.meets(&l.member, &p.joint) {
                    out.push(format!(
                        "plate {}: also_bolts onto {}: it does not meet at joint {} (kept, not \
                         used)",
                        p.id, l.member, p.joint
                    ));
                }
                if p.leg_bolts.as_ref().is_some_and(|x| x.member == l.member) {
                    out.push(format!(
                        "plate {}: also_bolts onto {}, the member its leg_bolts name (kept, not \
                         used)",
                        p.id, l.member
                    ));
                }
                if l.bolt_points.is_empty() {
                    out.push(format!(
                        "plate {}: also_bolts without bolt_points (kept, not used)",
                        p.id
                    ));
                } else if l.bolts.count as usize != l.bolt_points.len() {
                    out.push(format!(
                        "plate {}: also_bolts count {} but {} bolt_points: the points taken",
                        p.id,
                        l.bolts.count,
                        l.bolt_points.len()
                    ));
                }
                if matches!(l.leg, Some(BoltedLeg::Both | BoltedLeg::None)) {
                    out.push(format!(
                        "plate {}: also_bolts leg = \"{}\": long or short only (worked out \
                         instead)",
                        p.id,
                        l.leg.map_or("", |x| x.as_str())
                    ));
                }
            }
            for o in p.welded_ids() {
                if !ix.plate_at(o, &p.joint) {
                    out.push(format!(
                        "plate {}: welded to {o}: no plate of joint {} (kept, not used)",
                        p.id, p.joint
                    ));
                }
            }
            if let Some(b) = &p.bend {
                match ix.plates.get(b.to.as_str()).map(|&i| &self.plates[i]) {
                    None => out.push(format!(
                        "plate {}: bent from {}: no such plate (kept, not used)",
                        p.id, b.to
                    )),
                    Some(q) if q.joint != p.joint || q.id == p.id => out.push(format!(
                        "plate {}: bent from {}: not another plate of joint {} (kept, not used)",
                        p.id, b.to, p.joint
                    )),
                    Some(q) => {
                        if (q.thickness.si() - p.thickness.si()).abs() > 1e-6 {
                            out.push(format!(
                                "plate {}: bent from {}, but the two flats differ in thickness \
                                 (each checked as it is; one bent plate has one thickness)",
                                p.id, b.to
                            ));
                        }
                        if q.bend.as_ref().is_some_and(|c| c.to == p.id) && p.id < q.id {
                            out.push(format!(
                                "plates {} and {}: each bent from the other (one bend taken)",
                                p.id, q.id
                            ));
                        }
                    }
                }
                let deg = b.angle.si().to_degrees();
                if !(deg > 0.0 && deg < 180.0) {
                    out.push(format!(
                        "plate {}: bend angle {deg:.1}°: between 0 and 180° only (kept, not used)",
                        p.id
                    ));
                }
                if b.inner_radius.si() < 0.0 {
                    out.push(format!(
                        "plate {}: a negative inside bend radius (taken as 0)",
                        p.id
                    ));
                }
                if !b.line.is_empty() && b.line.len() != 2 {
                    out.push(format!(
                        "plate {}: the bend line takes two points ({} given; worked out from the \
                         flats instead)",
                        p.id,
                        b.line.len()
                    ));
                }
            }
            if p.kind() == PlateKind::Welded {
                let with: Vec<String> = self
                    .welded_assemblies(&p.joint)
                    .into_iter()
                    .find(|a| a.contains(&p.id))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|x| x != &p.id)
                    .collect();
                out.push(if with.is_empty() {
                    format!(
                        "plate {}: kind = \"welded\" (welded onto the leg, 2026-11-03) read as a \
                         plate; a welded plate is now several plates welded together (welded_to)",
                        p.id
                    )
                } else {
                    format!(
                        "plate {}: kind = \"welded\" (welded onto the leg, 2026-11-03) read as \
                         welded to {} (one welded plate)",
                        p.id,
                        with.join(", ")
                    )
                });
            }
        }
        out
    }

    /// The connections and plates as the file must hold them: a member end
    /// given once, plate ids unique and not a member's, sizes above 0,
    /// one or two gauge lines.
    pub(crate) fn check_connections(&self) -> Result<(), String> {
        let mut ends = std::collections::BTreeSet::new();
        for c in &self.connections {
            let at = format!("connection of {} at {}", c.member, c.joint);
            if c.member.is_empty() || c.joint.is_empty() {
                return Err("connection: member and joint needed".into());
            }
            if !ends.insert((c.member.as_str(), c.joint.as_str())) {
                return Err(format!("{at}: given twice"));
            }
            if let Some(b) = &c.bolts {
                if b.diameter.is_none() && b.bolt.is_none() {
                    return Err(format!(
                        "{at}: bolts need a bolt of a library or a diameter"
                    ));
                }
                let d = b.diameter.map_or(0.0, |d| d.si());
                if b.diameter.is_some_and(|d| d.si() <= 0.0) || b.hole.is_some_and(|h| h.si() < d) {
                    return Err(format!(
                        "{at}: a bolt diameter above 0 and a hole no smaller"
                    ));
                }
                if b.shear_planes == Some(0) {
                    return Err(format!("{at}: shear planes at least 1"));
                }
            }
            if let Some(n) = c.gauge_lines {
                if !(1..=MAX_GAUGE_LINES).contains(&n) {
                    return Err(format!("{at}: gauge_lines 1 to {MAX_GAUGE_LINES}"));
                }
                if !c.gauges.is_empty() && c.gauges.len() != n as usize {
                    return Err(format!("{at}: one gauge per gauge line"));
                }
            }
            let sizes = [c.pitch, c.end_distance, c.edge_distance, c.eccentricity];
            if sizes
                .iter()
                .flatten()
                .chain(&c.gauges)
                .any(|v| v.si() < 0.0)
                || c.shift.is_some_and(|s| !s.si().is_finite())
            {
                return Err(format!("{at}: distances not below 0"));
            }
            // (Version 32, [`CUT_BELOW_ZERO_VERSION`]) A cut may lie below
            // 0: the end's steel past the work point (lapped onto what it
            // bolts onto); it must be a number.
            if c.cut.is_some_and(|v| !v.si().is_finite()) {
                return Err(format!("{at}: cut must be a number"));
            }
            // (Version 33, [`SHARED_BOLT_VERSION`]) The bolt shared with
            // another member's end: not its own (whether that member has
            // an end at the joint, the joint details say).
            if c.shares_bolt
                .as_deref()
                .is_some_and(|o| o.is_empty() || o == c.member)
            {
                return Err(format!("{at}: shares_bolt names another member"));
            }
            // (Version 35, [`STACKED_ON_VERSION`]) The end whose leg it
            // lies on: not its own, and not also the end it shares a bolt
            // with across the flange.
            if c.stacked_on
                .as_deref()
                .is_some_and(|o| o.is_empty() || o == c.member)
            {
                return Err(format!("{at}: stacked_on names another member"));
            }
            if c.stacked_on.is_some() && c.shares_bolt.is_some() {
                return Err(format!(
                    "{at}: stacked_on and shares_bolt both given (one bolt through three \
                     plies either way: give one)"
                ));
            }
        }
        let mut plates = std::collections::BTreeSet::new();
        for p in &self.plates {
            if p.id.is_empty() || !plates.insert(p.id.as_str()) {
                return Err(format!("plate \"{}\": empty or given twice", p.id));
            }
            if self.members.iter().any(|m| m.id == p.id) {
                return Err(format!("plate {}: a member has that id", p.id));
            }
            if p.thickness.si() <= 0.0 {
                return Err(format!("plate {}: a thickness above 0", p.id));
            }
            if p.welded_ids().contains(&p.id.as_str()) {
                return Err(format!("plate {}: welded to itself", p.id));
            }
            for (k, w) in p.welds.iter().enumerate() {
                if w.size.is_some_and(|v| v.si() <= 0.0) || w.length.is_some_and(|v| v.si() <= 0.0)
                {
                    return Err(format!(
                        "plate {}: the weld to {}: a size and a length above 0",
                        p.id, w.to
                    ));
                }
                if p.welds[..k].iter().any(|x| x.to == w.to) {
                    return Err(format!("plate {}: the weld to {} given twice", p.id, w.to));
                }
                if w.sides.is_some_and(|n| n != 1 && n != 2) {
                    return Err(format!(
                        "plate {}: the weld to {}: sides 1 (one fillet) or 2 (one on each side)",
                        p.id, w.to
                    ));
                }
            }
        }
        let mut splices = std::collections::BTreeSet::new();
        for s in &self.splices {
            if s.id.is_empty() || !splices.insert(s.id.as_str()) {
                return Err(format!("splice \"{}\": empty or given twice", s.id));
            }
            if self.members.iter().any(|m| m.id == s.id) || plates.contains(s.id.as_str()) {
                return Err(format!("splice {}: a member or a plate has that id", s.id));
            }
            for (k, c) in s.covers.iter().enumerate() {
                if c.thickness.si() <= 0.0 {
                    return Err(format!("splice {}: a cover's thickness above 0", s.id));
                }
                if s.covers[..k].iter().any(|x| {
                    x.face == c.face && (x.leg == c.leg || x.leg.is_none() || c.leg.is_none())
                }) {
                    let leg = c
                        .leg
                        .map_or("one".to_owned(), |l| format!("the {}", l.as_str()));
                    return Err(format!(
                        "splice {}: two {} covers on {leg} leg",
                        s.id,
                        c.face.as_str()
                    ));
                }
            }
        }
        // (Version 39) Crossing bolts: two members, one bolt or more, a
        // packing above 0, one per pair of members at a joint.
        for (k, c) in self.crossings.iter().enumerate() {
            let at = format!("crossing at {} ({})", c.joint, c.members.join(", "));
            if c.members.len() != 2 || c.members[0] == c.members[1] {
                return Err(format!("{at}: two members, not the same"));
            }
            if c.bolts.count == 0 {
                return Err(format!("{at}: bolts' count above 0"));
            }
            if c.packing.is_some_and(|t| t.si() <= 0.0) {
                return Err(format!(
                    "{at}: the packing's thickness above 0 (none: the legs touch)"
                ));
            }
            let pair = |x: &TypeCrossing| {
                let mut m = x.members.clone();
                m.sort();
                m
            };
            if self.crossings[..k]
                .iter()
                .any(|x| x.joint == c.joint && pair(x) == pair(c))
            {
                return Err(format!("{at}: given twice"));
            }
        }
        // A weld given on both plates.
        for p in &self.plates {
            for w in &p.welds {
                if self
                    .plates
                    .iter()
                    .any(|q| q.id == w.to && q.welds.iter().any(|x| x.to == p.id))
                    && p.id < w.to
                {
                    return Err(format!(
                        "plates {} and {}: their weld given on both (give it on one)",
                        p.id, w.to
                    ));
                }
            }
        }
        Ok(())
    }
}
