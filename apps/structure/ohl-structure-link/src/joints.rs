// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A tower's joints in detail (decided 2026-11-02, stages 1 and 2 of the
//! [joint details]): at each joint, the member ends that arrive — from
//! where (direction, face, angle to the member they bolt onto) and their
//! condition (how held, onto what, the leg bolted, the bolts and their
//! layout, eccentric, restrained) — each value with where it comes from:
//!
//! - **given** at the member end (`[[connection]]`);
//! - **the member's**: its `[member.design]`, the same at both ends;
//! - **worked out** from the geometry, the bolts or the leg bolted;
//! - **assumed**: what the checks assume when nothing is given (ASCE
//!   10-97: one leg bolted, the ends eccentric), or a value for the
//!   drawing only (a pitch, an end distance);
//! - **not given**: nothing, and nothing assumed.
//!
//! Plain data for the structure application. Eccentric and restrained are
//! the check's own ([`ohl_structures_fe::member_ends`], 2026-11-02,
//! stage 4.1): what is shown is what is checked; what a member end bolts
//! onto is worked out by the same rule. A structure below level 3 (no cross-sections, no model)
//! gets the arrivals without profiles, bolts or design data.
//!
//! [joint details]: https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/joint-details.md

use std::collections::BTreeMap;

use ohl_core::geometry::cross;
use ohl_core::geometry::vec3::{add, dot, norm, scale, sub};
use ohl_sections::{SectionLibrary, Shape};
use ohl_structures::connections::{
    BoltedLeg, ConnectionKind, CoverFace, CoverLeg, Face, MAX_GAUGE_LINES, TypeConnection,
    TypeSplice,
};
use ohl_structures::{LibraryItem, StructureType};
use ohl_structures_fe::design::{ConnectedLeg, MemberClass, MemberDesign};
use ohl_structures_fe::member_ends::{self, connected_leg};
use ohl_structures_fe::model::Model;

/// Where a value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Given at the member end (`[[connection]]`).
    Given,
    /// The member's design data (`[member.design]`), both ends alike.
    Member,
    /// Worked out from the geometry, the bolts or the leg bolted.
    WorkedOut,
    /// Assumed (as the checks assume, or for the drawing only).
    Assumed,
    /// Not given, nothing assumed.
    Missing,
}

impl Source {
    /// In words, for the tables.
    pub fn words(self) -> &'static str {
        match self {
            Source::Given => "given",
            Source::Member => "the member's",
            Source::WorkedOut => "worked out",
            Source::Assumed => "assumed",
            Source::Missing => "not given",
        }
    }
}

/// A value and where it comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Valued<T> {
    /// The value (none: not given).
    pub value: Option<T>,
    /// Where it comes from.
    pub source: Source,
}

impl<T> Valued<T> {
    fn of(value: T, source: Source) -> Self {
        Self {
            value: Some(value),
            source,
        }
    }

    fn none() -> Self {
        Self {
            value: None,
            source: Source::Missing,
        }
    }

    /// Given, the member's or worked out (not assumed, not missing).
    pub fn known(&self) -> bool {
        matches!(
            self.source,
            Source::Given | Source::Member | Source::WorkedOut
        )
    }
}

/// The bolts of a member end, SI.
#[derive(Debug, Clone, PartialEq)]
pub struct BoltSet {
    /// How many.
    pub count: u32,
    /// Diameter, m.
    pub diameter: f64,
    /// Hole, m (none: not given).
    pub hole: Option<f64>,
    /// Grade (none: not given).
    pub grade: Option<String>,
    /// The bolt of a library it is (none: typed only).
    pub bolt: Option<String>,
    /// Drawn with: across the flats, the head's and the nut's heights, m
    /// (each the library bolt's when it gives them; else the
    /// [`BOLT_DRAWN`] proportions).
    pub drawn: [Option<f64>; 3],
}

/// A member's profile for the drawings: its axes and its outline.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Local axes x (first joint to second), y, z: unit vectors in the
    /// structure's axes (the member's reference and roll applied).
    pub axes: [[f64; 3]; 3],
    /// The outline in the section's plane (y, z), m, around the member's
    /// axis (the centroid).
    pub outline: Vec<[f64; 2]>,
    /// A built-up section's parts as drawn (2026-11-10): each angle or
    /// channel its own outline in the same axes, the gap between them
    /// open; empty for a section of one piece ([`Profile::pieces`]).
    pub parts: Vec<Vec<[f64; 2]>>,
    /// For an angle: the heel (y, z) and the legs' lengths along y and z
    /// and its thickness, m.
    pub angle: Option<Angle>,
    /// A built-up section's angles where they are (2026-11-11: what
    /// bolts onto it is seated on the one facing it), about the member's
    /// axis; empty for the other sections.
    pub part_angles: Vec<PartAngle>,
    /// The section's name.
    pub section: String,
    /// The section's id.
    pub section_id: String,
    /// The outline is the section's shape (false: a section of values
    /// only, drawn as a square of its area).
    pub shaped: bool,
}

impl Profile {
    /// The outlines its steel is drawn with: a built-up section's parts
    /// (two angles heel to heel, four in a cross, two back to back), else
    /// its one outline.
    pub fn pieces(&self) -> impl Iterator<Item = &[[f64; 2]]> {
        let one = self.parts.is_empty().then_some(self.outline.as_slice());
        self.parts.iter().map(Vec::as_slice).chain(one)
    }
}

/// One angle of a built-up section, about the member's axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartAngle {
    /// Its heel (y, z), m.
    pub heel: [f64; 2],
    /// Where its legs point from its heel along y and z (±1 each).
    pub towards: [f64; 2],
    /// Thickness, m.
    pub t: f64,
    /// Its root radius (the section's), m (J6, 2026-11-20).
    pub r: f64,
}

/// An angle's geometry around its centroid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Angle {
    /// The heel (y, z), m.
    pub heel: [f64; 2],
    /// The leg along y, m.
    pub b: f64,
    /// The leg along z, m.
    pub h: f64,
    /// Thickness, m.
    pub t: f64,
    /// The root radius (the fillet between the legs inside), m.
    pub r: f64,
}

/// One member end at a joint.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrival {
    /// The member.
    pub member: String,
    /// Its end at the joint: 0 its first joint, 1 its second.
    pub end: usize,
    /// The joint at its other end.
    pub other: String,
    /// From the joint along the member, unit vector.
    pub direction: [f64; 3],
    /// Its length, m.
    pub length: f64,
    /// Its class (`leg`, `bracing`, `redundant`, `crossing`; the
    /// member's design data) or its group.
    pub class: Option<String>,
    /// Its member group.
    pub group: Option<String>,
    /// The face it lies in (`x+`, `x-`, `y+`, `y-`), `plan` (level),
    /// `inside`: from its direction and where it is.
    pub face: String,
    /// The member its angle is measured against (the one it bolts onto,
    /// else the joint's leg) and the angle, degrees.
    pub angle: Option<(String, f64)>,
    /// How it is held.
    pub kind: Valued<ConnectionKind>,
    /// What it bolts onto.
    pub onto: Valued<String>,
    /// The joint's leg as worked out for it (the member it bolts onto
    /// when none is given), whatever its `onto` (L16: what a file without
    /// its `onto` would give it). None: no leg found.
    pub joint_leg: Option<String>,
    /// The angle's leg bolted.
    pub leg: Valued<BoltedLeg>,
    /// Its bolts.
    pub bolts: Valued<BoltSet>,
    /// Shear planes per bolt: given with the bolts, else worked out from
    /// the plies they pass through (a splice's covers on the leg: one per
    /// cover; lapped or nested: one; `ohl_structures_fe::member_ends::worked_planes`),
    /// else the member's; with why when worked out.
    pub planes: (Valued<u32>, Option<String>),
    /// Gauge lines.
    pub gauge_lines: Valued<u32>,
    /// The gauges, m.
    pub gauges: Valued<Vec<f64>>,
    /// Pitch, m.
    pub pitch: Valued<f64>,
    /// End distance, m.
    pub end_distance: Valued<f64>,
    /// Edge distance, m.
    pub edge_distance: Valued<f64>,
    /// Eccentric.
    pub eccentric: Valued<bool>,
    /// Held against turning.
    pub restrained: Valued<bool>,
    /// The eccentricity, m.
    pub eccentricity: Valued<f64>,
    /// Its profile (level 3).
    pub profile: Option<Profile>,
    /// The bolts where they are (structure's axes, m) and the bolts' axis
    /// (normal to the leg bolted): level 3 with bolts.
    pub bolt_points: Vec<[f64; 3]>,
    /// The bolts' axis: from the face the leg bolted lies on towards its
    /// own side (where the heads are).
    pub bolt_axis: [f64; 3],
    /// What the bolts clamp, m: the leg bolted's thickness and what it
    /// bolts onto's (a member's leg, a plate; unknown: the same again).
    pub grip: [f64; 2],
    /// The leg bolted lies along the section's y (else z): the long or
    /// short leg as given, else the one that lies flat against what it
    /// bolts onto.
    pub leg_y: bool,
    /// Where the member is drawn from its axis, m: shifted across so its
    /// leg bolted lies flat on the leg of the member it bolts onto (the
    /// model's axes meet at the joint; a real joint's legs lie back to
    /// back), and by its end's sideways `shift` (which the analysis takes
    /// as an eccentricity; the seat along the bolts is for the drawings
    /// only).
    pub offset: [f64; 3],
    /// Where its steel stops from the work point along it, m: given, else
    /// worked out so it fits (before the outstanding leg of the angle it
    /// bolts onto), else 0 (assumed). Its axis still runs to the work
    /// point (decided 2026-11-02).
    pub cut: Valued<f64>,
    /// Its end moved sideways to fit, m (given; none: 0), and the
    /// direction it is measured in ([`ohl_structures::connections::shift_direction`]).
    pub shift: (f64, Option<[f64; 3]>),
    /// Its bolts flat: along it from the joint and across its leg bolted
    /// from the heel, m (the same order as `bolt_points`).
    pub bolt_flat: Vec<[f64; 2]>,
    /// Both legs bolted (`leg = "both"`, 2026-11-05): the bolts on its
    /// other leg (the one not on what it bolts onto) where they are
    /// (structure's axes, m), through that leg along `other_axis`; none
    /// with one leg bolted. `bolt_points` and `bolt_flat` stay those of
    /// the leg bolted (the one the face view shows and edits).
    pub other_points: Vec<[f64; 3]>,
    /// The other leg's bolts flat: along it from the joint and across
    /// that leg from the heel, m (the order of `other_points`).
    pub other_flat: Vec<[f64; 2]>,
    /// The other leg's bolts' axis: normal to that leg, towards its own
    /// side (where the heads are).
    pub other_axis: [f64; 3],
    /// Both legs bolted, the other leg onto a plate of its own
    /// (`other_onto`, 2026-11-08: two plates at 90°, apart or welded);
    /// none: both legs onto `onto`.
    pub other_onto: Option<String>,
    /// What the other leg's bolts clamp, m (as `grip`): that leg's
    /// thickness and its plate's.
    pub other_grip: [f64; 2],
    /// A modelling member (`check = false`).
    pub modelling: bool,
    /// Its leg bolted against the face it bolts onto (a plate's, a leg's
    /// flange): how far off and the roll that lays it flat (none: not an
    /// angle, or nothing to lie on; decided 2026-11-04).
    pub flat: Option<crate::welds::Flat>,
    /// O44 L34 (decision 5): drawn bolted flat though its leg
    /// lies this many degrees off the face it bolts onto — pulled in by
    /// its bolts, as the automatic layout planned it (its record's
    /// `pulled_flat=` mark): its direction and its profile's axes here are
    /// those of the end lying flat (turned by that angle the shortest way
    /// about the work point), [`Arrival::flat`] is measured so. None: drawn
    /// as its member lies.
    pub pulled: Option<f64>,
    /// O44 L34 (2026-11-29, the end's `shares_bolt`): its one bolt is also
    /// the one bolt of another end of the joint, on the other face of the
    /// flange both bolt onto — one bolt through three plies
    /// ([`crate::shared_bolt`]); `grip` is then through all three. None:
    /// its bolts are its own (also where the mark does not hold: said in
    /// its notes).
    pub shares: Option<crate::shared_bolt::SharedBolt>,
    /// Where it sits on the member it bolts onto (2026-11-05): given at
    /// the end (`face`), else worked out from how it is turned (on the
    /// inside face of that leg when its outstanding leg points into the
    /// other angle, else the outside); none: onto a plate, a splice or
    /// nothing drawn.
    pub sits: Valued<Face>,
    /// The member it runs on into through the joint as one part
    /// (`kind = "continuous"`, [`StructureType::continuous_with`]): no cut,
    /// no shift, no bolts at this end.
    pub continuous: Option<String>,
    /// Bolted through the outer cover of a splice onto a member it joins
    /// (O44 J7, 2026-11-19): the splice and the leg of that member the
    /// cover lies on. The end is seated on the cover (moved out by its
    /// thickness), its bolts clamp the cover, the member's leg and the
    /// inner covers on that leg, and the cover is drawn round its bolts
    /// too and checked for its force (`through_cover`). None: lapped
    /// directly, or not onto a spliced member.
    pub through: Option<(String, CoverLeg)>,
    /// It does not fit as given (a nested angle too large, its legs not
    /// along the other's, bolts nearer an edge than the code allows on
    /// either part, its outstanding leg through the leg it bolts onto):
    /// said in the notes, drawn red.
    pub misfit: bool,
    /// Notes on it ("one end eccentric, which not said"…).
    pub notes: Vec<String>,
    /// What does not fit, each in words (also in `notes`) and in a form a
    /// fix can be found for (2026-11-08: the Problems list).
    pub problems: Vec<(Problem, String)>,
}

/// Something about a member end that does not fit, as the fixes take it
/// (OHL-Structure's Problems list tries them on a copy, decided
/// 2026-11-08: "the joint is giving a lot of errors and i would like to
/// have a tool to help resolve errors").
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// Nested in `host`, which it cannot be (no profile, not two angles,
    /// not in line).
    NotNestable {
        /// The member it is nested in.
        host: String,
    },
    /// Nested in `host`, its legs across the host's (turn it).
    NestTurned {
        /// The member it is nested in.
        host: String,
    },
    /// Nested in `host`, a leg too wide for the host's.
    NestTooWide {
        /// The member it is nested in.
        host: String,
    },
    /// Nested in `host`, an edge distance too short: the largest gauge
    /// that keeps both parts' edge distances, m.
    NestEdge {
        /// The member it is nested in.
        host: String,
        /// The largest gauge, m.
        gauge_max: f64,
    },
    /// Nested in `host`, its end distance in its own leg short by
    /// `short`, m.
    NestEnd {
        /// The member it is nested in.
        host: String,
        /// How much too short, m.
        short: f64,
    },
    /// Nested in `host`, whose cut given leaves too little end distance.
    HostCut {
        /// The member it is nested in.
        host: String,
    },
    /// Its outstanding leg would pass through the leg of `onto`.
    ThroughLeg {
        /// The member it bolts onto.
        onto: String,
    },
    /// Its leg bolted lies `off` degrees off the face it bolts onto; a
    /// turn of `turn` (radians, added to its roll) lays it flat.
    NotFlat {
        /// What it bolts onto.
        onto: String,
        /// The turn, radians.
        turn: f64,
    },
    /// Its steel or one of its bolts runs into `with` (another member, a
    /// plate, a bolt) that it does not bolt to, by `depth` m (2026-11-18,
    /// [`crate::clashes`]).
    Clash {
        /// The other part, in words.
        with: String,
        /// How deep, m.
        depth: f64,
    },
}

impl Arrival {
    /// Every bolt of this end where it is with its axis and what it
    /// clamps: those of the leg bolted, then (both legs bolted) the other
    /// leg's. (O44 L34) A bolt shared with another end of the joint
    /// ([`Arrival::shares`]) is given by the one end that draws it only —
    /// one bolt drawn, counted and tested for clashes; the other end keeps
    /// its `bolt_points` (its layout and its checks).
    pub fn bolts_with_axes(&self) -> impl Iterator<Item = ([f64; 3], [f64; 3], [f64; 2])> + '_ {
        let drawn = self.shares.as_ref().is_none_or(|s| s.draws);
        self.bolt_points
            .iter()
            .filter(move |_| drawn)
            .map(|p| (*p, self.bolt_axis, self.grip))
            .chain(
                self.other_points
                    .iter()
                    .map(|p| (*p, self.other_axis, self.other_grip)),
            )
    }

    /// Its other leg as an end of its own bolted onto `other_onto`: that
    /// leg's bolts, axis and grip as the leg bolted (none: no
    /// `other_onto`). What a plate gathers of the members on it.
    pub fn other_leg(&self) -> Option<Arrival> {
        let o = self.other_onto.clone()?;
        Some(Arrival {
            onto: Valued::of(o, Source::Given),
            bolt_points: self.other_points.clone(),
            bolt_flat: self.other_flat.clone(),
            bolt_axis: self.other_axis,
            grip: self.other_grip,
            leg_y: !self.leg_y,
            other_points: Vec::new(),
            other_flat: Vec::new(),
            other_onto: None,
            bolts: Valued {
                value: self.bolts.value.clone().map(|mut b| {
                    b.count = self.other_points.len() as u32;
                    b
                }),
                source: self.bolts.source,
            },
            ..self.clone()
        })
    }
}

/// The member ends bolted onto part `id` (a plate or splice) at a joint:
/// those whose leg bolted is on it, then the other legs of those whose
/// `other_onto` it is ([`Arrival::other_leg`]).
pub fn bolted_onto<'a>(arrivals: &'a [Arrival], id: &str) -> Vec<std::borrow::Cow<'a, Arrival>> {
    use std::borrow::Cow;
    arrivals
        .iter()
        .filter(|a| a.onto.value.as_deref() == Some(id))
        .map(Cow::Borrowed)
        .chain(
            arrivals
                .iter()
                .filter(|a| a.other_onto.as_deref() == Some(id))
                .filter_map(|a| a.other_leg().map(Cow::Owned)),
        )
        .collect()
}

/// How complete a joint's details are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completeness {
    /// Every member end's condition known (given, the member's, worked
    /// out).
    Complete,
    /// Some of it assumed.
    PartlyAssumed,
    /// No connection data at all (no connection, no member design data).
    Nothing,
}

impl Completeness {
    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Completeness::Complete => "complete",
            Completeness::PartlyAssumed => "partly assumed",
            Completeness::Nothing => "no connection data",
        }
    }
}

/// A gusset plate.
#[derive(Debug, Clone, PartialEq)]
pub struct PlateDetail {
    /// Id.
    pub id: String,
    /// Thickness, m.
    pub thickness: f64,
    /// Material.
    pub material: Option<String>,
    /// Its outline, structure's axes, m; given or around the bolts onto
    /// it (`outline_given` false).
    pub outline: Vec<[f64; 3]>,
    /// The outline given in the file.
    pub outline_given: bool,
    /// From the outline's face through its thickness (unit): away from
    /// the members bolted onto it (their bolts' heads are on their side),
    /// as the IFC export extrudes it; the close-up draws the plate as a
    /// solid from the outline this way (decided 2026-11-04: "the bolts get
    /// longer but without a plate"). None: no outline.
    pub through: Option<[f64; 3]>,
    /// The members bolted onto it.
    pub members: Vec<String>,
    /// The plates it is welded to directly (given on either plate, or both
    /// of the 2026-11-03 kind `welded`).
    pub welded_to: Vec<String>,
    /// Its welded plate: the plates welded together with it at the joint,
    /// itself among them, in the file's order (alone: itself only; decided
    /// 2026-11-04, [`ohl_structures::StructureType::welded_assemblies`]).
    pub assembly: Vec<String>,
    /// The seams where it meets the plates of its assembly listed after
    /// it (each seam once), drawn as welds.
    pub welds: Vec<crate::welds::Weld>,
    /// The joint's leg it lies on (none: no angle leg found; it then lies
    /// through the work point).
    pub leg: Option<String>,
    /// How far its edge keeps from the bolts onto it, per member end:
    /// "D1: end ≥ 31 mm, edge ≥ 28 mm (ASCE 10-97 4.5.1, 4.5.3)", or what
    /// was taken when the capacity method has no rules.
    pub edges: Vec<String>,
    /// Bolts nearer its edge than those distances (an outline given in
    /// the file; the outline worked out keeps them).
    pub notes: Vec<String>,
    /// Its own bolts onto the joint's leg (`[plate.leg_bolts]`,
    /// 2026-11-19): the leg's member end as bolted onto this plate by
    /// them — its bolts where they are, through its flange the plate lies
    /// on (`plate_leg_arrival`); none: not given, or not usable (said in
    /// `notes`).
    pub leg_bolts: Option<Box<Arrival>>,
    /// Its own bolts onto a second member (`[plate.also_bolts]`,
    /// 2026-11-24, structure file version 26, the joint layout's L20: a
    /// level plate across two horizontals): that member's end as bolted
    /// onto this plate by them, as `leg_bolts`; none: not given, or not
    /// usable (said in `notes`).
    pub also_bolts: Option<Box<Arrival>>,
    /// Bent from another plate of the joint (`[plate.bend]`, J2b,
    /// 2026-11-19): the two flats one part (its `assembly`, without a weld
    /// between them); none: a flat plate, or the flat the other is bent
    /// from.
    pub bend: Option<BendDetail>,
    /// The member whose own end bolts onto it hold it (`held_by`, 2026-11-22,
    /// structure file version 24, the joint layout's L14: where nothing
    /// runs through the joint, the base member's end bolted onto the
    /// gusset lying on its flange): its bolts on the plate are the plate's
    /// holding bolts in the joint checks; none: held as before.
    pub held_by: Option<String>,
    /// It lies between the angles of the built-up member it is on
    /// (`between`, 2026-11-22, structure file version 25, the joint
    /// layout's L15): in the gap between two of its angles, its members on
    /// its face away from the angle it lies on; its own bolts onto that
    /// member through the angle on each of its faces where one lies there.
    /// False: as before (also where the file says so but the member is no
    /// built-up member of angles with such a gap: said in `notes`).
    pub between: bool,
    /// The second plate of a member end lying between two plates (O44 L33,
    /// `[plate.paired]`, structure file version 31): its packing and its
    /// own bolts into the first plate, as drawn
    /// ([`crate::two_plates::detail_pairs`]); none: a plate as before.
    pub paired: Option<crate::two_plates::PairedDetail>,
}

impl PlateDetail {
    /// Its own bolts onto the members holding it, as those members' ends
    /// bolted onto it: `leg_bolts`, then (L20) `also_bolts`.
    pub fn holding_ends(&self) -> impl Iterator<Item = &Arrival> {
        self.leg_bolts
            .as_deref()
            .into_iter()
            .chain(self.also_bolts.as_deref())
    }
}

/// A bent plate's bend, on the flat naming it (J2b, 2026-11-19).
#[derive(Debug, Clone, PartialEq)]
pub struct BendDetail {
    /// The flat it is bent from.
    pub to: String,
    /// The angle the plate turns through, degrees.
    pub angle: f64,
    /// Its inside radius, m.
    pub inner_radius: f64,
    /// Where the two flats' middle planes meet (structure axes, m; none:
    /// not given).
    pub line: Option<[[f64; 3]; 2]>,
}

/// How far a plate's edge keeps from one bolt onto it: along the member
/// (the force's direction: the end distance) and across it (the edge
/// distance), m.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Keep {
    along: f64,
    across: f64,
}

/// A cover of a splice (2026-11-05): a flat plate on the outer or inner
/// face of the members' leg, as a plate is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverDetail {
    /// Outer or inner.
    pub face: CoverFace,
    /// The angle's leg (none: given for no leg; drawn on each member's leg
    /// bolted).
    pub leg: Option<CoverLeg>,
    /// Thickness, m.
    pub thickness: f64,
    /// Material.
    pub material: Option<String>,
    /// Its outline, structure's axes, m: given, or round the bolts of the
    /// member ends onto the splice on that leg (each kept the code's end
    /// and edge distances in the cover), over the legs' widths (an inner
    /// cover clear of the root fillet). Its face against the members'
    /// leg.
    pub outline: Vec<[f64; 3]>,
    /// The outline given in the file.
    pub outline_given: bool,
    /// From the outline through its thickness (unit): away from the
    /// members' leg. None: no outline.
    pub through: Option<[f64; 3]>,
    /// How far its edge keeps from the bolts, per member end (as a
    /// plate's).
    pub edges: Vec<String>,
    /// Bolts nearer its edge than those distances, an inner cover's bolts
    /// too near the root, nothing to draw it round.
    pub notes: Vec<String>,
}

impl CoverDetail {
    /// In words: "outer, long leg".
    pub fn words(&self) -> String {
        match self.leg {
            Some(l) => format!("{}, {} leg", self.face.as_str(), l.as_str()),
            None => self.face.as_str().to_owned(),
        }
    }
}

/// A splice at a joint (2026-11-05): covers bolting members together.
#[derive(Debug, Clone, PartialEq)]
pub struct SpliceDetail {
    /// Id.
    pub id: String,
    /// The members it joins.
    pub members: Vec<String>,
    /// The member ends bolted onto it here.
    pub bolted: Vec<String>,
    /// Its covers.
    pub covers: Vec<CoverDetail>,
    /// Notes ("no covers", members not bolted onto it).
    pub notes: Vec<String>,
}

/// A joint in detail.
#[derive(Debug, Clone, PartialEq)]
pub struct JointDetail {
    /// Id.
    pub id: String,
    /// Position, m.
    pub position: [f64; 3],
    /// The member ends arriving, in the file's member order.
    pub arrivals: Vec<Arrival>,
    /// Its plates.
    pub plates: Vec<PlateDetail>,
    /// Its splices (covers bolting members together, 2026-11-05).
    pub splices: Vec<SpliceDetail>,
    /// How complete.
    pub completeness: Completeness,
    /// Its parts in the same place (2026-11-18, [`crate::clashes`]): each
    /// pair of parts that do not bolt to each other and run into each
    /// other; empty below level 3.
    pub clashes: Vec<crate::clash::Clash>,
}

/// Every joint of a structure in detail.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JointDetails {
    /// The joints, in the file's order.
    pub joints: Vec<JointDetail>,
    /// The structure is a full design (profiles, bolts, design data);
    /// false: the arrivals only.
    pub level3: bool,
    /// What could not be used (connections leading nowhere, the model
    /// not built…).
    pub notes: Vec<String>,
}

impl JointDetails {
    /// The joint `id`.
    pub fn joint(&self, id: &str) -> Option<&JointDetail> {
        self.joints.iter().find(|j| j.id == id)
    }
}

/// Every joint of the structure file `text` in detail; the profiles from
/// `library` (the structure's cross-section library).
pub fn joint_details(
    text: &str,
    library: &SectionLibrary,
    bolts: &ohl_structures::bolts::BoltLibrary,
) -> Result<JointDetails, String> {
    joint_details_at(text, library, bolts, None)
}

/// [`joint_details`] of the joints `only` (none: every joint), the others
/// left out (the automatic layout of a few joints, 2026-11-18).
pub fn joint_details_at(
    text: &str,
    library: &SectionLibrary,
    bolts: &ohl_structures::bolts::BoltLibrary,
    only: Option<&std::collections::BTreeSet<String>>,
) -> Result<JointDetails, String> {
    joint_details_and_model(text, library, bolts, only).map(|x| x.0)
}

/// [`joint_details_at`] and the model they were worked out on (none: not
/// built), for the layout's code rules without building it again.
pub(crate) fn joint_details_and_model(
    text: &str,
    library: &SectionLibrary,
    bolts: &ohl_structures::bolts::BoltLibrary,
    only: Option<&std::collections::BTreeSet<String>>,
) -> Result<(JointDetails, Option<Model>), String> {
    // (Within a run of the layout, the same text's details are given
    // again: [`crate::memo`].)
    crate::memo::details(text, library, bolts, only, || {
        joint_details_and_model_work(text, library, bolts, only)
    })
}

/// [`joint_details_and_model`]'s work.
fn joint_details_and_model_work(
    text: &str,
    library: &SectionLibrary,
    bolts: &ohl_structures::bolts::BoltLibrary,
    only: Option<&std::collections::BTreeSet<String>>,
) -> Result<(JointDetails, Option<Model>), String> {
    // (Speed only, 2026-11-28: the file read as a structure and its model
    // built side by side — each from the text alone; a small file one after
    // the other.)
    let model_of = || Model::from_structure_type_with_joint_details(text, library, bolts, None);
    let read = || {
        StructureType::parse(std::path::Path::new("structure.ohls"), text).map_err(|e| e.message)
    };
    let (t, built) = if text.len() >= (64 << 10) && crate::memo::threads() > 1 {
        std::thread::scope(|sc| {
            let h = sc.spawn(model_of);
            let t = read();
            match h.join() {
                Ok(m) => (t, m),
                Err(e) => std::panic::resume_unwind(e),
            }
        })
    } else {
        (read(), model_of())
    };
    let t = t?;
    let mut notes = t.connection_notes();
    // The member ends the automatic layout drew with their gauge line
    // through the work point (2026-11-18, its record's `gauge` mark).
    let record = crate::layout_run::LayoutRecord::of(&t);
    // (L34, answer 5) The ends it planned bolted flat though their leg lies
    // a few degrees off (its record's `pulled_flat=` mark, with the angle):
    // drawn pulled in flat ([`pull_in`]).
    let pulled_flat: BTreeMap<(String, String), f64> = record
        .ends
        .iter()
        .filter_map(|(k, f)| {
            let deg = f
                .iter()
                .find_map(|x| x.strip_prefix(crate::layout_run::PULLED))?;
            Some((k.clone(), deg.parse().ok()?))
        })
        .collect();
    let on_gauge: std::collections::BTreeSet<(String, String)> = record
        .ends
        .into_iter()
        .filter(|(_, f)| f.contains("gauge"))
        .map(|(k, _)| k)
        .collect();
    // The plates it made in their members' own planes (2026-11-19, its
    // record's `own_plane` mark): their members seated on them.
    let own_plane: std::collections::BTreeSet<String> = record
        .made
        .iter()
        .filter(|(_, (_, f))| f.contains(crate::layout_run::OWN_PLANE))
        .map(|(id, _)| id.clone())
        .collect();
    // The plates it gave an outline stopping short of the work point (L2's
    // follow-up, 2026-11-20, its record's `short` mark): drawn round their
    // members' legs from the flange's toe over their bolts and the flange
    // under them (the run then writes that outline).
    let short_plates: std::collections::BTreeSet<String> = record
        .made
        .into_iter()
        .filter(|(_, (_, f))| f.contains(crate::layout_run::SHORT))
        .map(|(id, _)| id)
        .collect();
    // Level 3: the model (design data, sections) and the members' axes and
    // profiles as the exports take them.
    let (model, export) = match built {
        Ok(m) if !m.members.is_empty() => {
            // The members' axes and sections as the exports take them,
            // from this model (built once).
            let e = crate::export::export_of(&t, &m, library, None, &[]).ok();
            (Some(m), e)
        }
        Ok(_) => (None, None),
        Err(e) => {
            if t.members.iter().any(|m| m.section.is_some()) {
                notes.push(format!("the model is not built ({e}): the arrivals only"));
            }
            (None, None)
        }
    };
    // Each member's end conditions as the check takes them.
    let conditions: BTreeMap<&str, member_ends::EndConditions> = model
        .as_ref()
        .map(|m| {
            (0..m.members.len())
                .map(|k| (m.members[k].id.as_str(), member_ends::end_conditions(m, k)))
                .collect()
        })
        .unwrap_or_default();
    let position: BTreeMap<&str, [f64; 3]> = t
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.point.map(|v| v.si())))
        .collect();
    let designs: BTreeMap<&str, (&MemberDesign, f64, bool)> = model
        .as_ref()
        .map(|m| {
            m.members
                .iter()
                .map(|x| {
                    (
                        x.id.as_str(),
                        (&x.design, m.sections[x.section].area, x.check),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let profiles: BTreeMap<&str, Profile> = export
        .as_ref()
        .map(|e| {
            e.members
                .iter()
                .map(|m| {
                    let s = &e.sections[m.section];
                    (m.id.as_str(), profile(m.axes, s))
                })
                .collect()
        })
        .unwrap_or_default();
    // (Speed only, 2026-11-28.) The members at each joint, in the file's
    // order, each with its end there (its first end at a joint it both
    // starts and ends at) — found once, not by going through every member
    // for every joint.
    let mut members_at: std::collections::HashMap<&str, Vec<(usize, usize)>> =
        std::collections::HashMap::new();
    for (k, m) in t.members.iter().enumerate() {
        members_at
            .entry(m.nodes[0].as_str())
            .or_default()
            .push((k, 0));
        if m.nodes[1] != m.nodes[0] {
            members_at
                .entry(m.nodes[1].as_str())
                .or_default()
                .push((k, 1));
        }
    }
    // (Each joint in detail is worked out from the file alone, none from
    // another joint's: side by side on the machine's cores where there are
    // enough of them, listed in the file's order as before.)
    let asked: Vec<&ohl_structures::structures::TypeNode> = t
        .nodes
        .iter()
        .filter(|n| only.is_none_or(|o| o.contains(&n.id)))
        .collect();
    // (Speed only, O44 L35, 2026-12-06.) A member end's connection, the
    // plates at a joint and a member's place in the model found by an
    // index, not by going through the lists: the same answers, the first
    // (or all, in the file's order) as the lists give them.
    let ix = t.connection_index();
    let mut plates_at: std::collections::HashMap<
        &str,
        Vec<&ohl_structures::connections::TypePlate>,
    > = std::collections::HashMap::new();
    for p in &t.plates {
        plates_at.entry(p.joint.as_str()).or_default().push(p);
    }
    let mut model_index: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    if let Some(m) = model.as_ref() {
        for (k, x) in m.members.iter().enumerate() {
            model_index.entry(x.id.as_str()).or_insert(k);
        }
    }
    let one =
        |n: &&ohl_structures::structures::TypeNode| -> JointDetail {
            let n: &ohl_structures::structures::TypeNode = n;
            let at = position[n.id.as_str()];
            let mut arrivals = Vec::new();
            for &(k, end) in members_at.get(n.id.as_str()).map_or(&[][..], Vec::as_slice) {
                let m = &t.members[k];
                let other = &m.nodes[1 - end];
                let Some(&p) = position.get(other.as_str()) else {
                    continue;
                };
                let d = sub(p, at);
                let length = norm(d);
                if length <= 0.0 {
                    continue;
                }
                let design = designs.get(m.id.as_str());
                let class = design
                    .and_then(|(d, _, _)| d.class)
                    .map(|c| c.as_str().to_owned());
                arrivals.push(Arrival {
                    member: m.id.clone(),
                    end,
                    other: other.clone(),
                    direction: scale(d, 1.0 / length),
                    length,
                    class,
                    group: m.group.clone(),
                    face: face(at, scale(d, 1.0 / length), p),
                    angle: None,
                    kind: Valued::none(),
                    onto: Valued::none(),
                    joint_leg: None,
                    leg: Valued::none(),
                    bolts: Valued::none(),
                    planes: (Valued::none(), None),
                    gauge_lines: Valued::none(),
                    gauges: Valued::none(),
                    pitch: Valued::none(),
                    end_distance: Valued::none(),
                    edge_distance: Valued::none(),
                    eccentric: Valued::none(),
                    restrained: Valued::none(),
                    eccentricity: Valued::none(),
                    profile: profiles.get(m.id.as_str()).cloned(),
                    bolt_points: Vec::new(),
                    bolt_axis: [0.0, 0.0, 1.0],
                    grip: [0.0, 0.0],
                    leg_y: true,
                    offset: [0.0; 3],
                    cut: Valued::none(),
                    shift: (0.0, None),
                    bolt_flat: Vec::new(),
                    other_points: Vec::new(),
                    other_flat: Vec::new(),
                    other_axis: [0.0, 1.0, 0.0],
                    other_onto: None,
                    other_grip: [0.0, 0.0],
                    modelling: design.is_some_and(|(_, _, check)| !check),
                    flat: None,
                    pulled: None,
                    shares: None,
                    sits: Valued::none(),
                    continuous: ix.continuous_with(&m.id, &n.id).map(str::to_owned),
                    through: None,
                    misfit: false,
                    notes: Vec::new(),
                    problems: Vec::new(),
                });
            }
            let plates_here: Vec<&ohl_structures::connections::TypePlate> =
                plates_at.get(n.id.as_str()).cloned().unwrap_or_default();
            // (O44 L34, question 44) The members of two angles back to
            // back holding a gusset at the joint: their angles as far
            // apart as it is thick, an end bolted onto it read as one of
            // its angles astride it.
            crate::astride::as_written(&mut arrivals, &plates_here, |m| ix.connection(m, &n.id));
            let level3 = model.is_some();
            let areas: BTreeMap<String, f64> = arrivals
                .iter()
                .filter_map(|a| {
                    designs
                        .get(a.member.as_str())
                        .map(|d| (a.member.clone(), d.1))
                })
                .collect();
            let snapshot = arrivals.clone();
            let pulled_here: std::collections::BTreeSet<&str> = pulled_flat
                .keys()
                .filter(|k| k.1 == n.id)
                .map(|k| k.0.as_str())
                .collect();
            let seats = plate_seats(
                &t,
                &n.id,
                &plates_here,
                &snapshot,
                &areas,
                &own_plane,
                &pulled_here,
            );
            // The members nested in another here (a lap joint, `face =
            // "nested"`): by the member they nest in.
            let nested = nested_here(&t, &n.id, &snapshot);
            // The code's minimums of a member end's bolts in a part of
            // `thickness` and `fu` (none: the member's own leg).
            let rules_in = |a: &Arrival, part: Option<(f64, Option<f64>)>| {
                let m = model.as_ref()?;
                let idx = *model_index.get(a.member.as_str())?;
                crate::member_view::rules_in(m, idx, a.end, None, part)
            };
            // (L7, 2026-11-20) Each end seated where the member it bolts onto
            // is drawn: that member's own seat, shift and drawing offset taken
            // across the face it lies on (before, the face as if that member
            // lay on its work line — an end on a member seated on a third was
            // drawn off it by that member's seat, and what the automatic
            // layout planned onto it ran into steel or lay off its flat). The
            // ends worked out again with the members' offsets of the pass
            // before, until they no longer change (a chain of members each on
            // the next; at most [`SEAT_PASSES`]).
            let before = arrivals.clone();
            let mut drawn = snapshot.clone();
            for pass in 0..SEAT_PASSES {
                if pass > 0 {
                    arrivals = before.clone();
                }
                for a in &mut arrivals {
                    let c = ix.connection(&a.member, &n.id);
                    let design = designs.get(a.member.as_str()).map(|d| d.0);
                    let ends = conditions.get(a.member.as_str());
                    condition(
                        a,
                        c,
                        design,
                        &snapshot,
                        &areas,
                        &plates_here,
                        level3,
                        bolts,
                        ends,
                        &seats,
                        &t.default_bolt_minimums.unwrap_or_default(),
                    );
                    if let Some(deg) = pulled_flat.get(&(a.member.clone(), n.id.clone())) {
                        pull_in(a, &snapshot, &seats, *deg);
                    }
                    if level3 {
                        let host =
                            a.onto.value.as_ref().is_some_and(|o| {
                                nested.get(&a.member).is_some_and(|v| v.contains(o))
                            });
                        let gauge = on_gauge.contains(&(a.member.clone(), n.id.clone()));
                        place_bolts(a, at, c, &drawn, &seats, host, gauge);
                        a.grip = grip(a, &snapshot, &plates_here, &t.splices, &n.id);
                        // O44 J7: onto a spliced member's leg where the splice's
                        // outer cover lies: seated on the cover, its bolts through
                        // it, the member's leg and the inner covers.
                        if let Some(c) = through_cover(a, &snapshot, &t.splices, &n.id) {
                            let lift = scale(a.bolt_axis, c.outer);
                            a.offset = add(a.offset, lift);
                            for q in a.bolt_points.iter_mut().chain(a.other_points.iter_mut()) {
                                *q = add(*q, lift);
                            }
                            a.grip = [a.grip[0], c.outer + c.leg_t + c.inner];
                            a.through = Some((c.splice, c.leg));
                        }
                        // O44 L34 (decision 25): stacked on another end's
                        // leg on the same face — seated on that leg, its
                        // bolt through it and the flange.
                        if let Some(lift) = c.and_then(|c| c.stacked_on.as_deref()).and_then(|o| {
                            let low = ix.connection(o, &n.id).and_then(|x| x.onto.as_deref());
                            crate::shared_bolt::stack_lift(a, o, &snapshot, low)
                        }) {
                            let up = scale(a.bolt_axis, lift);
                            a.offset = add(a.offset, up);
                            for q in a.bolt_points.iter_mut().chain(a.other_points.iter_mut()) {
                                *q = add(*q, up);
                            }
                            a.grip = [a.grip[0], lift + a.grip[1]];
                        }
                        a.other_grip = match a
                            .other_onto
                            .as_ref()
                            .and_then(|o| plates_here.iter().find(|p| &p.id == o))
                        {
                            Some(p) => [a.grip[0], p.thickness.si()],
                            None => a.grip,
                        };
                        a.flat = flat_of(a, &snapshot, &seats);
                        if let Some(f) = a.flat
                            && f.off > FLAT_OFF
                            && let Some(o) = a.onto.value.as_ref()
                            && a.continuous.is_none()
                        {
                            let what = if seats.contains_key(o) {
                                "plate"
                            } else {
                                "leg of"
                            };
                            let text = format!(
                                "{}: bolted face {:.0}° off the {what} {o} — turn it",
                                a.member, f.off
                            );
                            a.problems.push((
                                Problem::NotFlat {
                                    onto: o.clone(),
                                    turn: f.turn,
                                },
                                text.clone(),
                            ));
                            a.notes.push(text);
                        }
                    }
                }
                // Again only where a member some end bolts onto moved — or the
                // member a plate some end bolts onto lies on (L9, 2026-11-21:
                // an end on a plate is seated on that member where it is drawn,
                // as one lapped on it directly; before, such a member's own
                // offset was not followed when nothing bolted onto it directly,
                // and the plate and the ends on it were drawn where that member
                // would lie on its work line — off it).
                let bears = |m: &str| {
                    arrivals.iter().any(|b| {
                        b.onto.value.as_deref().is_some_and(|o| {
                            o == m || seats.get(o).is_some_and(|s| s.leg.as_deref() == Some(m))
                        })
                    })
                };
                let moved = level3
                    && arrivals.iter().zip(&drawn).any(|(a, d)| {
                        norm(sub(a.offset, d.offset)) > SEAT_STILL && bears(&a.member)
                    });
                if !moved {
                    break;
                }
                for (d, a) in drawn.iter_mut().zip(&arrivals) {
                    d.offset = a.offset;
                }
            }
            if level3 {
                let fu = |m: &str| {
                    let k = *model_index.get(m)?;
                    let model = model.as_ref()?;
                    model.sections[model.members[k].section].ultimate
                };
                nest_fit(&mut arrivals, &nested, &|a, part| rules_in(a, part), &fu);
            }
            // The code's minimums of each member end onto a plate (its bolts'
            // shear capacity as the force: no analysis here, on the safe
            // side), for the plates' edges.
            // A plate's edges by the plate's own thickness and steel (decided
            // 2026-11-03; its material's ultimate strength, else the member's).
            let fu_of = |material: Option<&str>| {
                material
                    .and_then(|id| library.material(id))
                    .and_then(|m| m.ultimate)
            };
            let mut plates: Vec<PlateDetail> = plates_here
                .iter()
                .map(|p| {
                    let fu = fu_of(p.material.as_deref());
                    let rules = |a: &Arrival| rules_in(a, Some((p.thickness.si(), fu)));
                    let short = short_plates.contains(&p.id);
                    let mut d = plate(p, at, &arrivals, seats.get(&p.id), &rules, short);
                    // (L15) Said between the angles, but not on a built-up
                    // member of angles: drawn as any plate on it.
                    if p.between && !d.between {
                        d.notes.push(format!(
                            "{}: between the angles of {}, but it is no built-up member of angles \
                         (drawn on the member it is on, as any plate)",
                            p.id,
                            p.on.as_deref().unwrap_or("the member it is on")
                        ));
                    }
                    if !level3 || (p.leg_bolts.is_none() && p.also_bolts.is_none()) {
                        return d;
                    }
                    // Its own bolts onto the leg (2026-11-19) and (L20) onto a
                    // second member: drawn round them too (their edge distances
                    // kept), as those members' ends bolted onto it.
                    let mut with = arrivals.clone();
                    let mut own: [Option<Box<Arrival>>; 2] = [None, None];
                    let mut errs = Vec::new();
                    for (k, lb) in [&p.leg_bolts, &p.also_bolts].into_iter().enumerate() {
                        let Some(lb) = lb else { continue };
                        match plate_leg_arrival(p, lb, at, &arrivals, &d, bolts) {
                            Ok(a) => {
                                with.push(a.clone());
                                own[k] = Some(Box::new(a));
                            }
                            Err(w) => errs.push(w),
                        }
                    }
                    if own.iter().all(Option::is_none) {
                        let mut d = d;
                        d.notes.extend(errs);
                        return d;
                    }
                    let mut d2 = plate(p, at, &with, seats.get(&p.id), &rules, short);
                    // (O44 L34, 2026-12-04) A plate with no member's bolts
                    // on it (its members on plates bent from it or welded
                    // to it) has its thickness laid from its outline by
                    // its own bolts' axis: on a flange's inner face that
                    // axis points out through the flange ([`held_inner`]),
                    // and the plate's steel lies the other way — from its
                    // outline back to the flange, as with members on it.
                    let by_own = !bolted_onto(&arrivals, &p.id)
                        .iter()
                        .any(|a| !a.bolt_points.is_empty());
                    if by_own && own.iter().flatten().next().is_some_and(|l| held_inner(l)) {
                        d2.through = d2.through.map(|t| scale(t, -1.0));
                    }
                    let [legs, also] = own;
                    d2.leg_bolts = legs;
                    d2.also_bolts = also;
                    if p.between && !d2.between {
                        d2.notes = d.notes;
                    }
                    d2.notes.extend(errs);
                    d2
                })
                .collect();
            let splices: Vec<SpliceDetail> = t
                .splices
                .iter()
                .filter(|s| s.joint == n.id)
                .map(|s| {
                    splice(s, at, &arrivals, &|a, c| {
                        rules_in(a, Some((c.thickness.si(), fu_of(c.material.as_deref()))))
                    })
                })
                .collect();
            weld_plates(&mut plates, &t.welded_assemblies(&n.id), &plates_here);
            bend_plates(&mut plates, &t.bent_pairs(&n.id), &plates_here);
            // (L34, the decision on open question 49) Two plates on the two
            // faces of one flange with their own bolts at the same places:
            // one row through both.
            crate::shared_hold::detail_shared_holds(&mut plates);
            // (L33) The second plates of the ends lying between two plates.
            crate::two_plates::detail_pairs(&t, &n.id, &mut arrivals, &mut plates, bolts);
            // (L34) The ends sharing one bolt through the flange between
            // them (`shares_bolt`).
            crate::shared_bolt::detail_shared(&t, &n.id, &mut arrivals);
            // (L34, decision 25) The ends stacked on another end's leg
            // (`stacked_on`).
            crate::shared_bolt::detail_stacked(&t, &n.id, &mut arrivals);
            // Steel in the same place (2026-11-18): each clash a problem of
            // the member ends in it, a note of the plates.
            let clashes = if level3 {
                crate::clash::clashes(
                    at,
                    &arrivals,
                    &plates,
                    &splices,
                    crate::clash::CLASH_TOLERANCE,
                )
            } else {
                Vec::new()
            };
            note_clashes(&clashes, &mut arrivals, &mut plates);
            let completeness = completeness(&arrivals, level3);
            JointDetail {
                id: n.id.clone(),
                position: at,
                arrivals,
                plates,
                splices,
                completeness,
                clashes,
            }
        };
    let joints = crate::memo::side_by_side(&asked, 24, one);
    let level3 = model.is_some();
    Ok((
        JointDetails {
            joints,
            level3,
            notes,
        },
        model,
    ))
}

/// Each clash said where it is: a problem of the member ends whose steel
/// or bolts are in it (drawn red), a note of the plates in it.
fn note_clashes(
    clashes: &[crate::clash::Clash],
    arrivals: &mut [Arrival],
    plates: &mut [PlateDetail],
) {
    for c in clashes {
        for (me, other) in [(&c.a, &c.b), (&c.b, &c.a)] {
            if let Some(m) = me.member()
                && let Some(a) = arrivals.iter_mut().find(|a| a.member == m)
            {
                let text = format!("{}: {}", a.member, c.words());
                a.misfit = true;
                a.problems.push((
                    Problem::Clash {
                        with: other.words(),
                        depth: c.depth,
                    },
                    text.clone(),
                ));
                a.notes.push(text);
            }
            if let Some(id) = match me {
                crate::clash::ClashPart::Plate(id) => Some(id.as_str()),
                // (L21) A plate's own holding bolt: a note of its plate.
                other => other.plate_of_bolt(),
            } && let Some(p) = plates.iter_mut().find(|p| p.id == id)
            {
                p.notes.push(c.words());
            }
        }
    }
}

/// The condition of `a` from its connection `c`, its member's design data
/// and the other arrivals (for what it bolts onto).
#[allow(clippy::too_many_arguments)]
fn condition(
    a: &mut Arrival,
    c: Option<&TypeConnection>,
    design: Option<&MemberDesign>,
    all: &[Arrival],
    areas: &BTreeMap<String, f64>,
    plates: &[&ohl_structures::connections::TypePlate],
    level3: bool,
    bolts: &ohl_structures::bolts::BoltLibrary,
    ends: Option<&member_ends::EndConditions>,
    seats: &PlateSeats,
    defaults: &ohl_structures::bolts::DefaultBoltMinimums,
) {
    use Source::*;
    let si = |l: &ohl_core::units::Length| l.si();
    // How held.
    a.kind = match c.and_then(|c| c.kind) {
        Some(k) => Valued::of(k, Given),
        None if c.and_then(|c| c.bolts.as_ref()).is_some()
            || design.and_then(|d| d.bolts).is_some() =>
        {
            Valued::of(ConnectionKind::Bolted, WorkedOut)
        }
        None if level3 => Valued::of(ConnectionKind::Bolted, Assumed),
        None => Valued::none(),
    };
    // Onto what: given, else the joint's leg.
    a.joint_leg = leg_of(a, all, areas);
    a.onto = match c.and_then(|c| c.onto.clone()) {
        Some(o) => Valued::of(o, Given),
        None => match &a.joint_leg {
            Some(l) => Valued::of(l.clone(), WorkedOut),
            None => Valued::none(),
        },
    };
    if let Some(o) = a.onto.value.clone() {
        if let Some(b) = all.iter().find(|b| b.member == o) {
            a.angle = Some((o, angle_between(a.direction, b.direction)));
        } else if plates.iter().any(|p| p.id == o) {
            // Onto a plate: the angle to the joint's leg.
            if let Some(l) = leg_of(a, all, areas)
                && let Some(b) = all.iter().find(|b| b.member == l)
            {
                a.angle = Some((l, angle_between(a.direction, b.direction)));
            }
        }
    }
    let is_angle = a.profile.as_ref().is_some_and(|p| p.angle.is_some());
    // The leg bolted.
    a.leg = match (c.and_then(|c| c.leg), design.and_then(|d| d.connected_leg)) {
        (Some(l), _) => Valued::of(l, Given),
        (None, Some(l)) => Valued::of(bolted_leg(l), Member),
        // ASCE 10-97's check assumes one leg bolted.
        (None, None) if is_angle => Valued::of(BoltedLeg::Long, Assumed),
        _ => Valued::none(),
    };
    a.leg_y = leg_along_y(a, all, seats);
    // Both legs bolted, the other onto a plate of its own (2026-11-08;
    // what does not apply is said in the connection notes).
    a.other_onto = c
        .and_then(|c| c.other_onto.clone())
        .filter(|o| a.leg.value == Some(BoltedLeg::Both) && plates.iter().any(|p| &p.id == o))
        .filter(|o| a.onto.value.as_ref() != Some(o));
    // An assumed leg is the one that lies flat (the drawing's).
    if a.leg.source == Assumed
        && let Some(g) = a.profile.as_ref().and_then(|p| p.angle)
    {
        let (mine, other) = if a.leg_y { (g.b, g.h) } else { (g.h, g.b) };
        let leg = if mine >= other {
            BoltedLeg::Long
        } else {
            BoltedLeg::Short
        };
        a.leg = Valued::of(leg, Assumed);
    }
    // The bolts.
    a.bolts = match (
        c.and_then(|c| c.bolts.as_ref()),
        design.and_then(|d| d.bolts),
    ) {
        (Some(b), _) => {
            // The library's bolt, what is typed here overriding it.
            let lib = b.bolt.as_deref().and_then(|id| bolts.get(id));
            if let (Some(id), None) = (&b.bolt, lib) {
                a.notes.push(format!("bolt {id}: in no bolt library"));
            }
            match b.diameter.map(|d| d.si()).or(lib.map(|l| l.diameter.si())) {
                Some(diameter) => Valued::of(
                    BoltSet {
                        count: b.count,
                        diameter,
                        hole: b
                            .hole
                            .map(|h| h.si())
                            .or(lib.and_then(|l| l.hole.map(|h| h.si()))),
                        // A grade set on the member's bolts (decided
                        // 2026-11-19) over the typed and the library's.
                        grade: design
                            .and_then(|d| d.bolt_grade.as_ref())
                            .map(|g| g.grade.trim().to_owned())
                            .or_else(|| b.grade.clone())
                            .or(lib.and_then(|l| l.grade.clone())),
                        bolt: b.bolt.clone(),
                        drawn: lib.map_or([None; 3], |l| l.drawn()),
                    },
                    Given,
                ),
                // No diameter (a bolt in no library): the member's bolts,
                // as the check takes them: the smaller number of the two
                // (2026-12-26; before, the member's).
                None => {
                    let mut own = member_bolts(design);
                    if let Some(x) = own.value.as_mut().filter(|_| b.count > 0) {
                        x.count = x.count.min(b.count);
                    }
                    own
                }
            }
        }
        (None, _) => member_bolts(design),
    };
    // The shear planes: given, else worked out from the plies, else the
    // member's (given that differs from worked out: said).
    let worked = design
        .and_then(|d| d.ends.get(a.end))
        .and_then(Option::as_ref)
        .and_then(|e| e.planes.clone());
    a.planes = match (
        c.and_then(|c| c.bolts.as_ref())
            .and_then(|b| b.shear_planes),
        worked,
    ) {
        (Some(n), w) => {
            if let Some((k, why)) = w.filter(|w| w.0 != n) {
                a.notes.push(format!(
                    "shear planes: {n} given, {k} worked out ({why}): the given taken"
                ));
            }
            (Valued::of(n, Given), None)
        }
        // (O44 L34, question 44) An end astride a gusset the layout made
        // thicker than its section's gap: an angle on each face of it.
        (None, _)
            if crate::astride::astride_end(a)
                && a.onto
                    .value
                    .as_ref()
                    .is_some_and(|o| plates.iter().any(|p| &p.id == o)) =>
        {
            let (n, why) = member_ends::planes_between_angles(true);
            (
                Valued::of(n, WorkedOut),
                Some(format!("its two angles astride the gusset: {why}")),
            )
        }
        (None, Some((n, why))) => (Valued::of(n, WorkedOut), Some(why)),
        (None, None) => match design.and_then(|d| d.bolts) {
            Some(b) => (Valued::of(b.shear_planes, Member), None),
            None => (Valued::none(), None),
        },
    };
    let diameter = a.bolts.value.as_ref().map(|b| b.diameter);
    let count = a.bolts.value.as_ref().map_or(0, |b| b.count);
    // The layout.
    let points_given = c.is_some_and(|c| !c.bolt_points.is_empty());
    // The holes in one cross-section of the member's design data (a tower
    // program's export gives those, not the lines: decided 2026-11-04): one
    // leg bolted, a line per hole; both legs, half of them per leg.
    let from_holes = design
        .and_then(|d| d.bolts)
        .and_then(|b| b.holes)
        .filter(|h| *h > 0)
        .map(|h| {
            let per_leg = if a.leg.value == Some(BoltedLeg::Both) {
                h.div_ceil(2)
            } else {
                h
            };
            (h, per_leg.clamp(1, MAX_GAUGE_LINES))
        });
    a.gauge_lines = match c.and_then(|c| c.gauge_lines) {
        Some(n) => Valued::of(n, Given),
        None if points_given => Valued::of(1, WorkedOut),
        None if count > 0 && from_holes.is_some() => {
            let (h, n) = from_holes.expect("checked");
            a.notes.push(format!(
                "gauge lines: {n} from the {h} hole(s) in one section of the member's design \
                 data (staggered bolts would make it fewer: give gauge_lines then)"
            ));
            Valued::of(n, WorkedOut)
        }
        None if count > 0 => Valued::of(1, Assumed),
        None => Valued::none(),
    };
    let lines = a.gauge_lines.value.unwrap_or(1).max(1) as usize;
    let leg_width = a
        .profile
        .as_ref()
        .and_then(|p| p.angle)
        .map(|g| if a.leg_y { g.b } else { g.h });
    a.gauges = match c.filter(|c| !c.gauges.is_empty()) {
        Some(c) => Valued::of(c.gauges.iter().map(si).collect(), Given),
        None => match leg_width {
            // For the drawing: the leg divided evenly.
            Some(w) if count > 0 => Valued::of(
                (1..=lines)
                    .map(|k| w * k as f64 / (lines as f64 + 1.0))
                    .collect(),
                Assumed,
            ),
            _ => Valued::none(),
        },
    };
    a.pitch = match (c.and_then(|c| c.pitch), design.and_then(|d| d.spacing)) {
        (Some(p), _) => Valued::of(p.si(), Given),
        (None, Some(p)) => Valued::of(p, Member),
        // For the drawing only: the structure's default minimum spacing
        // (3 diameters to start with; third round, 2026-11-18).
        (None, None) => diameter.map_or(Valued::none(), |d| {
            Valued::of(defaults.spacing * d, Assumed)
        }),
    };
    a.end_distance = match (
        c.and_then(|c| c.end_distance),
        design.and_then(|d| d.end_distance),
    ) {
        (Some(p), _) => Valued::of(p.si(), Given),
        (None, Some(p)) => Valued::of(p, Member),
        // For the drawing only: the structure's default minimum end
        // distance (1.5 diameters to start with).
        (None, None) => diameter.map_or(Valued::none(), |d| Valued::of(defaults.end * d, Assumed)),
    };
    a.edge_distance = match (
        c.and_then(|c| c.edge_distance),
        design.and_then(|d| d.edge_distance),
    ) {
        (Some(p), _) => Valued::of(p.si(), Given),
        (None, Some(p)) => Valued::of(p, Member),
        _ => Valued::none(),
    };
    // Eccentric and restrained: at level 3 as the check takes them
    // (`ohl_structures_fe::member_ends`: given; the member's; worked out at
    // an end with a connection; else assumed); below it, what is given here
    // and what the same rules work out from it.
    if let Some(e) = ends {
        a.eccentric = valued(&e.eccentric[a.end]);
        a.restrained = valued(&e.restrained[a.end]);
        for (c, what) in [
            (&e.eccentric[a.end], "eccentric"),
            (&e.restrained[a.end], "restrained"),
        ] {
            if c.value.is_none() {
                a.notes
                    .push(format!("the member: one end {what}, which not said"));
            }
        }
    } else {
        a.eccentric = match c.and_then(|c| c.eccentric) {
            Some(e) => Valued::of(e, Given),
            None => match a.leg.value.filter(|_| a.leg.known()) {
                Some(l) => member_ends::eccentric_from_leg(connected_leg(l))
                    .map_or(Valued::none(), |e| Valued::of(e, WorkedOut)),
                None => Valued::none(),
            },
        };
        let onto_plate = a
            .onto
            .value
            .as_ref()
            .is_some_and(|o| plates.iter().any(|p| &p.id == o));
        a.restrained = match c.and_then(|c| c.restrained) {
            Some(r) => Valued::of(r, Given),
            None => match a.bolts.value.as_ref().filter(|_| a.bolts.known()) {
                // Onto a gusset plate only: never restrained (ASCE 10-97
                // 3.7.4.5); onto a member: the check's stiffness rule.
                Some(b) if onto_plate && b.count >= 2 => Valued::of(false, WorkedOut),
                Some(b) => member_ends::restrained_from_bolts(b.count, false)
                    .map_or(Valued::none(), |r| Valued::of(r, WorkedOut)),
                None => Valued::none(),
            },
        };
    }
    // The eccentricity: given, else from the gauge and the section.
    a.eccentricity = match c.and_then(|c| c.eccentricity) {
        Some(e) => Valued::of(e.si(), Given),
        None => match (a.profile.as_ref().and_then(|p| p.angle), &a.gauges.value) {
            (Some(g), Some(gauges)) if a.eccentric.value == Some(true) => {
                let (heel, along) = (g.heel, if a.leg_y { [1.0, 0.0] } else { [0.0, 1.0] });
                let mean = gauges.iter().sum::<f64>() / gauges.len().max(1) as f64;
                let at = [heel[0] + along[0] * mean, heel[1] + along[1] * mean];
                let src = if a.gauges.known() && a.leg.known() {
                    WorkedOut
                } else {
                    Assumed
                };
                Valued::of((at[0] * at[0] + at[1] * at[1]).sqrt(), src)
            }
            _ => Valued::none(),
        },
    };
    // One part through the joint: no bolts, no layout at this end.
    if let Some(o) = a.continuous.clone() {
        a.bolts = Valued::none();
        a.planes = (Valued::none(), None);
        a.gauge_lines = Valued::none();
        a.gauges = Valued::none();
        a.pitch = Valued::none();
        a.end_distance = Valued::none();
        a.edge_distance = Valued::none();
        a.eccentricity = Valued::none();
        a.notes.push(format!(
            "runs on into {o} as one part: no cut, no shift, no bolts here"
        ));
    }
}

/// The member's own bolts (`[member.design] bolts`), if any.
fn member_bolts(design: Option<&MemberDesign>) -> Valued<BoltSet> {
    match design.and_then(|d| d.bolts) {
        Some(b) => Valued::of(
            BoltSet {
                count: b.count,
                diameter: b.diameter,
                hole: b.hole,
                // A grade set on the member's bolts (decided 2026-11-19).
                grade: design
                    .and_then(|d| d.bolt_grade.as_ref())
                    .map(|g| g.grade.trim().to_owned()),
                bolt: None,
                drawn: [None; 3],
            },
            Source::Member,
        ),
        None => Valued::none(),
    }
}

/// A condition of the check ([`member_ends::Condition`]) as shown.
fn valued(c: &member_ends::Condition) -> Valued<bool> {
    Valued {
        value: c.value,
        source: match c.source {
            member_ends::Source::Given => Source::Given,
            member_ends::Source::Member => Source::Member,
            member_ends::Source::WorkedOut => Source::WorkedOut,
            member_ends::Source::Assumed => Source::Assumed,
        },
    }
}

/// The member that is the joint's leg for `a`: the other arrivals of
/// class leg, else those within 30° of vertical; the largest section,
/// else the most nearly in line with `a` when `a` is one of them (a
/// splice), else the first.
fn leg_of(a: &Arrival, all: &[Arrival], areas: &BTreeMap<String, f64>) -> Option<String> {
    let list: Vec<member_ends::Arriving> = all
        .iter()
        .map(|b| member_ends::Arriving {
            direction: b.direction,
            class: b.class.as_deref().and_then(class_of),
            area: areas.get(&b.member).copied().unwrap_or(0.0),
        })
        .collect();
    let own = all.iter().position(|b| b.member == a.member)?;
    member_ends::joint_leg(own, &list).map(|k| all[k].member.clone())
}

/// A member class from its name.
fn class_of(name: &str) -> Option<MemberClass> {
    [
        MemberClass::Leg,
        MemberClass::Bracing,
        MemberClass::Redundant,
        MemberClass::Crossing,
    ]
    .into_iter()
    .find(|c| c.as_str() == name)
}

fn bolted_leg(l: ConnectedLeg) -> BoltedLeg {
    match l {
        ConnectedLeg::Both => BoltedLeg::Both,
        ConnectedLeg::Long => BoltedLeg::Long,
        ConnectedLeg::Short => BoltedLeg::Short,
        ConnectedLeg::None => BoltedLeg::None,
    }
}

/// Whether the leg bolted lies along the section's y (else z): the long
/// leg is the longer of b (y) and h (z); equal legs and "both": y.
fn along_y(g: Angle, leg: Option<BoltedLeg>) -> bool {
    match leg {
        Some(BoltedLeg::Short) => g.b < g.h,
        _ => g.b >= g.h,
    }
}

/// Whether `a`'s leg bolted lies along its section's y: the long or short
/// leg when given (the member's or here) and the legs differ; else the leg
/// that lies flat against a leg of the member it bolts onto (its normal
/// most nearly that leg's); else the long leg.
fn leg_along_y(a: &Arrival, all: &[Arrival], seats: &PlateSeats) -> bool {
    let Some(p) = a.profile.as_ref() else {
        return true;
    };
    let Some(g) = p.angle else {
        return true;
    };
    let sized = matches!(a.leg.value, Some(BoltedLeg::Long | BoltedLeg::Short))
        && a.leg.known()
        && (g.b - g.h).abs() > 1e-9;
    if sized {
        return along_y(g, a.leg.value);
    }
    // (O44 L13) Bolting onto nothing named: the member the layout plans it
    // onto (the one running through the joint, `through_of`), as for an
    // end that names it — before, the long leg whatever it lay on, so the
    // layout measured such an end against the flange its other leg lay
    // parallel to ("its axis runs 63° out of the face").
    let onto = a
        .onto
        .value
        .as_ref()
        .and_then(|o| all.iter().find(|b| &b.member == o))
        .or_else(|| {
            (a.onto.value.is_none() && a.continuous.is_none())
                .then(|| crate::joint_layout::through_of(all, a))
                .flatten()
        })
        .and_then(|b| b.profile.as_ref());
    // Onto a plate: the leg lying in the plate's plane (its normal along
    // the plate's).
    if let Some(s) = a.onto.value.as_ref().and_then(|o| seats.get(o)) {
        return dot(p.axes[2], s.normal).abs() >= dot(p.axes[1], s.normal).abs();
    }
    match onto {
        Some(q) => {
            // (O44 L13) Onto a built-up member whose angles' flanges' planes
            // hold its axis in one of them (within the decided 2°): the leg
            // lying in that plane — the seat chosen by the plane its axis
            // lies in, as the layout's turn ([`flat_of`]) is; before, the
            // leg most nearly parallel to either flange, so an end whose leg
            // happened to lie parallel to the other flange was seated there,
            // its axis far out of that flange's face.
            if q.angle.is_none() && !q.part_angles.is_empty() {
                let s = crate::FLAT_OFF.to_radians().sin();
                let planes: Vec<[f64; 3]> = [q.axes[1], q.axes[2]]
                    .into_iter()
                    .filter(|n| dot(a.direction, *n).abs() < s)
                    .collect();
                if let [n] = planes[..] {
                    return dot(p.axes[2], n).abs() >= dot(p.axes[1], n).abs();
                }
            }
            let flat = |n: [f64; 3]| dot(n, q.axes[1]).abs().max(dot(n, q.axes[2]).abs());
            // Along y: its normal is z; along z: y.
            flat(p.axes[2]) >= flat(p.axes[1])
        }
        None => along_y(g, a.leg.value),
    }
}

/// How a gusset plate lies at its joint: square to `normal` (the plane of
/// the members bolted onto it), on the flange of the joint's `leg` (an
/// angle) when there is one, `thickness` thick.
#[derive(Debug, Clone)]
struct PlateSeat {
    normal: [f64; 3],
    leg: Option<String>,
    thickness: f64,
    /// A plate in its member's own plane welded to a flat plate (the
    /// layout's step 4, 2026-11-19): its members lie on its outline,
    /// moved there along this (the flat plate's normal), so they stay
    /// where they are across the flange. Its `leg` is then none (it does
    /// not lie on one: the clash check tests it against the leg).
    lift: Option<([f64; 3], [f64; 3])>,
    /// The member it lies on given (`on`, the layout's plates): on a
    /// built-up member, on the angle of it facing its members (J6,
    /// 2026-11-20); else (the joint's leg worked out) a plate at a built-up
    /// leg stays through the work point, as before.
    on_given: bool,
    /// Both its faces used (O44 L11, the picture given: "both diagonals
    /// could be on the same plate just bolted on different sides"): the
    /// members on its leg's outer face lie on its front, these — which sit
    /// on the inner face side of that flange — on its back, past the
    /// flange's edge (the plate's back is the flange's outer face there).
    /// Empty: all on one face (a plate on the inner face where all sit
    /// inside, as before).
    back: std::collections::BTreeSet<String>,
    /// Between the angles of the built-up member it is on (`between`, O44
    /// L15): on the back of the angle whose back faces the gap its members
    /// look across ([`between_corner`]), as thick as the gap.
    between: bool,
}

/// The plates of a joint by id.
type PlateSeats = BTreeMap<String, PlateSeat>;

/// How each plate at joint `joint` lies: in the plane of the members
/// bolted onto it (their directions; one member: with the joint's leg; an
/// outline given: its own plane), on the joint's leg.
fn plate_seats(
    t: &StructureType,
    joint: &str,
    plates: &[&ohl_structures::connections::TypePlate],
    all: &[Arrival],
    areas: &BTreeMap<String, f64>,
    own_plane: &std::collections::BTreeSet<String>,
    // (L34, answer 5) The members the layout planned bolted flat here
    // though their leg lies a few degrees off, pulled in.
    pulled: &std::collections::BTreeSet<&str>,
) -> PlateSeats {
    let mut out = PlateSeats::new();
    let on_of = |p: &ohl_structures::connections::TypePlate| -> Vec<&Arrival> {
        t.connections
            .iter()
            .filter(|c| c.joint == joint && c.onto.as_deref() == Some(p.id.as_str()))
            .filter_map(|c| all.iter().find(|a| a.member == c.member))
            .collect()
    };
    let outline_normal = |p: &ohl_structures::connections::TypePlate| {
        let q: Vec<[f64; 3]> = p.outline.iter().map(|x| x.map(|v| v.si())).collect();
        crate::welds::polygon_normal(&q).map(|n| (n, q[0]))
    };
    // The plates welded to `p` (named either way), or the other flat of
    // its bent plate (J2b).
    let partners = |p: &ohl_structures::connections::TypePlate| {
        plates
            .iter()
            .filter(|q| {
                q.id != p.id
                    && (p.welded_ids().contains(&q.id.as_str())
                        || q.welded_ids().contains(&p.id.as_str())
                        || p.bend.as_ref().is_some_and(|b| b.to == q.id)
                        || q.bend.as_ref().is_some_and(|b| b.to == p.id))
            })
            .copied()
            .collect::<Vec<_>>()
    };
    for p in plates {
        let on = on_of(p);
        // No leg (a crossing of two diagonals, 2026-11-18): the member
        // running through the joint across them. Nothing bolted onto it
        // (a flat plate a plate in its member's own plane is welded to,
        // 2026-11-19): the leg of the plates welded to it.
        let leg_for = |on: &[&Arrival]| {
            on.first().and_then(|a| {
                leg_of(a, all, areas)
                    .or_else(|| crate::joint_layout::through_of(all, a).map(|b| b.member.clone()))
            })
        };
        // The member it lies on given (2026-11-20, version 23, the
        // automatic layout's plates on a bracing member's flange): that
        // one; else the joint's leg as before.
        let given_on =
            p.on.as_ref()
                .filter(|m| all.iter().any(|a| &a.member == *m))
                .cloned();
        let on_given = given_on.is_some();
        let leg = if given_on.is_some() {
            given_on
        } else if on.is_empty() {
            partners(p).iter().find_map(|q| leg_for(&on_of(q)))
        } else {
            leg_for(&on)
        };
        // In its member's own plane (the layout's mark): on its outline,
        // lifted along the flat plate's normal.
        if own_plane.contains(&p.id)
            && let Some((n, at)) = outline_normal(p)
            && let Some((lift, _)) = partners(p)
                .iter()
                .filter(|q| !own_plane.contains(&q.id))
                .find_map(|q| outline_normal(q))
        {
            out.insert(
                p.id.clone(),
                PlateSeat {
                    normal: n,
                    leg: None,
                    thickness: p.thickness.si(),
                    lift: Some((lift, at)),
                    on_given,
                    back: Default::default(),
                    between: false,
                },
            );
            continue;
        }
        let leg_dir = leg
            .as_ref()
            .and_then(|l| all.iter().find(|a| &a.member == l))
            .map(|a| a.direction);
        // An outline given: its own plane, by Newell's method over all its
        // corners (L9, 2026-11-21: before, its first three corners — in a
        // line, or nearly, where the outline runs straight there, as one
        // written to a tenth of a millimetre round its bolts often does:
        // a plane far off, or none).
        let given = outline_normal(p).map(|(n, _)| n);
        let mut dirs: Vec<[f64; 3]> = on.iter().map(|a| a.direction).collect();
        dirs.extend(leg_dir);
        let spanned = dirs.iter().enumerate().find_map(|(k, d)| {
            dirs[k + 1..]
                .iter()
                .map(|e| cross(*d, *e))
                .find(|c| norm(*c) > 1e-3)
        });
        let Some(mut n) = given.filter(|c| norm(*c) > 1e-9).or(spanned) else {
            continue;
        };
        // (L34, answer 5) No outline given and an end on it pulled in flat:
        // the plate lies on its member's flange (the one nearest the plane
        // its members span — which the pulled end's own line is a little
        // off), the end drawn flat on it there.
        if given.is_none()
            && on.iter().any(|a| pulled.contains(a.member.as_str()))
            && let Some(q) = leg
                .as_ref()
                .and_then(|l| all.iter().find(|a| &a.member == l))
                .and_then(|h| h.profile.as_ref())
                .filter(|q| q.angle.is_some())
        {
            let f = if dot(n, q.axes[2]).abs() >= dot(n, q.axes[1]).abs() {
                q.axes[2]
            } else {
                q.axes[1]
            };
            n = if dot(n, f) < 0.0 { scale(f, -1.0) } else { f };
        }
        // (L11) Its members' sides of its leg's flange: some on the flange's
        // outer side and some on its inner side (each's own side, where its
        // bolts' heads are, against the flange's outward normal) — both of
        // its faces used, those on the inner side on its back.
        let mut back = std::collections::BTreeSet::new();
        if let Some(q) = leg
            .as_ref()
            .and_then(|l| all.iter().find(|a| &a.member == l))
            .and_then(|h| h.profile.as_ref())
            .filter(|q| q.angle.is_some())
        {
            // The flange the plate lies on (its normal nearest the plate's),
            // its normal out of the angle (the flange along y faces -z, the
            // one along z faces -y).
            let out = if dot(n, q.axes[2]).abs() >= dot(n, q.axes[1]).abs() {
                scale(q.axes[2], -1.0)
            } else {
                scale(q.axes[1], -1.0)
            };
            // A member's own side: of its legs, the one lying along the
            // flange (its normal nearest the flange's), that normal (the
            // leg along y's own side is +z, along z's +y).
            let own = |a: &Arrival| {
                if leg.as_deref() == Some(a.member.as_str()) {
                    return None;
                }
                let p = a.profile.as_ref().filter(|p| p.angle.is_some())?;
                Some(if dot(p.axes[2], out).abs() >= dot(p.axes[1], out).abs() {
                    p.axes[2]
                } else {
                    p.axes[1]
                })
            };
            {
                let sides: Vec<(&str, f64)> = on
                    .iter()
                    .filter_map(|a| own(a).map(|nb| (a.member.as_str(), dot(nb, out))))
                    .collect();
                if sides.iter().any(|x| x.1 > 0.5) && sides.iter().any(|x| x.1 < -0.5) {
                    back = sides
                        .iter()
                        .filter(|x| x.1 < -0.5)
                        .map(|x| x.0.to_owned())
                        .collect();
                }
            }
        }
        // (L15) Between the angles of the built-up member it is on.
        let between = on_given
            && p.between
            && leg
                .as_ref()
                .and_then(|l| all.iter().find(|a| &a.member == l))
                .and_then(|h| h.profile.as_ref())
                .is_some_and(|q| q.angle.is_none() && q.part_angles.len() >= 2);
        out.insert(
            p.id.clone(),
            PlateSeat {
                normal: scale(n, 1.0 / norm(n)),
                leg,
                thickness: p.thickness.si(),
                lift: None,
                on_given,
                back,
                between,
            },
        );
    }
    out
}

/// How many times a joint's ends are seated with the offsets of the pass
/// before (L7, 2026-11-20: each where the member it bolts onto is drawn;
/// a chain of members each seated on the next needs one pass per link).
/// The program's bound, not a standard's.
pub const SEAT_PASSES: usize = 4;

/// A member's offset changed by less than this (m) between two passes is
/// taken as unchanged.
const SEAT_STILL: f64 = 1e-6;

/// How far off a leg bolted may lie from the face it bolts onto before
/// Joint details says so, degrees — and still bolt flat, in the layout,
/// in a member's whole roll (J3) and in the roll tolerance of pieces in
/// line proposed one part (J9). The decided value (2026-11-19: "2° for
/// both"; 5° before), not a standard's.
pub const FLAT_OFF: f64 = 2.0;

/// How far off the horizontal a member may run and still be taken as
/// lying horizontal (Orient angles' plan and hip members and its lines
/// in one plane, the secondary bracing of the decided order), degrees:
/// the program's value, not a standard's. Kept at 5°, apart from
/// [`FLAT_OFF`]: the decided 2° (2026-11-19) is how flat a leg bolts, not
/// which members count as horizontal (unchanged, said in the decision).
pub const HORIZONTAL_OFF: f64 = 5.0;

/// How `a`'s leg bolted lies against what it bolts onto: a plate's face
/// (its seat's normal) or the flange of the member it bolts onto that it
/// can lie on — the one whose face runs most nearly along `a` (a turn of
/// `a` about its axis never lays it on a flange across it), of two alike
/// the nearer ([`crate::welds::flat_roll`]). None: not an angle, or onto
/// nothing drawn.
fn flat_of(a: &Arrival, all: &[Arrival], seats: &PlateSeats) -> Option<crate::welds::Flat> {
    flat_face(a, all, seats).map(|x| x.0)
}

/// [`flat_of`] with the normal of the face `a`'s leg bolted is measured
/// against.
fn flat_face(
    a: &Arrival,
    all: &[Arrival],
    seats: &PlateSeats,
) -> Option<(crate::welds::Flat, [f64; 3])> {
    let p = a.profile.as_ref()?;
    p.angle?;
    let onto = a.onto.value.as_ref()?;
    if let Some(s) = seats.get(onto) {
        return crate::welds::flat_roll(p.axes, a.leg_y, s.normal).map(|f| (f, s.normal));
    }
    let q = all.iter().find(|b| &b.member == onto)?.profile.as_ref()?;
    // An angle's legs, or those of a built-up section's angles (they lie
    // along the same two axes).
    if q.angle.is_none() && q.part_angles.is_empty() {
        return None;
    }
    let across = |n: [f64; 3]| (dot(n, p.axes[0]).abs() * 1e3).round();
    [q.axes[1], q.axes[2]]
        .into_iter()
        .filter_map(|n| crate::welds::flat_roll(p.axes, a.leg_y, n).map(|f| (across(n), f, n)))
        .min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.off.total_cmp(&y.1.off)))
        .map(|x| (x.1, x.2))
}

/// How much farther off its face than the layout recorded an end marked
/// pulled in flat may lie and still be drawn flat, degrees (rounding of the
/// record's angle, a re-seated neighbour): beyond it the mark is stale.
const PULLED_SLACK: f64 = 0.5;

/// O44 L34 (decision 5): end `a`, which the automatic layout
/// planned **bolted flat though its leg lies a few degrees off** the face
/// it bolts onto (the record's `pulled_flat=` mark with that angle,
/// `planned`), drawn as its bolts pull it in: its direction and its
/// profile's axes turned about the work point, the shortest way, so that
/// its leg bolted lies flat on that face. Everything after — its seat, its
/// bolts, the grip, the clash check's steel — is then that of the end lying
/// flat; the member's own line and its other end are not changed. Said in
/// the end's notes. An end lying flat now (within [`FLAT_OFF`]) is drawn as
/// it lies; one lying farther off than recorded (its member turned, what it
/// bolts onto changed) is drawn as it lies too, and said: the mark is
/// stale.
fn pull_in(a: &mut Arrival, all: &[Arrival], seats: &PlateSeats, planned: f64) {
    let Some((f, target)) = flat_face(a, all, seats) else {
        return;
    };
    if f.off <= FLAT_OFF {
        return;
    }
    if f.off > planned + PULLED_SLACK {
        a.notes.push(format!(
            "laid out bolted flat, pulled in by {planned:.1}°, but its leg now lies {:.1}° off \
             what it bolts onto: drawn as it lies — lay the joint out again",
            f.off
        ));
        return;
    }
    let leg_y = a.leg_y;
    let Some(p) = a.profile.as_mut() else {
        return;
    };
    let n = if leg_y { p.axes[2] } else { p.axes[1] };
    let t = scale(target, 1.0 / norm(target));
    let t = if dot(n, t) < 0.0 { scale(t, -1.0) } else { t };
    let k = [
        n[1] * t[2] - n[2] * t[1],
        n[2] * t[0] - n[0] * t[2],
        n[0] * t[1] - n[1] * t[0],
    ];
    let sin = norm(k);
    if sin < 1e-12 {
        return;
    }
    let k = scale(k, 1.0 / sin);
    let cos = dot(n, t).clamp(-1.0, 1.0);
    // Rodrigues: v cos θ + (k × v) sin θ + k (k · v)(1 − cos θ).
    let turn = |v: [f64; 3]| -> [f64; 3] {
        let kv = [
            k[1] * v[2] - k[2] * v[1],
            k[2] * v[0] - k[0] * v[2],
            k[0] * v[1] - k[1] * v[0],
        ];
        add(
            add(scale(v, cos), scale(kv, sin)),
            scale(k, dot(k, v) * (1.0 - cos)),
        )
    };
    for x in p.axes.iter_mut() {
        *x = turn(*x);
    }
    a.direction = turn(a.direction);
    a.pulled = Some(f.off);
    a.notes.push(format!(
        "bolted flat, pulled in by its bolt(s): its leg lies {:.1}° off what it bolts onto \
         (the layout's, L34) — drawn and checked for clashes lying flat; the stress that locks \
         in is in no check (NOT ON THE SAFE SIDE: see the layout's note)",
        f.off
    ));
}

/// Each plate's welded plate (its assembly at the joint) and the seams
/// where it meets the others of it; two plates welded to each other
/// (given, or both of the 2026-11-03 kind `welded`) that do not meet are
/// said.
fn weld_plates(
    plates: &mut [PlateDetail],
    assemblies: &[Vec<String>],
    given: &[&ohl_structures::connections::TypePlate],
) {
    use ohl_structures::connections::PlateKind;
    for p in plates.iter_mut() {
        if let Some(a) = assemblies.iter().find(|a| a.contains(&p.id)) {
            p.assembly = a.clone();
        }
    }
    let direct = |x: &str, y: &str| {
        let of = |id: &str| given.iter().find(|p| p.id == id);
        match (of(x), of(y)) {
            (Some(a), Some(b)) => {
                a.welded_ids().contains(&y)
                    || b.welded_ids().contains(&x)
                    || (a.kind() == PlateKind::Welded && b.kind() == PlateKind::Welded)
            }
            _ => false,
        }
    };
    for i in 0..plates.len() {
        for k in 0..plates.len() {
            if i != k && direct(&plates[i].id, &plates[k].id) {
                let id = plates[k].id.clone();
                plates[i].welded_to.push(id);
            }
        }
    }
    for i in 0..plates.len() {
        for k in i + 1..plates.len() {
            if !plates[i].assembly.contains(&plates[k].id) {
                continue;
            }
            let tol = plates[i].thickness.max(plates[k].thickness) + 0.005;
            match crate::welds::seam(&plates[i].outline, &plates[k].outline, tol) {
                Some((ends, sides)) => {
                    let with = plates[k].id.clone();
                    let data = weld_data(given, &plates[i].id, &with);
                    plates[i].welds.push(crate::welds::Weld {
                        with,
                        ends,
                        sides,
                        kind: data.map(|w| w.kind()).unwrap_or_default(),
                        size: data.and_then(|w| w.size).map(|v| v.si()),
                        length: data.and_then(|w| w.length).map(|v| v.si()),
                        fillets: data.and_then(|w| w.sides),
                    });
                }
                // A plate without an outline says so itself.
                None if direct(&plates[i].id, &plates[k].id)
                    && plates[i].outline.len() >= 3
                    && plates[k].outline.len() >= 3 =>
                {
                    let note = format!(
                        "plate {}: welded to {}, but the two do not meet (parallel, or their \
                         outlines apart)",
                        plates[i].id, plates[k].id
                    );
                    plates[i].notes.push(note);
                }
                None => {}
            }
        }
    }
}

/// The bent plates of a joint (J2b, 2026-11-19; `pairs`: the flat naming
/// the bend and the flat it is bent from, [`StructureType::bent_pairs`]):
/// the bend on the flat naming it, the two flats one part (their
/// assemblies joined: one part in the clash check, the joints' own
/// checks and the bill of materials; no weld between them), and what is
/// not checked of the bend said on it.
fn bend_plates(
    plates: &mut [PlateDetail],
    pairs: &[(String, String)],
    given: &[&ohl_structures::connections::TypePlate],
) {
    for (id, to) in pairs {
        let Some(b) = given
            .iter()
            .find(|p| &p.id == id)
            .and_then(|p| p.bend.as_ref())
        else {
            continue;
        };
        let line =
            (b.line.len() == 2).then(|| [b.line[0].map(|v| v.si()), b.line[1].map(|v| v.si())]);
        let detail = BendDetail {
            to: to.clone(),
            angle: b.angle.si().to_degrees(),
            inner_radius: b.inner_radius.si().max(0.0),
            line,
        };
        let mut joined: Vec<String> = Vec::new();
        for p in plates.iter().filter(|p| &p.id == id || &p.id == to) {
            for q in &p.assembly {
                if !joined.contains(q) {
                    joined.push(q.clone());
                }
            }
        }
        for p in plates.iter_mut() {
            if joined.contains(&p.id) {
                p.assembly = joined.clone();
            }
            if &p.id == id {
                p.notes.push(format!(
                    "plate {id}: bent from {to} ({:.0}°, inside radius {:.0} mm), one part with \
                     it; each flat checked as a flat plate, the bolts holding the part as the \
                     joint's, the bend's own bending under the members' force crossing it by the \
                     joint checks (the code's plugin, 2026-11-19; where it has no such check: \
                     not checked, NOT ON THE SAFE SIDE as a failure of the bend would not be \
                     found, said there with what to give)",
                    detail.angle,
                    detail.inner_radius * 1000.0
                ));
                p.bend = Some(detail.clone());
            }
        }
    }
}

/// The weld between plates `x` and `y` given with its data
/// (`[[plate.weld]]` on either of `given`).
fn weld_data<'a>(
    given: &[&'a ohl_structures::connections::TypePlate],
    x: &str,
    y: &str,
) -> Option<&'a ohl_structures::connections::TypeWeld> {
    given.iter().find_map(|p| {
        let other = if p.id == x {
            y
        } else if p.id == y {
            x
        } else {
            return None;
        };
        p.welds.iter().find(|w| w.to == other)
    })
}

/// The shift that seats `a`'s leg bolted on the face of the member it
/// bolts onto ([`Arrival::offset`]): along the bolts' axis, so the leg's
/// outer face (the heel's) lies on the onto leg's face turned towards it;
/// none when it bolts onto no angle or the legs are not near parallel
/// (within 25°). Onto a built-up member (`parts`): on the angle of it
/// facing `a` ([`facing`]).
fn seat(a: &Arrival, all: &[Arrival], seats: &PlateSeats, parts: bool) -> [f64; 3] {
    // Onto a plate: on the plate, which lies on the joint's leg (seated
    // onto the leg, then the plate's thickness out); no leg: the plate
    // through the work point. A plate at a built-up leg stays through the
    // work point, as before 2026-11-11: where a plate lies enters its
    // checks (its bolts against its edges), so it is not moved here —
    // unless the member it lies on is given (`on`, the layout's plates):
    // then on the angle of it facing the member (J6, 2026-11-20).
    if let Some(s) = a.onto.value.as_ref().and_then(|o| seats.get(o)) {
        // (L14) A plate lying on this member's own flange (the base
        // member's end bolted onto the gusset on it): the member stays
        // where it is, the plate is seated on it.
        if s.leg.as_deref() == Some(a.member.as_str()) {
            return [0.0; 3];
        }
        let Some(p) = a.profile.as_ref() else {
            return [0.0; 3];
        };
        let Some(g) = p.angle else {
            return [0.0; 3];
        };
        let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
        // (L15) Between the angles of the built-up member it is on: on the
        // back of the angle facing the gap its leg looks across, the
        // plate's thickness (the gap) out — its leg on the plate's far face.
        if s.between
            && let Some(o) = s.leg.as_ref().and_then(|l| between_seat(a, all, l))
        {
            return add(o, scale(nb, s.thickness));
        }
        let on_leg = s.leg.as_ref().map(|l| {
            let mut b = a.clone();
            b.onto = Valued::of(l.clone(), Source::WorkedOut);
            seat(&b, all, &PlateSeats::new(), s.on_given)
        });
        // (L11) On the plate's back (both its faces used): seated on the
        // flange's inner face, then out by the flange's thickness — its leg
        // against the plate's back, in the flange's outer face's plane,
        // past the flange's edge.
        if s.back.contains(&a.member)
            && let (Some(o), Some(t)) = (
                on_leg.filter(|o| norm(*o) > 0.0),
                s.leg
                    .as_ref()
                    .and_then(|l| all.iter().find(|b| &b.member == l))
                    .and_then(|h| h.profile.as_ref())
                    .and_then(|q| q.angle.map(|g| g.t).or(q.part_angles.first().map(|g| g.t))),
            )
        {
            return add(o, scale(nb, -t));
        }
        return match on_leg {
            Some(o) if norm(o) > 0.0 => add(o, scale(nb, s.thickness)),
            _ => {
                let heel = add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1]));
                scale(nb, -dot(heel, nb))
            }
        };
    }
    let face = (a.sits.source == Source::Given)
        .then_some(a.sits.value)
        .flatten();
    member_seat(a, all, face, parts).map_or([0.0; 3], |s| s.offset)
}

/// How a member end sits on the leg of the angle it bolts onto
/// ([`member_seat`]).
#[derive(Debug, Clone, Copy, PartialEq)]
struct MemberSeat {
    /// The shift that seats it, m.
    offset: [f64; 3],
    /// Its leg bolted lies on that leg by its inner face (the toe's
    /// side): its outstanding leg then points through the leg it bolts
    /// onto — it does not fit (turn it).
    flipped: bool,
    /// The face of that leg it lies on.
    face: Face,
}

/// An angle a member can be seated on, at a joint: its heel from the
/// joint and its two legs' directions from the heel (structure axes), its
/// thickness. A single angle's own, or one angle of a built-up section.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Corner {
    /// The heel, from the joint, m.
    heel: [f64; 3],
    /// Along its leg along the section's y, from the heel to the toe.
    ey: [f64; 3],
    /// Along its leg along the section's z, from the heel to the toe.
    ez: [f64; 3],
    /// Thickness, m.
    t: f64,
}

impl Corner {
    /// From the heel to the toe of its leg that lies flat against a leg of
    /// normal `nb` (the leg whose own normal is most nearly `nb`).
    fn flange(&self, nb: [f64; 3]) -> [f64; 3] {
        if dot(self.ez, nb).abs() >= dot(self.ey, nb).abs() {
            self.ey
        } else {
            self.ez
        }
    }
}

/// The angles of `q` a member can be seated on: a single angle's own; a
/// built-up section's angles when `parts` (two in a star or back to back,
/// four in a cross: 2026-11-11); none for the other sections.
fn corners(q: &Profile, parts: bool) -> Vec<Corner> {
    let at = |heel: [f64; 2], s: [f64; 2], t: f64| Corner {
        heel: add(scale(q.axes[1], heel[0]), scale(q.axes[2], heel[1])),
        ey: scale(q.axes[1], s[0]),
        ez: scale(q.axes[2], s[1]),
        t,
    };
    match q.angle {
        Some(g) => vec![at(g.heel, [1.0, 1.0], g.t)],
        None if parts => q
            .part_angles
            .iter()
            .map(|g| at(g.heel, g.towards, g.t))
            .collect(),
        None => Vec::new(),
    }
}

/// The angle of `q` (what `a` bolts onto) that `a` is seated on and cut
/// against, and its seat there ([`seat_on`]; none: the legs not near
/// parallel). A single angle: itself. A built-up section (`parts`): the
/// angle whose leg `a` lies on runs out from its heel on `a`'s side (the
/// leg facing it); of several, one where `a` does not lie in the gap
/// against the back of the next angle (the gusset's place), then one
/// `a`'s outstanding leg does not pass through, then the one that moves
/// `a` least from its work line.
fn facing(
    a: &Arrival,
    q: &Profile,
    given: Option<Face>,
    parts: bool,
) -> Option<(Corner, Option<MemberSeat>)> {
    let p = a.profile.as_ref()?;
    let g = p.angle?;
    let list = corners(q, parts);
    if list.len() <= 1 {
        return list.first().map(|c| (*c, seat_on(a, p, g, c, given)));
    }
    let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
    list.iter()
        .map(|c| {
            let seat = seat_on(a, p, g, c, given);
            let flange = c.flange(nb);
            let away = dot(a.direction, flange) <= 1e-6;
            // On the leg's back (the heel's face) with another angle's
            // leg behind it, back to back across the gap: in the gap.
            let back = if dot(c.ez, nb).abs() >= dot(c.ey, nb).abs() {
                c.ez
            } else {
                c.ey
            };
            let in_gap = seat.is_some_and(|s| s.face == Face::Outside)
                && list.iter().any(|d| {
                    dot(d.flange(nb), flange) > 0.5 && dot(sub(d.heel, c.heel), back) < -1e-9
                });
            let key = (
                away,
                seat.is_none(),
                in_gap,
                seat.is_some_and(|s| s.flipped),
            );
            (key, seat.map_or(0.0, |s| norm(s.offset)), *c, seat)
        })
        .min_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)))
        .map(|(_, _, c, seat)| (c, seat))
}

/// The shift that seats `a`'s leg bolted on a face of the leg of the
/// angle it bolts onto: along the bolts' axis, so its leg lies on that
/// face, on the far side of the leg from the other's steel. The face is
/// `given` (outside: the leg's outer face, the heel's; inside: its inner
/// face), else the one turned towards `a`'s outer face (the inner one when
/// `a`'s outstanding leg points into the other angle: as before
/// 2026-11-05). Onto a built-up section (`parts`): on the angle of it
/// that faces `a` ([`facing`]). None when it bolts onto no angle or the
/// legs are not near parallel (within 25°).
fn member_seat(
    a: &Arrival,
    all: &[Arrival],
    given: Option<Face>,
    parts: bool,
) -> Option<MemberSeat> {
    let host = a
        .onto
        .value
        .as_ref()
        .and_then(|o| all.iter().find(|b| &b.member == o))?;
    let o = host.profile.as_ref()?;
    let mut s = facing(a, o, given, parts)?.1?;
    // (L7) Where that member is drawn (its own offset), across the face:
    // not where it bolts onto this end itself (the two would chase each
    // other).
    if host.onto.value.as_deref() != Some(a.member.as_str())
        && let Some(p) = a.profile.as_ref()
    {
        let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
        s.offset = add(s.offset, scale(nb, dot(host.offset, nb)));
    }
    Some(s)
}

/// [`member_seat`] on the angle `c`: `a`'s profile `p`, an angle `g`.
fn seat_on(
    a: &Arrival,
    p: &Profile,
    g: Angle,
    c: &Corner,
    given: Option<Face>,
) -> Option<MemberSeat> {
    // The leg bolted's normal, towards its own side (its outstanding leg).
    let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
    let own_heel = add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1]));
    let own = dot(own_heel, nb);
    // The onto leg most nearly parallel: its normal from the heel into
    // its thickness (a leg along y: z), towards the other angle's inside.
    let (nl, cos) = [c.ez, c.ey]
        .into_iter()
        .map(|n| (n, dot(n, nb)))
        .max_by(|x, y| x.1.abs().total_cmp(&y.1.abs()))
        .expect("two legs");
    if cos.abs() < 25f64.to_radians().cos() {
        return None;
    }
    let inner = match given {
        Some(Face::Inside) => true,
        Some(Face::Outside) => false,
        // Turned towards `a`'s outer face (whose outward normal is −nb):
        // the inner one when the leg's normal goes along nb.
        _ => cos > 0.0,
    };
    let face = if inner {
        add(c.heel, scale(nl, c.t))
    } else {
        c.heel
    };
    // `a`'s leg on the far side of that face from the other's steel:
    // along nb (its outer face on it) or against it (its inner face on
    // it, its outstanding leg through the other's leg).
    let away = if inner { cos > 0.0 } else { cos < 0.0 };
    let f = dot(face, nb);
    let heel_at = if away { f } else { f - g.t };
    Some(MemberSeat {
        offset: scale(nb, heel_at - own),
        flipped: !away,
        face: if inner { Face::Inside } else { Face::Outside },
    })
}

/// The most two angles may turn from in line, or their legs from each
/// other's, and still nest one in the other, degrees (an assumption of
/// 2026-11-05, said in the notes).
pub const NESTED_ANGLE_DEG: f64 = 5.0;

/// An angle nested heel into heel in another ([`nest`]).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Nest {
    /// The shift that places it, m.
    offset: [f64; 3],
    /// Its legs and the other's they lie in: (its leg, the other's), m;
    /// its leg along its y first.
    legs: [(f64, f64); 2],
}

/// Where angle `a` sits nested in angle `o` at `joint`: heel into heel,
/// both its legs' outer faces on the inner faces of `o`'s legs (its heel
/// taken as ground to clear `o`'s root fillet, decided 2026-11-05). Refused
/// (in words) when either is no angle, they are not in line or `a`'s
/// legs do not lie along `o`'s (within [`NESTED_ANGLE_DEG`]).
fn nest(a: &Arrival, o: &Arrival, joint: [f64; 3]) -> Result<Nest, String> {
    let (Some(p), Some(q)) = (a.profile.as_ref(), o.profile.as_ref()) else {
        return Err(format!(
            "nested in {}: no profile to nest (level 3 sections needed)",
            o.member
        ));
    };
    let (Some(g), Some(h)) = (p.angle, q.angle) else {
        return Err(format!(
            "nested in {}: an angle in an angle only (channels later)",
            o.member
        ));
    };
    let turn = angle_between(a.direction, o.direction);
    if turn > NESTED_ANGLE_DEG {
        return Err(format!(
            "nested in {}: not in line with it ({turn:.1}°, at most {NESTED_ANGLE_DEG}°)",
            o.member
        ));
    }
    let c = NESTED_ANGLE_DEG.to_radians().cos();
    let legs = if dot(p.axes[1], q.axes[1]) > c && dot(p.axes[2], q.axes[2]) > c {
        [(g.b, h.b), (g.h, h.h)]
    } else if dot(p.axes[1], q.axes[2]) > c && dot(p.axes[2], q.axes[1]) > c {
        [(g.b, h.h), (g.h, h.b)]
    } else {
        return Err(format!(
            "nested in {}: its legs do not lie along {}'s (turn it: its roll or reference)",
            o.member, o.member
        ));
    };
    // Its heel on the other's inner faces: the other's heel moved its
    // thickness along both its legs' normals.
    let target = add(
        add(scale(q.axes[1], h.heel[0]), scale(q.axes[2], h.heel[1])),
        scale(add(q.axes[1], q.axes[2]), h.t),
    );
    let own = add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1]));
    let off = sub(add(joint, target), add(joint, own));
    // (L7) In that angle where it is drawn (its own offset).
    let off = if o.onto.value.as_deref() == Some(a.member.as_str()) {
        off
    } else {
        add(off, o.offset)
    };
    let off = sub(off, scale(a.direction, dot(off, a.direction)));
    Ok(Nest { offset: off, legs })
}

/// The members nested in another at `joint` (`face = "nested"`, onto a
/// member meeting there), by the member they nest in.
fn nested_here(t: &StructureType, joint: &str, all: &[Arrival]) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in t.connections.iter().filter(|c| c.joint == joint) {
        if c.face != Some(Face::Nested) || c.kind() == ConnectionKind::Continuous {
            continue;
        }
        let Some(o) = c.onto.as_ref() else {
            continue;
        };
        if all.iter().any(|a| &a.member == o) && all.iter().any(|a| a.member == c.member) {
            out.entry(o.clone()).or_default().push(c.member.clone());
        }
    }
    out
}

/// The code's minimums of a member end's bolts in a part of a thickness
/// and an ultimate strength (none: the member's own leg).
type PartRules<'a> = dyn Fn(&Arrival, Option<(f64, Option<f64>)>) -> Option<ohl_structures_fe::bolt_rules::BoltRules>
    + 'a;

/// `p` added to `list` (once), its words to fill in.
fn t_of(list: &mut Vec<(Problem, String)>, p: Problem) -> &mut String {
    list.push((p, String::new()));
    &mut list.last_mut().expect("pushed").1
}

/// The fit of each member nested in another at a joint (`nested`, by the
/// member they nest in), in words in its notes, a misfit flagged: each
/// leg at most the other's less its thickness and root radius; the end
/// and edge distances on both parts — the code's minimums by `rules` (a
/// part's thickness and steel, the member nested in's by `fu`; none: the
/// member's own leg), else the
/// end's own distances, else 1.5 bolt diameters ([`keep`]). The member
/// nested in runs on past the work point over the bolts (its cut worked
/// out, below 0) unless its cut is given.
pub(crate) fn nest_fit(
    arrivals: &mut [Arrival],
    nested: &BTreeMap<String, Vec<String>>,
    rules: &PartRules<'_>,
    fu: &dyn Fn(&str) -> Option<f64>,
) {
    let mm = |v: f64| v * 1000.0;
    for (host, inners) in nested {
        let Some(hk) = arrivals.iter().position(|a| &a.member == host) else {
            continue;
        };
        let mut reach: f64 = 0.0;
        let mut misfit_host = Vec::new();
        for inner in inners {
            let Some(ik) = arrivals.iter().position(|a| &a.member == inner) else {
                continue;
            };
            let (a, o) = (arrivals[ik].clone(), arrivals[hk].clone());
            let (Some(g), Some(h)) = (
                a.profile.as_ref().and_then(|p| p.angle),
                o.profile.as_ref().and_then(|p| p.angle),
            ) else {
                continue;
            };
            let Ok(n) = nest(&a, &o, [0.0; 3]) else {
                continue;
            };
            let mut notes = Vec::new();
            let mut problems: Vec<(Problem, String)> = Vec::new();
            let mut misfit = false;
            for (wi, wo) in n.legs {
                let most = wo - h.t - h.r;
                if wi > most + 1e-6 {
                    misfit = true;
                    problems.push((Problem::NestTooWide { host: host.clone() }, String::new()));
                    notes.push(format!(
                        "nested in {host}: its {:.0} mm leg does not fit {host}'s {:.0} mm leg (at \
                         most {:.0} − {:.0} − {:.0} = {:.0} mm: the leg less its thickness and \
                         root radius)",
                        mm(wi),
                        mm(wo),
                        mm(wo),
                        mm(h.t),
                        mm(h.r),
                        mm(most)
                    ));
                }
            }
            notes.push(format!(
                "nested in {host}: its heel taken as ground to clear {host}'s root fillet (r {:.0} \
                 mm); not ground it would sit {:.1} mm off along the diagonal, r (1 − cos 45°)",
                mm(h.r),
                mm(h.r * (1.0 - std::f64::consts::FRAC_1_SQRT_2))
            ));
            // The distances, its bolts in its own leg and in the other's.
            if !a.bolt_flat.is_empty() {
                let (ki, _) = keep(&a, &|x| rules(x, None));
                let (ko, _) = keep(&a, &|x| rules(x, Some((h.t, fu(host)))));
                // The leg bolted's width and the other's it lies in.
                let (wi, wo) = if a.leg_y { n.legs[0] } else { n.legs[1] };
                let gauge = a.bolt_flat.iter().map(|q| q[1]).fold(0.0, f64::max);
                let first = a
                    .bolt_flat
                    .iter()
                    .map(|q| q[0])
                    .fold(f64::INFINITY, f64::min);
                let last = a.bolt_flat.iter().map(|q| q[0]).fold(0.0, f64::max);
                let cut = a.cut.value.unwrap_or(0.0);
                let edges = [
                    (
                        wi - gauge,
                        ki.across,
                        format!("its own leg ({:.0} mm)", mm(g.t)),
                    ),
                    (
                        wo - h.t - gauge,
                        ko.across,
                        format!("{host}'s leg ({:.0} mm)", mm(h.t)),
                    ),
                ];
                // The largest gauge keeping both edge distances.
                let gauge_max = (wi - ki.across).min(wo - h.t - ko.across);
                for (have, need, what) in edges {
                    if have < need - 5e-4 {
                        misfit = true;
                        problems.push((
                            Problem::NestEdge {
                                host: host.clone(),
                                gauge_max,
                            },
                            String::new(),
                        ));
                        notes.push(format!(
                            "nested in {host}: edge distance {:.0} mm in {what}, {:.0} mm needed",
                            mm(have),
                            mm(need)
                        ));
                    }
                }
                if first - cut < ki.along - 5e-4 {
                    misfit = true;
                    problems.push((
                        Problem::NestEnd {
                            host: host.clone(),
                            short: ki.along - (first - cut),
                        },
                        String::new(),
                    ));
                    notes.push(format!(
                        "nested in {host}: end distance {:.0} mm in its own leg, {:.0} mm needed",
                        mm(first - cut),
                        mm(ki.along)
                    ));
                }
                // The other runs on over the bolts: its end beyond the last.
                match o.cut.source {
                    Source::Given => {
                        let have = -o.cut.value.unwrap_or(0.0) - last;
                        if have < ko.along - 5e-4 {
                            misfit = true;
                            problems.push((Problem::HostCut { host: host.clone() }, String::new()));
                            notes.push(format!(
                                "nested in {host}: end distance {:.0} mm in {host}'s leg (its cut \
                                 given), {:.0} mm needed",
                                mm(have),
                                mm(ko.along)
                            ));
                        }
                    }
                    _ => reach = reach.max(last + ko.along),
                }
            }
            if misfit {
                misfit_host.push(inner.clone());
            }
            let x = &mut arrivals[ik];
            x.misfit |= misfit;
            // Each problem in the words of its note (the notes in the
            // order the problems were found; the heel's note has none).
            let mut said = notes.iter().filter(|t| !t.contains("taken as ground"));
            for (p, t) in problems {
                *t_of(&mut x.problems, p) = said.next().cloned().unwrap_or(t);
            }
            x.notes.extend(notes);
        }
        let h = &mut arrivals[hk];
        if reach > 0.0 && h.cut.source != Source::Given {
            h.cut = Valued::of(-reach, Source::WorkedOut);
            h.notes.push(format!(
                "runs on {:.0} mm past the work point over the bolts of {} nested in it",
                mm(reach),
                inners.join(", ")
            ));
        }
        if !misfit_host.is_empty() {
            h.misfit = true;
            h.notes.push(format!(
                "{} nested in it does not fit (see {})",
                misfit_host.join(", "),
                misfit_host.join(", ")
            ));
        }
    }
}

/// The bolts of `a` where they are: given points, else the layout (the
/// bolts shared among the gauge lines, from the end distance at the pitch).
/// Seated on what it bolts onto: on a face of the leg of the angle it
/// bolts onto ([`member_seat`]), nested in it ([`nest`]), on a plate. A
/// continuous end (one part through the joint): no cut, no shift, no
/// bolts. A `host` (the member it bolts onto nested in it): not seated,
/// its bolts those of the member nested in it (not drawn twice).
fn place_bolts(
    a: &mut Arrival,
    joint: [f64; 3],
    c: Option<&TypeConnection>,
    all: &[Arrival],
    seats: &PlateSeats,
    host: bool,
    on_gauge: bool,
) {
    if a.continuous.is_some() {
        a.cut = Valued::of(0.0, Source::WorkedOut);
        a.shift = (0.0, None);
        a.offset = [0.0; 3];
        if c.is_some_and(|c| c.cut.is_some() || c.shift.is_some()) {
            a.notes
                .push("continuous: its cut and shift not used (one part)".into());
        }
        return;
    }
    let onto_member = a
        .onto
        .value
        .as_ref()
        .and_then(|o| all.iter().find(|b| &b.member == o));
    let given_face = c.and_then(|c| c.face);
    if let Some(f) = given_face
        && f != Face::Outside
        && onto_member.is_none()
    {
        a.notes.push(format!(
            "face {}: only onto a member's leg (onto a plate or splice: on its face)",
            f.as_str()
        ));
    }
    a.cut = match c.and_then(|c| c.cut) {
        Some(x) => Valued::of(x.si(), Source::Given),
        None => match fit_cut(a, all, given_face) {
            Some(x) => Valued::of(x, Source::WorkedOut),
            None => Valued::of(0.0, Source::Assumed),
        },
    };
    // The sideways shift, towards what it bolts onto (else the joint's
    // leg), as the analysis takes it.
    let towards = a
        .onto
        .value
        .as_ref()
        .and_then(|o| all.iter().find(|b| &b.member == o))
        .or_else(|| {
            leg_of(a, all, &Default::default()).and_then(|l| all.iter().find(|b| b.member == l))
        })
        .map(|b| b.direction);
    a.shift = (
        c.and_then(|c| c.shift).map_or(0.0, |s| s.si()),
        towards.and_then(|t| ohl_structures::connections::shift_direction(a.direction, t)),
    );
    if a.shift.0 != 0.0 && a.shift.1.is_none() {
        a.notes
            .push("shift: no direction (it runs in line with what it bolts onto)".into());
    }
    let cut = a.cut.value.unwrap_or(0.0);
    // Where it sits on a member it bolts onto.
    let mut flipped = false;
    let mut seated: Option<[f64; 3]> = None;
    match (onto_member, given_face) {
        _ if host => {}
        (Some(o), Some(Face::Nested)) => match nest(a, o, joint) {
            Ok(n) => {
                a.sits = Valued::of(Face::Nested, Source::Given);
                // Nested: no sideways shift (it lies in the other's corner).
                if a.shift.0 != 0.0 {
                    a.notes
                        .push("nested: its shift not used (it lies in the corner)".into());
                    a.shift.0 = 0.0;
                }
                seated = Some(n.offset);
            }
            Err(why) => {
                a.misfit = true;
                let host = o.member.clone();
                let p = if why.contains("do not lie along") {
                    Problem::NestTurned { host }
                } else {
                    Problem::NotNestable { host }
                };
                a.problems.push((p, why.clone()));
                a.notes.push(why);
            }
        },
        (Some(_), f) => {
            if let Some(s) = member_seat(a, all, f, true) {
                a.sits = Valued::of(
                    s.face,
                    if f.is_some() {
                        Source::Given
                    } else {
                        Source::WorkedOut
                    },
                );
                flipped = s.flipped;
                if s.flipped {
                    a.misfit = true;
                    let onto = a.onto.value.clone().unwrap_or_default();
                    let text = format!(
                        "on the {} face of {onto}'s leg its outstanding leg would pass through \
                         that leg: turn it (its roll), or choose the other face",
                        s.face.as_str(),
                    );
                    a.problems
                        .push((Problem::ThroughLeg { onto }, text.clone()));
                    a.notes.push(text);
                }
                seated = Some(s.offset);
            } else if let Some(f) = f {
                a.sits = Valued::of(f, Source::Given);
            }
        }
        _ => {}
    }
    let shifted = scale(a.shift.1.unwrap_or([0.0; 3]), a.shift.0);
    // Onto a plate in its own plane (the layout's step 4, 2026-11-19): its
    // leg bolted on the plate's face (its heel there), moved along the
    // flat plate's normal so it stays where it is across the flange.
    if seated.is_none()
        && let Some(s) = a.onto.value.as_ref().and_then(|o| seats.get(o))
        && let Some((lift, on)) = s.lift
        && let Some(p) = a.profile.as_ref()
        && let Some(g) = p.angle
    {
        let heel = add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1]));
        let base = add(add(joint, heel), shifted);
        let k = dot(s.normal, lift);
        // (Its plate square to the flat one, or nearly — a bent plate
        // folded round the other leg, J2b: moved square to its own plate,
        // so it stays where it lies in its plane.)
        let (lift, k) = if k.abs() > 0.2 {
            (lift, k)
        } else {
            (s.normal, 1.0)
        };
        seated = Some(scale(lift, dot(s.normal, sub(on, base)) / k));
    }
    // Seated on what it bolts onto, bolts or not (decided 2026-11-05: "draw
    // them at the right place in 3d"; before, an end without bolts was
    // seated only on a face given), and shifted. Without bolts and in
    // line with the member it meets (a leg running on: one part or
    // spliced, not lapped), only on a face given.
    let in_line = onto_member.is_some_and(|o| angle_between(a.direction, o.direction) < 20.0);
    let lapped = a.bolts.value.is_some() || given_face.is_some() || !in_line;
    a.offset = add(
        if host || !lapped {
            [0.0; 3]
        } else {
            seated.unwrap_or_else(|| seat(a, all, seats, true))
        },
        shifted,
    );
    // Laid out by the automatic layout: drawn with its (first) gauge line
    // through the work point — its normal framing eccentricity, for the
    // drawings only (the analysis keeps its axis there; 2026-11-18).
    if on_gauge
        && let Some(p) = a.profile.as_ref()
        && let Some(g) = p.angle
    {
        let (across, heel, w) = if a.leg_y {
            (p.axes[1], g.heel[0], g.b)
        } else {
            (p.axes[2], g.heel[1], g.h)
        };
        let g0 = a
            .gauges
            .value
            .as_ref()
            .and_then(|v| v.first().copied())
            .unwrap_or(w / 2.0);
        a.offset = add(a.offset, scale(across, -(heel + g0)));
    }
    let (Some(p), Some(b)) = (a.profile.as_ref(), a.bolts.value.as_ref()) else {
        return;
    };
    let Some(g) = p.angle else {
        return;
    };
    let along_y = a.leg_y;
    if host {
        // Its bolts at this joint are those of the member nested in it.
        a.notes.push(format!(
            "its bolts here: those of {} nested in it",
            a.onto.value.as_deref().unwrap_or("?")
        ));
        return;
    }
    let joint = add(joint, a.offset);
    let (ey, ez) = (p.axes[1], p.axes[2]);
    // The bolts go through the leg bolted: across it, along the other axis
    // (on the face it lies on: its inner one when flipped).
    let nb = if along_y { ez } else { ey };
    a.bolt_axis = if flipped { scale(nb, -1.0) } else { nb };
    let lift = if flipped { g.t } else { 0.0 };
    let at = |s: f64, across: f64| {
        let (y, z) = if along_y {
            (g.heel[0] + across, g.heel[1])
        } else {
            (g.heel[0], g.heel[1] + across)
        };
        let mut q = joint;
        for k in 0..3 {
            q[k] += a.direction[k] * s + ey[k] * y + ez[k] * z + nb[k] * lift;
        }
        q
    };
    // Both legs bolted: the other leg's bolts too, through that leg (its
    // normal, towards its own side), on its outer face.
    let both = a.leg.value == Some(BoltedLeg::Both);
    let no = if along_y { ey } else { ez };
    a.other_axis = no;
    let at_other = |s: f64, across: f64| {
        let (y, z) = if along_y {
            (g.heel[0], g.heel[1] + across)
        } else {
            (g.heel[0] + across, g.heel[1])
        };
        let mut q = joint;
        for k in 0..3 {
            q[k] += a.direction[k] * s + ey[k] * y + ez[k] * z;
        }
        q
    };
    let read = |l: &[[ohl_core::units::Length; 2]]| -> Vec<[f64; 2]> {
        l.iter().map(|p| [p[0].si(), p[1].si()]).collect()
    };
    let given = c.map(|c| read(&c.bolt_points)).unwrap_or_default();
    let given_other = c
        .filter(|_| both)
        .map(|c| read(&c.other_leg_points))
        .unwrap_or_default();
    let (flat, other): (Vec<[f64; 2]>, Vec<[f64; 2]>) =
        if !given.is_empty() || !given_other.is_empty() {
            (given, given_other)
        } else {
            let gauges = a.gauges.value.clone().unwrap_or_default();
            let (Some(pitch), Some(end)) = (a.pitch.value, a.end_distance.value) else {
                return;
            };
            if gauges.is_empty() {
                return;
            }
            let lines = gauges.len() as u32;
            let layout = |count: u32, gauges: &[f64]| -> Vec<[f64; 2]> {
                (0..count)
                    .map(|k| {
                        let line = (k % lines) as usize;
                        let row = (k / lines) as f64;
                        // Every second line staggered by half a pitch (two
                        // lines: the second; three: the middle one).
                        let stagger = if line % 2 == 1 { pitch / 2.0 } else { 0.0 };
                        // From the steel's end, where the member stops.
                        [cut + end + row * pitch + stagger, gauges[line]]
                    })
                    .collect()
            };
            if both {
                // Shared: the leg on what it bolts onto first. The gauges
                // given are each leg's from the heel; assumed: the other
                // leg divided evenly as well.
                let other_gauges: Vec<f64> = if a.gauges.source == Source::Given {
                    gauges.clone()
                } else {
                    let w = if along_y { g.h } else { g.b };
                    (1..=lines)
                        .map(|k| w * f64::from(k) / (f64::from(lines) + 1.0))
                        .collect()
                };
                (
                    layout(b.count.div_ceil(2), &gauges),
                    layout(b.count / 2, &other_gauges),
                )
            } else {
                (layout(b.count, &gauges), Vec::new())
            }
        };
    a.bolt_points = flat.iter().map(|q| at(q[0], q[1])).collect();
    a.bolt_flat = flat;
    a.other_points = other.iter().map(|q| at_other(q[0], q[1])).collect();
    a.other_flat = other;
}

/// The flange of the member `host` (an angle, or an angle of a built-up
/// member: the one facing `a`, [`facing`]) that `a`'s leg bolted lies on,
/// for the automatic layout (2026-11-18, [`crate::joint_layout`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HostFlange {
    /// Its heel at the joint, from the work point, m (the host's offset
    /// in).
    pub heel: [f64; 3],
    /// Across it, from the heel to its toe (unit).
    pub across: [f64; 3],
    /// Out of its outer face, the heel's (unit): away from the angle's
    /// other leg.
    pub out: [f64; 3],
    /// Its width, heel to toe, m.
    pub width: f64,
    /// The angle's thickness, m.
    pub t: f64,
    /// The angle's root radius, m (a built-up member's angle: its
    /// section's, J6).
    pub r: f64,
}

/// [`HostFlange`] of `host` for `a` (none: `a` or `host` no angle, or
/// their legs not near parallel).
pub(crate) fn host_flange(a: &Arrival, host: &Arrival) -> Option<HostFlange> {
    flange_of(a, host, false, false)
}

/// The angle `k` (from 0) of the built-up section `q` read as a single
/// angle (O44 L34, question 50 (a)): its corner and its legs' widths along
/// the section's y and z (`b`, `h`), its thickness and root radius. None:
/// no such angle.
fn part_angle(q: &Profile, k: usize) -> Option<(Corner, Angle)> {
    let c = *corners(q, true).get(k)?;
    let g = q.part_angles.get(k)?;
    let poly = q.parts.get(k)?;
    let ext = |i: usize| {
        let (lo, hi) = poly
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p[i]), hi.max(p[i]))
            });
        hi - lo
    };
    let (b, h) = (ext(0), ext(1));
    (b > 0.0 && h > 0.0).then_some((
        c,
        Angle {
            heel: g.heel,
            b,
            h,
            t: g.t,
            r: g.r,
        },
    ))
}

/// The widths of the legs of angle `k` (from 0) of built-up section `q`,
/// along the section's y and z, m ([`part_angle`]).
pub(crate) fn part_legs(q: &Profile, k: usize) -> Option<(f64, f64)> {
    part_angle(q, k).map(|(_, g)| (g.b, g.h))
}

/// The angle of the built-up member `host` that `a` is seated on
/// ([`facing`]), by its place among the section's angles (from 0), and
/// that angle read as a single angle ([`part_angle`]: its legs' widths
/// along the section's y and z). None: `host` is no built-up member of
/// angles, or `a` lies on none of them (O44 L34, question 50 (a): the bent
/// plate round an angle of a built-up member, its holding bolts naming
/// that angle).
pub(crate) fn facing_part(a: &Arrival, host: &Arrival) -> Option<(usize, Angle)> {
    let q = host.profile.as_ref()?;
    if q.angle.is_some() || q.part_angles.is_empty() {
        return None;
    }
    let (c, _) = facing(a, q, given_face(a), true)?;
    let k = corners(q, true)
        .iter()
        .position(|d| norm(sub(d.heel, c.heel)) < 1e-9 && d.ey == c.ey && d.ez == c.ez)?;
    part_angle(q, k).map(|(_, g)| (k, g))
}

/// [`host_flange`], the flange in whose plane `a`'s axis lies (the one
/// whose normal runs most nearly square to it) rather than the one its leg
/// bolted lies most nearly flat on: for an end no roll lays flat, whose
/// welded plate lies in its own plane (the layout's step 4, 2026-11-19).
pub(crate) fn host_flange_along(a: &Arrival, host: &Arrival, other: bool) -> Option<HostFlange> {
    flange_of(a, host, true, other)
}

/// The face of `host`'s leg `a` lies on when bolted onto it, as the joint
/// details seat it ([`member_seat`]: the face given at the end, else the one
/// turned towards `a`'s outer face; on a built-up member the angle facing
/// `a`) — whatever `a`'s `onto` is now (O44 L16: the layout plans an end
/// naming nothing onto `host` on the face the details then draw it on).
/// None: `a` or `host` no angle, or their legs not near parallel.
pub(crate) fn seat_face(a: &Arrival, host: &Arrival) -> Option<Face> {
    let q = host.profile.as_ref()?;
    facing(a, q, given_face(a), true)?.1.map(|s| s.face)
}

/// The face `a` is given to sit on (`face` at the end; inside or outside
/// only), none: not given.
fn given_face(a: &Arrival) -> Option<Face> {
    (a.sits.source == Source::Given)
        .then_some(a.sits.value)
        .flatten()
        .filter(|f| matches!(f, Face::Inside | Face::Outside))
}

fn flange_of(a: &Arrival, host: &Arrival, along: bool, other: bool) -> Option<HostFlange> {
    let p = a.profile.as_ref()?;
    p.angle?;
    let q = host.profile.as_ref()?;
    // (L16) The angle as the joint details choose it (the face given at
    // the end taken into account, as [`member_seat`] does).
    let (c, _) = facing(a, q, given_face(a), true)?;
    let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
    let across = if along {
        // The flange along y has its normal along z, and the other way
        // (`other`: the other flange).
        if (dot(a.direction, c.ez).abs() <= dot(a.direction, c.ey).abs()) != other {
            c.ey
        } else {
            c.ez
        }
    } else {
        c.flange(nb)
    };
    let other = if dot(across, c.ey).abs() > 0.5 {
        c.ez
    } else {
        c.ey
    };
    let heel = add(host.offset, c.heel);
    // Its width: the farthest corner of the host's steel along it within
    // the angle's thickness of its face.
    let mut width: f64 = 0.0;
    for piece in q.pieces() {
        for pt in piece {
            let x = sub(
                add(scale(q.axes[1], pt[0]), scale(q.axes[2], pt[1])),
                c.heel,
            );
            if dot(x, other).abs() <= c.t + 1e-6 {
                width = width.max(dot(x, across));
            }
        }
    }
    // (J6, 2026-11-20) A built-up member's angle: the section's root
    // radius (before: none — a nut could sit on its fillet).
    let r = q
        .angle
        .map(|g| g.r)
        .or_else(|| q.part_angles.first().map(|g| g.r))
        .unwrap_or(0.0);
    (width > 0.0).then_some(HostFlange {
        heel,
        across,
        out: scale(other, -1.0),
        width,
        t: c.t,
        r,
    })
}

/// Where a plate between a built-up member's angles lies for end `a` (O44
/// L15, [`between_corner`]).
#[derive(Debug, Clone, Copy, PartialEq)]
struct BetweenSeat {
    /// The angle whose back the plate lies on.
    corner: Corner,
    /// From that back to the next angle's across the gap (the plate's
    /// thickness), m.
    gap: f64,
    /// That angle's leg lies straight across the gap from this one's (two
    /// angles back to back): a bolt through the plate passes through both.
    through: bool,
}

/// The angle of the built-up section `q` on whose back a plate between its
/// angles would lie for end `a` (O44 L15): its leg that `a`'s leg bolted
/// lies flat on (within 25°, as [`seat_on`]) has its back — its outer face,
/// away from the angle's other leg — towards another angle of `q` across
/// a gap, and `a`'s outstanding leg points out of that back, across the
/// gap: `a` then lies on the plate's far face, in the plane of that other
/// angle's back. The other angle: its leg flat like this one's, its other
/// leg pointing on away from the gap (its steel wholly beyond the gap), the
/// nearest such. Of several such angles (four in a cross), one `a` does not
/// leave away from (along its leg from the heel), then the one moving `a`
/// least, then the first. None: no such angle (a single angle, no gap, or
/// `a` turned the other way).
fn between_corner(a: &Arrival, q: &Profile) -> Option<BetweenSeat> {
    let p = a.profile.as_ref()?;
    let g = p.angle?;
    if q.angle.is_some() {
        return None;
    }
    let list = corners(q, true);
    if list.len() < 2 {
        return None;
    }
    let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
    let flat = 25f64.to_radians().cos();
    let other_of = |c: &Corner, across: [f64; 3]| {
        if dot(across, c.ey).abs() > 0.5 {
            c.ez
        } else {
            c.ey
        }
    };
    let mut best: Option<((bool, i64, usize), BetweenSeat)> = None;
    for (i, c) in list.iter().enumerate() {
        let across = c.flange(nb);
        let out = scale(other_of(c, across), -1.0);
        if dot(nb, out) < flat {
            continue;
        }
        let mut found: Option<(f64, bool)> = None;
        for (k, d) in list.iter().enumerate() {
            if k == i {
                continue;
            }
            let off = sub(d.heel, c.heel);
            let gap = dot(off, out);
            let d_par = d.flange(nb);
            if gap <= 1e-6 || dot(other_of(d, d_par), out) < 0.99 || dot(d_par, across).abs() < 0.99
            {
                continue;
            }
            let through = dot(d_par, across) > 0.0 && dot(off, across).abs() < 1e-4;
            if found.is_none_or(|(g0, _)| gap < g0 - 1e-9) {
                found = Some((gap, through));
            }
        }
        let Some((gap, through)) = found else {
            continue;
        };
        let away = dot(a.direction, across) <= 1e-6;
        let moved = seat_on(a, p, g, c, Some(Face::Outside))
            .map_or(i64::MAX, |m| (norm(m.offset) * 1e6).round() as i64);
        let key = (away, moved, i);
        if best.as_ref().is_none_or(|(k0, _)| key < *k0) {
            best = Some((
                key,
                BetweenSeat {
                    corner: *c,
                    gap,
                    through,
                },
            ));
        }
    }
    best.map(|x| x.1)
}

/// [`HostFlange`] of the angle of built-up `host` whose back a plate
/// between its angles lies on for `a` ([`between_corner`]; its `out` across
/// the gap), with the gap (m) and whether the other angle's leg lies
/// straight across it (O44 L15).
pub(crate) fn host_flange_between(a: &Arrival, host: &Arrival) -> Option<(HostFlange, f64, bool)> {
    let p = a.profile.as_ref()?;
    let q = host.profile.as_ref()?;
    let b = between_corner(a, q)?;
    let c = b.corner;
    let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
    let across = c.flange(nb);
    let other = if dot(across, c.ey).abs() > 0.5 {
        c.ez
    } else {
        c.ey
    };
    let mut width: f64 = 0.0;
    for piece in q.pieces() {
        for pt in piece {
            let x = sub(
                add(scale(q.axes[1], pt[0]), scale(q.axes[2], pt[1])),
                c.heel,
            );
            if dot(x, other).abs() <= c.t + 1e-6 {
                width = width.max(dot(x, across));
            }
        }
    }
    let r = q.part_angles.first().map_or(0.0, |g| g.r);
    (width > 0.0).then_some((
        HostFlange {
            heel: add(host.offset, c.heel),
            across,
            out: scale(other, -1.0),
            width,
            t: c.t,
            r,
        },
        b.gap,
        b.through,
    ))
}

/// The shift seating `a` on the back of built-up member `host`'s angle a
/// plate between its angles lies on ([`between_corner`]; `a`'s outer face
/// there, the plate's thickness still to add), where that member is drawn
/// (as [`member_seat`]). None: no such angle.
fn between_seat(a: &Arrival, all: &[Arrival], host: &str) -> Option<[f64; 3]> {
    let h = all.iter().find(|b| b.member == host)?;
    let q = h.profile.as_ref()?;
    let p = a.profile.as_ref()?;
    let g = p.angle?;
    let c = between_corner(a, q)?.corner;
    let mut s = seat_on(a, p, g, &c, Some(Face::Outside))?;
    if h.onto.value.as_deref() != Some(a.member.as_str()) {
        let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
        s.offset = add(s.offset, scale(nb, dot(h.offset, nb)));
    }
    Some(s.offset)
}

/// Where `a`'s steel must stop so it fits, m from the work point: its leg
/// bolted lies on the flange of the angle it bolts onto, so its end stays
/// on that flange's side of the other angle's heel (where its outstanding
/// leg stands) — in the face they bolt in. Onto a built-up member: against
/// the angle of it facing `a` ([`facing`], on the face `given`), so it
/// stops short of that angle's heel and of the gap behind it. At most
/// half its length. None: it bolts onto no angle, runs in line with it,
/// or is no angle.
fn fit_cut(a: &Arrival, all: &[Arrival], given: Option<Face>) -> Option<f64> {
    let p = a.profile.as_ref()?;
    let g = p.angle?;
    let o = a
        .onto
        .value
        .as_ref()
        .and_then(|o| all.iter().find(|b| &b.member == o))?;
    let q = o.profile.as_ref()?;
    let (c, seat) = facing(a, q, given.filter(|f| *f != Face::Nested), true)?;
    // A splice (in line): no cut.
    if angle_between(a.direction, o.direction) < 20.0 {
        return None;
    }
    let nb = if a.leg_y { p.axes[2] } else { p.axes[1] };
    let across = if a.leg_y { p.axes[1] } else { p.axes[2] };
    let w = if a.leg_y { g.b } else { g.h };
    // The onto angle's leg flat against ours (its normal most nearly
    // ours) and the direction across it, from its heel to its toe.
    let flange = c.flange(nb);
    // On the inner face of a built-up member's angle: short of that
    // angle's other leg too (its thickness from the heel; a single
    // angle's as before).
    let inside = q.angle.is_none() && seat.is_some_and(|s| s.face == Face::Inside);
    let heel_o = add(c.heel, scale(flange, if inside { c.t } else { 0.0 }));
    let heel = add(
        add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1])),
        scale(a.shift.1.unwrap_or([0.0; 3]), a.shift.0),
    );
    let rate = dot(a.direction, flange);
    if rate <= 1e-6 {
        return None;
    }
    // Each edge of our leg bolted (heel, toe): how far along it before it
    // is on the flange's side of the other's heel.
    let need = [heel, add(heel, scale(across, w))]
        .iter()
        .map(|e| -dot(sub(*e, heel_o), flange) / rate)
        .fold(0.0, f64::max);
    Some(need.min(a.length / 2.0))
}

/// How far a plate's edge keeps from the bolts of `a` (onto it): the
/// code's minimum end distance along the member and edge distance across
/// it (`member_view::rules_in`, worked out with the plate's thickness and
/// steel, the member end's force and bolts); where no code gives any, the
/// structure's default minimums (third round, 2026-11-18: "default
/// minimum, assumed, not a code's"); no bolts of known diameter: the end's
/// own end and edge distances, else 1.5 bolt diameters of an M16
/// (assumed). With the words for the panel.
fn keep(
    a: &Arrival,
    rules: &dyn Fn(&Arrival) -> Option<ohl_structures_fe::bolt_rules::BoltRules>,
) -> (Keep, String) {
    if let Some(r) = rules(a) {
        return (
            Keep {
                along: r.end,
                across: r.edge,
            },
            format!(
                "{}: end ≥ {:.0} mm, edge ≥ {:.0} mm ({}{} {}, {}; in the plate)",
                a.member,
                r.end * 1000.0,
                r.edge * 1000.0,
                r.code,
                if r.assumed.is_some() { ":" } else { "" },
                r.clauses[0],
                r.clauses[2]
            ),
        );
    }
    let d = a.bolts.value.as_ref().map_or(0.016, |b| b.diameter);
    let pick = |v: &Valued<f64>| match v.value {
        Some(x) if v.known() => (x, v.source.words()),
        _ => (1.5 * d, "assumed: 1.5 bolt diameters"),
    };
    let (along, from_along) = pick(&a.end_distance);
    let (across, from_across) = pick(&a.edge_distance);
    (
        Keep { along, across },
        format!(
            "{}: end {:.0} mm ({from_along}), edge {:.0} mm ({from_across}) — the capacity \
             method gives no minimums",
            a.member,
            along * 1000.0,
            across * 1000.0
        ),
    )
}

/// The directions a bolt of `a` keeps its distances in, in the plate's
/// plane: along the member and across it.
pub(crate) fn keep_axes(a: &Arrival) -> ([f64; 3], [f64; 3]) {
    let n = a.bolt_axis;
    let along = sub(a.direction, scale(n, dot(a.direction, n)));
    let along = scale(along, 1.0 / norm(along).max(1e-12));
    (along, cross(n, along))
}

/// The points round a bolt at `p` that a plate's outline must enclose:
/// an ellipse of half-axes `k.along` (along the member) and `k.across`,
/// as a polygon drawn round it (never inside it).
fn keep_ring(p: [f64; 3], axes: ([f64; 3], [f64; 3]), k: Keep) -> Vec<[f64; 3]> {
    const N: usize = 16;
    let grow = 1.0 / (std::f64::consts::PI / N as f64).cos();
    (0..N)
        .map(|i| {
            let t = i as f64 * std::f64::consts::TAU / N as f64;
            add(
                p,
                add(
                    scale(axes.0, k.along * grow * t.cos()),
                    scale(axes.1, k.across * grow * t.sin()),
                ),
            )
        })
        .collect()
}

/// The bolts of the arrivals onto a plate nearer its outline `outline`
/// (its plane's) than they must keep, in words; one outside it too.
fn bolts_near_edge(outline: &[[f64; 3]], onto: &[(&Arrival, Keep)], id: &str) -> Vec<String> {
    if outline.len() < 3 {
        return Vec::new();
    }
    // Its plane by Newell's method over all its corners (L9: before, its
    // first three, which may lie in a line).
    let Some(n) = crate::welds::polygon_normal(outline) else {
        return Vec::new();
    };
    let u = scale(
        sub(outline[1], outline[0]),
        1.0 / norm(sub(outline[1], outline[0])),
    );
    let v = cross(n, u);
    let flat = |q: [f64; 3]| {
        let d = sub(q, outline[0]);
        [dot(d, u), dot(d, v)]
    };
    let poly: Vec<[f64; 2]> = outline.iter().map(|q| flat(*q)).collect();
    // Counter-clockwise or not: the inside is on the side of the area's sign.
    let area: f64 = (0..poly.len())
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let notched = crate::notch::notched(&poly);
    let mut out = Vec::new();
    for (a, k) in onto {
        let (ax, cx) = keep_axes(a);
        let (ax, cx) = (flat(add(outline[0], ax)), flat(add(outline[0], cx)));
        for (i, p) in a.bolt_points.iter().enumerate() {
            let q = flat(*p);
            let mut worst: Option<(f64, f64)> = None;
            for e in 0..poly.len() {
                let (s, t) = (poly[e], poly[(e + 1) % poly.len()]);
                let d = [t[0] - s[0], t[1] - s[1]];
                let l = d[0].hypot(d[1]);
                if l < 1e-12 {
                    continue;
                }
                // The inward normal; the distance inside along it.
                let inward = [-d[1] / l * sign, d[0] / l * sign];
                let mut dist = (q[0] - s[0]) * inward[0] + (q[1] - s[1]) * inward[1];
                // The ellipse's reach towards the edge.
                let mut need = (k.along * (ax[0] * inward[0] + ax[1] * inward[1]))
                    .hypot(k.across * (cx[0] * inward[0] + cx[1] * inward[1]));
                // (O44 L34, question 41 (a)) A notched outline: to the
                // edge itself, not to its line (a notch's short edge
                // would else be taken to run on past the bolts) — its
                // nearest point, the ellipse's reach towards that point.
                if notched {
                    let along =
                        (((q[0] - s[0]) * d[0] + (q[1] - s[1]) * d[1]) / (l * l)).clamp(0.0, 1.0);
                    let near = [s[0] + d[0] * along, s[1] + d[1] * along];
                    let w = [near[0] - q[0], near[1] - q[1]];
                    let far = w[0].hypot(w[1]);
                    if far > 1e-9 {
                        let w = [w[0] / far, w[1] / far];
                        need = (k.along * (ax[0] * w[0] + ax[1] * w[1]))
                            .hypot(k.across * (cx[0] * w[0] + cx[1] * w[1]));
                    }
                    dist = if crate::notch::inside(&poly, q) {
                        far
                    } else {
                        -far
                    };
                }
                if worst.is_none_or(|w| dist - need < w.0 - w.1) {
                    worst = Some((dist, need));
                }
            }
            if let Some((dist, need)) = worst
                && dist < need - 5e-4
            {
                out.push(if dist < 0.0 {
                    format!("plate {id}: bolt {} of {} lies outside it", i + 1, a.member)
                } else {
                    format!(
                        "plate {id}: bolt {} of {} is {:.0} mm from its edge, {:.0} mm needed",
                        i + 1,
                        a.member,
                        dist * 1000.0,
                        need * 1000.0
                    )
                });
            }
        }
    }
    out
}

/// A plate's detail: its outline given (the bolts too near its edge said),
/// else round the bolts onto it — each kept the code's end and edge
/// distances from its edge ([`keep`]) — the legs bolted and the corner it
/// lies on, in the plane of the bolts. `short` (L2's follow-up,
/// 2026-11-20, the layout's `short` mark): not round the work point — each
/// member's leg from where it crosses the flange's toe (or its first bolt
/// less its end distance, the nearer the joint, not before the work point)
/// to its last bolt plus it, its bolts' distances, and the flange under
/// them.
fn plate(
    p: &ohl_structures::connections::TypePlate,
    joint: [f64; 3],
    arrivals: &[Arrival],
    seat: Option<&PlateSeat>,
    rules: &dyn Fn(&Arrival) -> Option<ohl_structures_fe::bolt_rules::BoltRules>,
    short: bool,
) -> PlateDetail {
    let gathered = bolted_onto(arrivals, &p.id);
    let mut onto: Vec<&Arrival> = gathered.iter().map(|a| a.as_ref()).collect();
    // (L11) Both faces used: the members on its front first (its plane and
    // which way it is drawn through its thickness are theirs).
    if let Some(s) = seat.filter(|s| !s.back.is_empty()) {
        onto.sort_by_key(|a| s.back.contains(&a.member));
    }
    let mut members: Vec<String> = Vec::new();
    for a in &onto {
        if !members.contains(&a.member) {
            members.push(a.member.clone());
        }
    }
    let kept: Vec<(&Arrival, Keep, String)> = onto
        .iter()
        .filter(|a| !a.bolt_points.is_empty())
        .map(|a| {
            let (k, w) = keep(a, rules);
            (*a, k, w)
        })
        .collect();
    let edges: Vec<String> = kept.iter().map(|x| x.2.clone()).collect();
    let keeps: Vec<(&Arrival, Keep)> = kept.iter().map(|x| (x.0, x.1)).collect();
    let on_leg = seat.and_then(|s| s.leg.clone());
    if !p.outline.is_empty() {
        let outline: Vec<[f64; 3]> = p.outline.iter().map(|q| q.map(|v| v.si())).collect();
        let notes = bolts_near_edge(&outline, &keeps, &p.id);
        let through = through_of(&outline, &onto);
        return PlateDetail {
            id: p.id.clone(),
            thickness: p.thickness.si(),
            material: p.material.clone(),
            outline,
            outline_given: true,
            through,
            members,
            welded_to: Vec::new(),
            assembly: vec![p.id.clone()],
            welds: Vec::new(),
            leg: on_leg,
            edges,
            notes,
            leg_bolts: None,
            also_bolts: None,
            bend: None,
            held_by: held_by_of(p),
            between: seat.is_some_and(|s| s.between),
            paired: None,
        };
    }
    // Nothing bolted onto it and no outline given: nothing to draw it
    // round (before 2026-11-04 a small disc round the work point, inside
    // the leg's steel, so it never showed). No bolt's grip takes it: a
    // grip takes only the plate its member end bolts onto ([`grip`]).
    if onto.is_empty() {
        return PlateDetail {
            id: p.id.clone(),
            thickness: p.thickness.si(),
            material: p.material.clone(),
            outline: Vec::new(),
            outline_given: false,
            through: None,
            members,
            welded_to: Vec::new(),
            assembly: vec![p.id.clone()],
            welds: Vec::new(),
            leg: on_leg,
            edges,
            notes: vec![format!("{}: {NO_OUTLINE}", p.id)],
            leg_bolts: None,
            also_bolts: None,
            bend: None,
            held_by: held_by_of(p),
            between: seat.is_some_and(|s| s.between),
            paired: None,
        };
    }
    // Its shape (decided 2026-11-02: "use the corner width it's bolted onto
    // and try to keep hidden in the shape of the corner … fitting"): each
    // member's leg bolted over its bolts (from its first bolt less its end
    // distance to its last plus it), and the joint's leg — the corner —
    // over its own width as far along it as those reach; the plate the
    // hull of them, in the face of the bolts (the exports lay it there too).
    let leg = seat
        .and_then(|s| s.leg.as_ref())
        .and_then(|l| arrivals.iter().find(|a| &a.member == l));
    // The corner's flange under the plate (its normal along the bolts'):
    // its heel, across it and its width.
    let flange = leg.and_then(|l| {
        let p = l.profile.as_ref()?;
        // (J6, 2026-11-20) On a built-up member given (`on`): the flange of
        // its angle facing the members.
        let Some(g) = p.angle else {
            let a = onto.first().filter(|_| seat.is_some_and(|s| s.on_given))?;
            // (L15) Between its angles: the back of the angle facing the gap.
            let f = if seat.is_some_and(|s| s.between) {
                host_flange_between(a, l)?.0
            } else {
                host_flange(a, l)?
            };
            return Some((l, add(joint, f.heel), (f.across, f.width)));
        };
        let n = onto.first().map_or([0.0, 0.0, 1.0], |a| a.bolt_axis);
        let across = if dot(p.axes[2], n).abs() >= dot(p.axes[1], n).abs() {
            (p.axes[1], g.b)
        } else {
            (p.axes[2], g.h)
        };
        let heel = add(
            add(joint, l.offset),
            add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1])),
        );
        Some((l, heel, across))
    });
    // (L2's follow-up) Stopping short of the work point: each leg from
    // where it crosses the flange's toe — the plate spans the free part
    // between the flange and the bolts.
    let toe = flange
        .filter(|_| short)
        .map(|(_, heel, across)| (heel, across.0, across.1));
    let mut pts = if toe.is_some() {
        Vec::new()
    } else {
        vec![joint]
    };
    for a in &onto {
        pts.extend(leg_strip(a, joint, toe));
        if a.bolt_points.is_empty() {
            pts.push(add(joint, scale(a.direction, 0.15)));
        }
    }
    // Every bolt with the distances it keeps from the plate's edge.
    for (a, k) in &keeps {
        let axes = keep_axes(a);
        for q in &a.bolt_points {
            pts.extend(keep_ring(*q, axes, *k));
        }
    }
    if let Some((l, heel, across)) = flange {
        // The corner's flange lying under the plate, from its heel across
        // its width, over the stretch along the leg the members' strips
        // reach (both ways from the joint; stopping short: only as far as
        // they reach).
        let from = if toe.is_some() {
            (f64::INFINITY, f64::NEG_INFINITY)
        } else {
            (0.0f64, 0.0f64)
        };
        let reach = pts
            .iter()
            .map(|q| dot(sub(*q, joint), l.direction))
            .fold(from, |(lo, hi), s| (lo.min(s), hi.max(s)));
        for s in [reach.0, reach.1].into_iter().filter(|s| s.is_finite()) {
            let base = add(heel, scale(l.direction, s));
            pts.push(base);
            pts.push(add(base, scale(across.0, across.1)));
        }
    }
    // (L10, L9's question 6) On a single angle's flange with every member
    // on it lying within the flatness allowed ([`FLAT_OFF`]) of that
    // flange: in the flange's plane — its face against the flange's face
    // the members lie over, the members' face a plate's thickness out.
    // Before (and otherwise): in the plane of its first member's leg, up to
    // that flatness off the flange, so that the other members' heads and
    // nuts ran into it where they lie off that leg the other way.
    let flange_plane = flange.and_then(|(l, heel, across)| {
        let p = l.profile.as_ref()?;
        // (L15) Between a built-up member's angles: in the gap, whatever
        // the members on it lie off its back within the flatness allowed —
        // its face against the back it lies on, its members' face its
        // thickness out (the other angle's back).
        if seat.is_some_and(|s| s.between) {
            let (f, _, _) = onto.first().and_then(|a| host_flange_between(a, l))?;
            let first = onto.iter().find_map(|a| a.bolt_points.first().copied())?;
            let face = dot(heel, f.out) + seat.map_or(0.0, |s| s.thickness);
            return Some((add(first, scale(f.out, face - dot(first, f.out))), f.out));
        }
        let g = p.angle?;
        let nl = if dot(across.0, p.axes[1]) > 0.5 {
            p.axes[2]
        } else {
            p.axes[1]
        };
        let flat = FLAT_OFF.to_radians().cos() - 1e-9;
        let bolted: Vec<&&Arrival> = onto.iter().filter(|a| !a.bolt_points.is_empty()).collect();
        if bolted.is_empty() || bolted.iter().any(|a| dot(a.bolt_axis, nl).abs() < flat) {
            return None;
        }
        let first = bolted[0].bolt_points[0];
        let h = dot(heel, nl);
        let face = if dot(first, nl) - h <= g.t / 2.0 {
            h - seat.map_or(0.0, |s| s.thickness)
        } else {
            h + g.t + seat.map_or(0.0, |s| s.thickness)
        };
        Some((add(first, scale(nl, face - dot(first, nl))), nl))
    });
    let outline = match (
        flange_plane,
        onto.iter()
            .find_map(|a| a.bolt_points.first().map(|q| (*q, a))),
    ) {
        (Some((at, n)), Some(_)) => face_hull(&pts, at, n, onto[0].direction, 0.0),
        (None, Some((at, a))) => face_hull(&pts, at, a.bolt_axis, onto[0].direction, 0.0),
        (_, None) => hull_around(&pts, joint, &onto, 0.03),
    };
    // Kept by construction; said should the bolts' planes differ.
    let notes = bolts_near_edge(&outline, &keeps, &p.id);
    let through = through_of(&outline, &onto);
    PlateDetail {
        id: p.id.clone(),
        thickness: p.thickness.si(),
        material: p.material.clone(),
        outline,
        outline_given: false,
        through,
        members,
        welded_to: Vec::new(),
        assembly: vec![p.id.clone()],
        welds: Vec::new(),
        leg: on_leg,
        edges,
        notes,
        leg_bolts: None,
        also_bolts: None,
        bend: None,
        held_by: held_by_of(p),
        between: seat.is_some_and(|s| s.between),
        paired: None,
    }
}

/// The member whose own end bolts hold plate `p` (`held_by`, structure
/// file version 24, L14): named, and its end at the plate's joint bolted
/// onto it — the joint checks take its bolts on the plate as the plate's
/// holding bolts.
fn held_by_of(p: &ohl_structures::connections::TypePlate) -> Option<String> {
    p.held_by.clone()
}

/// The leg's member end at a joint as a plate's own bolts onto it `lb`
/// (`[plate.leg_bolts]`, 2026-11-19; L20 `[plate.also_bolts]` alike) bolt
/// it onto the plate `d` (`p` in the file, at `joint`): `all`'s end of the
/// member, bolted onto the plate
/// by those bolts — each where it is, along the member from the work point
/// and across the flange from the heel, through the flange the plate lies
/// on (given as the long or short leg, else the one whose face is the
/// plate's). An error in words where it cannot be: the member not at the
/// joint, not an angle, no bolts.
pub(crate) fn plate_leg_arrival(
    p: &ohl_structures::connections::TypePlate,
    lb: &ohl_structures::connections::PlateLegBolts,
    joint: [f64; 3],
    all: &[Arrival],
    d: &PlateDetail,
    bolts: &ohl_structures::bolts::BoltLibrary,
) -> Result<Arrival, String> {
    let a = all.iter().find(|a| a.member == lb.member).ok_or_else(|| {
        format!(
            "plate {}: its bolts onto the leg name {}, which does not meet at the joint",
            p.id, lb.member
        )
    })?;
    let prof = a.profile.as_ref().ok_or_else(|| {
        format!(
            "plate {}: its bolts onto {}: no profile (level 3 needed)",
            p.id, lb.member
        )
    })?;
    // (L15) A plate between the angles of the built-up member it is on:
    // its bolts through the back of the angle it lies on (and the angle
    // across the gap, where one lies straight across).
    let between = if prof.angle.is_none() && d.between {
        let x = all
            .iter()
            .filter(|x| x.onto.value.as_deref() == Some(p.id.as_str()))
            .find_map(|x| host_flange_between(x, a))
            .ok_or_else(|| {
                format!(
                    "plate {}: its bolts onto {}: no member on it lies across a gap between \
                     its angles",
                    p.id, lb.member
                )
            })?;
        Some(x)
    } else {
        None
    };
    // (L34, decision 31) A plate on the outer face of an angle of the
    // built-up member it is on (`on`), not between its angles: its bolts
    // through the flange of the angle the plate lies on — the one facing
    // the first member on the plate, as the plate itself is drawn.
    let on_angle = if prof.angle.is_none()
        && !d.between
        && !prof.part_angles.is_empty()
        && p.on.as_deref() == Some(lb.member.as_str())
    {
        all.iter()
            .find(|x| x.onto.value.as_deref() == Some(p.id.as_str()))
            .and_then(|x| host_flange(x, a))
    } else {
        None
    };
    // (L34, question 50 (a); structure file version 36) The angle of the
    // built-up member the bolts name (`angle`, from 1): that angle's flange
    // — the one given (`leg`, by that angle's own legs), else the one whose
    // normal is the plate's —, whatever members the plate carries (a bent
    // plate's flat on that angle's other leg carries none).
    let named = match lb.angle {
        Some(k) if k >= 1 && prof.angle.is_none() && !prof.part_angles.is_empty() => {
            let (c, pg) = part_angle(prof, k as usize - 1).ok_or_else(|| {
                format!(
                    "plate {}: its bolts onto {} name angle {k}, which {} has not",
                    p.id, lb.member, lb.member
                )
            })?;
            let normal = all
                .iter()
                .find(|x| {
                    x.onto.value.as_deref() == Some(p.id.as_str()) && !x.bolt_points.is_empty()
                })
                .map(|x| x.bolt_axis)
                .or(d.through);
            let along = match lb.leg {
                Some(BoltedLeg::Long) => pg.b >= pg.h,
                Some(BoltedLeg::Short) => pg.b < pg.h,
                _ => normal.is_none_or(|n| dot(c.ez, n).abs() >= dot(c.ey, n).abs()),
            };
            let (across, other, width) = if along {
                (c.ey, c.ez, pg.b)
            } else {
                (c.ez, c.ey, pg.h)
            };
            Some(HostFlange {
                heel: add(a.offset, c.heel),
                across,
                out: scale(other, -1.0),
                width,
                t: c.t,
                r: pg.r,
            })
        }
        _ => None,
    };
    // The flange of a built-up member's angle the bolts pass through.
    let flange = named
        .as_ref()
        .or(between.as_ref().map(|b| &b.0))
        .or(on_angle.as_ref());
    let g = match (prof.angle, flange) {
        (Some(g), _) => g,
        (None, Some(f)) => Angle {
            heel: [0.0; 2],
            b: f.width,
            h: f.width,
            t: f.t,
            r: f.r,
        },
        (None, None) => {
            return Err(format!(
                "plate {}: its bolts onto {}: not an angle",
                p.id, lb.member
            ));
        }
    };
    if lb.bolt_points.is_empty() {
        return Err(format!(
            "plate {}: its bolts onto {} have no places (bolt_points)",
            p.id, lb.member
        ));
    }
    let (ey, ez) = (prof.axes[1], prof.axes[2]);
    let given = lb
        .leg
        .filter(|l| matches!(l, BoltedLeg::Long | BoltedLeg::Short));
    // The plate's normal: the bolts' axis of a member end bolted onto it,
    // else its outline's.
    let normal = all
        .iter()
        .find(|x| x.onto.value.as_deref() == Some(p.id.as_str()) && !x.bolt_points.is_empty())
        .map(|x| x.bolt_axis)
        .or(d.through);
    let along_y = match (flange, given, normal) {
        // (L15) The back of the angle the plate lies on; (L34) the flange
        // of the angle of a built-up member it lies on.
        (Some(f), _, _) => dot(f.across, ey).abs() > 0.5,
        (None, Some(l), _) => along_y(g, Some(l)),
        // The flange whose normal is the plate's.
        (None, None, Some(n)) => dot(ez, n).abs() >= dot(ey, n).abs(),
        (None, None, None) => along_y(g, None),
    };
    let leg = match given.filter(|_| named.is_some()) {
        // (Question 50 (a)) The named angle's leg as given.
        Some(l) => l,
        None if along_y == (g.b >= g.h) => BoltedLeg::Long,
        None => BoltedLeg::Short,
    };
    let base = add(joint, a.offset);
    let at = |s: f64, across: f64| {
        if let Some(f) = flange {
            // (L15) Across the back from its heel, on that back; (L34)
            // across the flange of a built-up member's angle from its heel.
            return add(
                add(joint, f.heel),
                add(scale(a.direction, s), scale(f.across, across)),
            );
        }
        let (y, z) = if along_y {
            (g.heel[0] + across, g.heel[1])
        } else {
            (g.heel[0], g.heel[1] + across)
        };
        let mut q = base;
        for k in 0..3 {
            q[k] += a.direction[k] * s + ey[k] * y + ez[k] * z;
        }
        q
    };
    let flat: Vec<[f64; 2]> = lb
        .bolt_points
        .iter()
        .map(|q| [q[0].si(), q[1].si()])
        .collect();
    // (O44 L34, 2026-12-04) The plate on the flange's **inner** face
    // (its plane, at the first bolt, beyond the flange from its outer
    // face): its bolts are drawn where it lies — on the face between
    // flange and plate, their axis out through the flange, so the head
    // on the flange's outer face and the nut over the plate
    // ([`held_inner`]). On the outer face (and on a built-up member's
    // angle): from the outer face, the head inside the angle.
    let out_in = if along_y { ez } else { ey };
    let inner = flange.is_none()
        && flat
            .first()
            .zip(d.outline.first())
            .zip(crate::welds::polygon_normal(&d.outline))
            .is_some_and(|((b, q), n)| {
                let across = dot(n, out_in);
                across.abs() > 0.5 && dot(sub(*q, at(b[0], b[1])), n) / across > g.t / 2.0
            });
    let b = &lb.bolts;
    let lib = b.bolt.as_deref().and_then(|id| bolts.get(id));
    let mut notes = Vec::new();
    if let (Some(id), None) = (&b.bolt, lib) {
        notes.push(format!("bolt {id}: in no bolt library"));
    }
    let diameter = b
        .diameter
        .map(|x| x.si())
        .or(lib.map(|l| l.diameter.si()))
        .ok_or_else(|| {
            format!(
                "plate {}: its bolts onto {}: no diameter (nor a library bolt)",
                p.id, lb.member
            )
        })?;
    let set = BoltSet {
        count: flat.len() as u32,
        diameter,
        hole: b
            .hole
            .map(|h| h.si())
            .or(lib.and_then(|l| l.hole.map(|h| h.si()))),
        grade: b.grade.clone().or(lib.and_then(|l| l.grade.clone())),
        bolt: b.bolt.clone(),
        drawn: lib.map_or([None; 3], |l| l.drawn()),
    };
    Ok(Arrival {
        onto: Valued::of(p.id.clone(), Source::Given),
        kind: Valued::of(ConnectionKind::Bolted, Source::Given),
        leg: Valued::of(
            leg,
            if given.is_some() {
                Source::Given
            } else {
                Source::WorkedOut
            },
        ),
        bolts: Valued::of(set, Source::Given),
        // (L15) Between two angles back to back: through the plate and both
        // angles, two shear planes (unless given).
        // (O49 stage 1b) The rule the member check takes too.
        planes: match (b.shear_planes, &between) {
            (Some(n), _) => (Valued::of(n.max(1), Source::Given), None),
            (None, Some((_, _, across))) => {
                let (n, why) = ohl_structures_fe::member_ends::planes_between_angles(*across);
                (Valued::of(n, Source::WorkedOut), Some(why.to_owned()))
            }
            (None, None) => (Valued::of(1, Source::Given), None),
        },
        bolt_points: flat
            .iter()
            .map(|q| {
                let on_outer = at(q[0], q[1]);
                if inner {
                    add(on_outer, scale(out_in, g.t))
                } else {
                    on_outer
                }
            })
            .collect(),
        bolt_axis: match flange {
            Some(f) => scale(f.out, -1.0),
            None if inner => scale(out_in, -1.0),
            None => out_in,
        },
        grip: match (&between, &on_angle) {
            (Some((f, _, true)), _) => [f.t, p.thickness.si() + f.t],
            (None, Some(f)) => [f.t, p.thickness.si()],
            _ => [g.t, p.thickness.si()],
        },
        leg_y: along_y,
        bolt_flat: flat,
        other_points: Vec::new(),
        other_flat: Vec::new(),
        other_onto: None,
        continuous: None,
        misfit: false,
        notes,
        problems: Vec::new(),
        ..a.clone()
    })
}

/// Whether `l`, a plate's own bolts onto a member
/// ([`PlateDetail::holding_ends`]), are those of a plate on the **inner
/// face** of that member's flange (O44 L34, 2026-12-04): their axis then
/// points out through the flange — their places lie on the inner face,
/// between flange and plate (`plate_leg_arrival`). False on the outer
/// face, on a built-up member, or where the member is no angle.
pub(crate) fn held_inner(l: &Arrival) -> bool {
    l.profile
        .as_ref()
        .filter(|p| p.angle.is_some())
        .is_some_and(|p| dot(l.bolt_axis, p.axes[if l.leg_y { 2 } else { 1 }]) < 0.0)
}

/// Where the hole of the bolt at `q` of a plate's own bolts `l` onto a
/// member meets that member's flange's **outer face** — the plane every
/// hole of the flange is compared in (holes overlapping, bolts sharing
/// one hole): `q` itself unless the plate lies on the inner face
/// ([`held_inner`]), then one flange thickness on along the bolts' axis.
pub(crate) fn held_hole(l: &Arrival, q: [f64; 3]) -> [f64; 3] {
    if held_inner(l) {
        add(q, scale(l.bolt_axis, l.grip[0]))
    } else {
        q
    }
}

/// The leg of an angle `a` bolts by, as a splice's covers name it (none:
/// no angle).
pub fn bolted_cover_leg(a: &Arrival) -> Option<CoverLeg> {
    let g = a.profile.as_ref()?.angle?;
    Some(if a.leg_y == (g.b >= g.h) {
        CoverLeg::Long
    } else {
        CoverLeg::Short
    })
}

/// A splice's detail: each cover on its face of the members' leg, its
/// outline given (the bolts too near its edge said) or worked out round
/// the bolts on that leg of the member ends onto it (`rules`: the code's
/// minimums of a member end's bolts in the cover) over the legs' widths
/// near the joint — a leg without bolts: over its member's bolts on the
/// other leg.
fn splice(
    s: &TypeSplice,
    joint: [f64; 3],
    arrivals: &[Arrival],
    rules: &dyn Fn(
        &Arrival,
        &ohl_structures::connections::TypeCover,
    ) -> Option<ohl_structures_fe::bolt_rules::BoltRules>,
) -> SpliceDetail {
    let onto: Vec<&Arrival> = arrivals
        .iter()
        .filter(|a| a.onto.value.as_deref() == Some(s.id.as_str()))
        .collect();
    // (O44 J7: the ends bolted through its outer covers.)
    let through: Vec<&Arrival> = arrivals
        .iter()
        .filter(|a| a.through.as_ref().is_some_and(|(id, _)| *id == s.id))
        .collect();
    let mut notes = Vec::new();
    if s.covers.is_empty() {
        notes.push(format!("splice {}: no covers", s.id));
    }
    for m in &s.members {
        if !onto.iter().any(|a| &a.member == m) {
            notes.push(format!(
                "splice {}: {m} not bolted onto it (its onto)",
                s.id
            ));
        }
    }
    let covers = s
        .covers
        .iter()
        .map(|c| cover(s, c, joint, &onto, &through, rules))
        .collect();
    SpliceDetail {
        id: s.id.clone(),
        members: s.members.clone(),
        bolted: onto.iter().map(|a| a.member.clone()).collect(),
        covers,
        notes,
    }
}

/// A cover `c` of splice `s` ([`splice`]).
fn cover(
    s: &TypeSplice,
    c: &ohl_structures::connections::TypeCover,
    joint: [f64; 3],
    onto: &[&Arrival],
    through: &[&Arrival],
    rules: &dyn Fn(
        &Arrival,
        &ohl_structures::connections::TypeCover,
    ) -> Option<ohl_structures_fe::bolt_rules::BoltRules>,
) -> CoverDetail {
    let label = |c: &ohl_structures::connections::TypeCover| match c.leg {
        Some(l) => format!("{} {} {}", s.id, c.face.as_str(), l.as_str()),
        None => format!("{} {}", s.id, c.face.as_str()),
    };
    let mut notes = Vec::new();
    let mut edges = Vec::new();
    let mut keeps: Vec<(&Arrival, Keep)> = Vec::new();
    // The plane it lies in (a point on its face against the leg, the
    // leg's normal towards the cover's side) and the points it covers.
    let mut plane: Option<([f64; 3], [f64; 3], [f64; 3])> = None;
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for a in onto {
        let Some(p) = a.profile.as_ref() else {
            continue;
        };
        let Some(g) = p.angle else {
            notes.push(format!(
                "{}: {} is no angle — covers drawn on angles only",
                label(c),
                a.member
            ));
            continue;
        };
        // The leg it lies on: along y or z of the member.
        let leg = c.leg.or_else(|| bolted_cover_leg(a));
        let long_y = g.b >= g.h;
        let leg_y = match leg {
            Some(CoverLeg::Long) => long_y,
            Some(CoverLeg::Short) => !long_y,
            None => a.leg_y,
        };
        let (across, w, n) = if leg_y {
            (p.axes[1], g.b, p.axes[2])
        } else {
            (p.axes[2], g.h, p.axes[1])
        };
        let heel = add(
            add(joint, a.offset),
            add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1])),
        );
        // Its face against the leg, and the side it lies on.
        let (on, side) = match c.face {
            CoverFace::Outer => (heel, scale(n, -1.0)),
            CoverFace::Inner => (add(heel, scale(n, g.t)), n),
        };
        if plane.is_none() {
            plane = Some((on, side, a.direction));
        }
        // From the heel across the leg: an inner cover clear of the root
        // fillet.
        let from = match c.face {
            CoverFace::Outer => 0.0,
            CoverFace::Inner => g.t + g.r,
        };
        // Its bolts on that leg (both legs bolted: the other leg's on a
        // cover of the other leg).
        let on_leg = if a.leg_y == leg_y {
            &a.bolt_flat
        } else {
            &a.other_flat
        };
        let mine = !on_leg.is_empty();
        let (k, words) = keep(a, &|x| rules(x, c));
        // (2026-12-24: the stretch of this leg's own bolts, and of the other
        // leg's where it has none; before, the leg bolted first's for both,
        // and 150 mm.)
        let over = [on_leg, &a.bolt_flat, &a.other_flat]
            .into_iter()
            .find(|v| !v.is_empty());
        let (lo, hi) = over.map_or((0.0, 0.15), |v| {
            let along = || v.iter().map(|q| q[0]);
            (
                (along().fold(f64::INFINITY, f64::min) - k.along).max(0.0),
                along().fold(f64::NEG_INFINITY, f64::max) + k.along,
            )
        });
        let at = |s: f64, x: f64| add(add(on, scale(a.direction, s)), scale(across, x));
        for s in [lo, hi] {
            pts.push(at(s, from));
            pts.push(at(s, w));
        }
        if mine {
            edges.push(words);
            keeps.push((a, k));
            // Round each bolt the distances it keeps (across: not past the
            // heel, an inner cover not into the root).
            let mut near_root = false;
            for q in on_leg {
                for i in 0..16 {
                    let t = i as f64 * std::f64::consts::TAU / 16.0;
                    let grow = 1.0 / (std::f64::consts::PI / 16.0).cos();
                    let x = q[1] + k.across * grow * t.sin();
                    if x < from - 1e-9 {
                        near_root |= c.face == CoverFace::Inner;
                    }
                    pts.push(at(q[0] + k.along * grow * t.cos(), x.max(from)));
                }
            }
            if near_root {
                notes.push(format!(
                    "{}: the bolts of {} nearer the root than the cover's edge distance ({:.0} \
                     mm): its edge there is the root fillet's",
                    label(c),
                    a.member,
                    k.across * 1000.0
                ));
            }
        }
    }
    // An outer cover: round the bolts of the ends bolted through it too
    // (O44 J7), each keeping the code's distances in the cover.
    if c.face == CoverFace::Outer {
        for a in through.iter().filter(|a| {
            a.through
                .as_ref()
                .is_some_and(|(_, l)| c.leg.is_none_or(|x| x == *l))
        }) {
            let (k, words) = keep(a, &|x| rules(x, c));
            let axes = keep_axes(a);
            for q in &a.bolt_points {
                pts.extend(keep_ring(*q, axes, k));
            }
            edges.push(words);
            keeps.push((a, k));
        }
    }
    let given: Vec<[f64; 3]> = c.outline.iter().map(|q| q.map(|v| v.si())).collect();
    let outline = if given.len() >= 3 {
        notes.extend(bolts_near_edge(&given, &keeps, &label(c)));
        given
    } else {
        match plane {
            Some((on, side, along)) if pts.len() >= 3 => face_hull(&pts, on, side, along, 0.0),
            _ => {
                notes.push(format!("{}: {NO_OUTLINE}", label(c)));
                Vec::new()
            }
        }
    };
    let through = plane.map(|p| p.1).filter(|_| outline.len() >= 3);
    CoverDetail {
        face: c.face,
        leg: c.leg,
        thickness: c.thickness.si(),
        material: c.material.clone(),
        outline_given: c.outline.len() >= 3,
        outline,
        through,
        edges,
        notes,
    }
}

/// A part: members joined by continuous ends (`kind = "continuous"`), one
/// piece of steel through the joints between them (2026-11-05), for the
/// part lists and exports.
#[derive(Debug, Clone, PartialEq)]
pub struct PartChain {
    /// Its members in order along it.
    pub members: Vec<String>,
    /// The joints it runs on through, between them.
    pub joints: Vec<String>,
    /// Its work lines' length together, m.
    pub length: f64,
    /// Its steel's length: the work length less the cuts at its two ends
    /// (more where a cut is below 0), m.
    pub steel: f64,
}

/// The parts of two members or more joined by continuous ends, in the
/// file's member order of their first member (a member alone is a part of
/// its own and not listed).
pub fn part_chains(d: &JointDetails) -> Vec<PartChain> {
    // Each member's two ends: (joint, the member it runs on into, cut,
    // length).
    type End = (String, Option<String>, f64, f64);
    let mut ends: BTreeMap<&str, [Option<End>; 2]> = BTreeMap::new();
    let mut order: Vec<&str> = Vec::new();
    for j in &d.joints {
        for a in &j.arrivals {
            let e = ends.entry(a.member.as_str()).or_insert_with(|| {
                order.push(a.member.as_str());
                [None, None]
            });
            e[a.end.min(1)] = Some((
                j.id.clone(),
                a.continuous.clone(),
                a.cut.value.unwrap_or(0.0),
                a.length,
            ));
        }
    }
    let next = |m: &str, from: Option<&str>| -> Option<(String, String)> {
        ends.get(m)?.iter().flatten().find_map(|e| {
            let o = e.1.as_deref()?;
            (Some(o) != from).then(|| (o.to_owned(), e.0.clone()))
        })
    };
    let mut done: std::collections::BTreeSet<String> = Default::default();
    let mut out = Vec::new();
    for &m in &order {
        if done.contains(m) {
            continue;
        }
        let linked = ends[m].iter().flatten().filter(|e| e.1.is_some()).count();
        if linked == 0 {
            continue;
        }
        // From one end of the chain (a member running on at one end only),
        // or from here when it closes on itself.
        let mut start = m.to_owned();
        let mut prev: Option<String> = None;
        let mut seen = vec![start.clone()];
        while let Some((o, _)) = next(&start, prev.as_deref()) {
            if seen.contains(&o) {
                break;
            }
            seen.push(o.clone());
            prev = Some(start.clone());
            start = o;
        }
        let mut members = vec![start.clone()];
        let mut joints = Vec::new();
        let mut prev: Option<String> = None;
        let mut cur = start;
        while let Some((o, j)) = next(&cur, prev.as_deref()) {
            if members.contains(&o) {
                break;
            }
            joints.push(j);
            members.push(o.clone());
            prev = Some(cur);
            cur = o;
        }
        let length: f64 = members
            .iter()
            .filter_map(|x| ends.get(x.as_str()))
            .filter_map(|e| e.iter().flatten().next().map(|e| e.3))
            .sum();
        // The cuts at its two free ends.
        let cuts: f64 = members
            .iter()
            .filter_map(|x| ends.get(x.as_str()))
            .flat_map(|e| e.iter().flatten())
            .filter(|e| e.1.is_none())
            .map(|e| e.2)
            .sum();
        // From the end whose member comes first in the file.
        let rank = |x: &String| order.iter().position(|o| *o == x.as_str());
        if members.len() >= 2 && rank(&members[members.len() - 1]) < rank(&members[0]) {
            members.reverse();
            joints.reverse();
        }
        for x in &members {
            done.insert(x.clone());
        }
        if members.len() >= 2 {
            out.push(PartChain {
                members,
                joints,
                length,
                steel: length - cuts,
            });
        }
    }
    out
}

/// What a plate with no member bolted onto it and no outline given says
/// (its row in Joint details, its box).
pub const NO_OUTLINE: &str = "no member bolted onto it: no outline to draw";

/// From a plate's outline through its thickness: its normal, turned away
/// from the members bolted onto it (against their bolts' axis: the heads
/// on the members' side). None: no outline.
fn through_of(outline: &[[f64; 3]], onto: &[&Arrival]) -> Option<[f64; 3]> {
    let n = crate::welds::polygon_normal(outline)?;
    let axis = onto
        .iter()
        .find(|a| !a.bolt_points.is_empty())
        .map(|a| a.bolt_axis);
    Some(match axis {
        Some(ax) if dot(n, ax) > 0.0 => scale(n, -1.0),
        _ => n,
    })
}

/// The corners of `a`'s leg bolted over its bolts: from its first bolt
/// less its end distance to its last plus it (1.5 bolt diameters when not
/// given, for the drawing), across the leg's width (structure's axes).
/// `toe` (a plate stopping short of the work point, L2's follow-up): the
/// flange under the plate (its heel, across it, its width) — the strip then
/// starts where the leg's nearer edge crosses that flange's toe where that
/// is nearer the joint (the plate spans the free part between the flange
/// and the bolts), not before the work point.
fn leg_strip(
    a: &Arrival,
    joint: [f64; 3],
    toe: Option<([f64; 3], [f64; 3], f64)>,
) -> Vec<[f64; 3]> {
    let (Some(p), Some(b)) = (a.profile.as_ref(), a.bolts.value.as_ref()) else {
        return a.bolt_points.clone();
    };
    let Some(g) = p.angle else {
        return a.bolt_points.clone();
    };
    if a.bolt_flat.is_empty() {
        return Vec::new();
    }
    let margin = a.end_distance.value.unwrap_or(1.5 * b.diameter);
    let lo = a
        .bolt_flat
        .iter()
        .map(|q| q[0])
        .fold(f64::INFINITY, f64::min)
        - margin;
    let hi = a
        .bolt_flat
        .iter()
        .map(|q| q[0])
        .fold(f64::NEG_INFINITY, f64::max)
        + margin;
    let (across, w) = if a.leg_y {
        (p.axes[1], g.b)
    } else {
        (p.axes[2], g.h)
    };
    let heel = add(
        add(joint, a.offset),
        add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1])),
    );
    let mut lo = lo;
    if let Some((fh, fa, fw)) = toe {
        let rate = dot(a.direction, fa);
        if rate > 1e-6 {
            for e in [heel, add(heel, scale(across, w))] {
                lo = lo.min((fw - dot(sub(e, fh), fa)) / rate);
            }
        }
    }
    let mut out = Vec::new();
    for s in [lo.max(0.0), hi] {
        let base = add(heel, scale(a.direction, s));
        out.push(base);
        out.push(add(base, scale(across, w)));
    }
    out
}

/// The convex hull of `pts` in the plane through `at` square to `normal`
/// (each point moved along `normal` into it), grown by `margin`; its x
/// along `along` as far as it lies in the plane.
pub(crate) fn face_hull(
    pts: &[[f64; 3]],
    at: [f64; 3],
    normal: [f64; 3],
    along: [f64; 3],
    margin: f64,
) -> Vec<[f64; 3]> {
    let n = normal.map(|v| v / dot(normal, normal).sqrt());
    let mut u = add(along, scale(n, -dot(along, n)));
    if dot(u, u) < 1e-12 {
        u = if n[2].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        u = add(u, scale(n, -dot(u, n)));
    }
    let u = u.map(|v| v / dot(u, u).sqrt());
    let v = cross(n, u);
    let mut grown = Vec::new();
    for p in pts {
        let d = sub(*p, at);
        let (x, y) = (dot(d, u), dot(d, v));
        for k in 0..8 {
            let t = f64::from(k) * std::f64::consts::FRAC_PI_4;
            grown.push([x + margin * t.cos(), y + margin * t.sin()]);
        }
    }
    crate::joint_sheet::hull(grown)
        .into_iter()
        .map(|q| add(add(at, scale(u, q[0])), scale(v, q[1])))
        .collect()
}

/// The convex hull of `pts` in the plane of the first two members' directions
/// through `joint`, grown by `margin`.
fn hull_around(pts: &[[f64; 3]], joint: [f64; 3], onto: &[&Arrival], margin: f64) -> Vec<[f64; 3]> {
    let u = onto.first().map_or([1.0, 0.0, 0.0], |a| a.direction);
    let mut n = onto
        .iter()
        .skip(1)
        .map(|b| cross(u, b.direction))
        .find(|c| norm(*c) > 1e-6)
        .unwrap_or_else(|| {
            cross(
                u,
                if u[2].abs() < 0.9 {
                    [0.0, 0.0, 1.0]
                } else {
                    [1.0, 0.0, 0.0]
                },
            )
        });
    n = scale(n, 1.0 / norm(n));
    let v = cross(n, u);
    let flat: Vec<[f64; 2]> = pts
        .iter()
        .map(|p| {
            let d = sub(*p, joint);
            [dot(d, u), dot(d, v)]
        })
        .collect();
    let mut grown = Vec::new();
    for p in &flat {
        for k in 0..8 {
            let t = k as f64 * std::f64::consts::FRAC_PI_4;
            grown.push([p[0] + margin * t.cos(), p[1] + margin * t.sin()]);
        }
    }
    crate::joint_sheet::hull(grown)
        .into_iter()
        .map(|q| add(joint, add(scale(u, q[0]), scale(v, q[1]))))
        .collect()
}

/// How complete the joint's details are: nothing when no end has any
/// connection data; partly assumed when any end's condition (held, leg,
/// bolts, eccentric, restrained) is assumed or missing at level 3.
fn completeness(arrivals: &[Arrival], level3: bool) -> Completeness {
    let any = arrivals.iter().any(|a| {
        [
            a.leg.source,
            a.bolts.source,
            a.eccentric.source,
            a.restrained.source,
        ]
        .iter()
        .any(|s| matches!(s, Source::Given | Source::Member))
            || a.kind.source == Source::Given
    });
    if !any {
        return Completeness::Nothing;
    }
    let complete = arrivals.iter().filter(|a| !a.modelling).all(|a| {
        let bolted = a.kind.value == Some(ConnectionKind::Bolted);
        a.kind.known()
            && a.eccentric.value.is_none_or(|_| a.eccentric.known())
            && a.restrained.value.is_none_or(|_| a.restrained.known())
            && (!bolted
                || !level3
                || (a.bolts.known() && a.leg.value.is_none_or(|_| a.leg.known())))
    });
    if complete {
        Completeness::Complete
    } else {
        Completeness::PartlyAssumed
    }
}

/// The face a member lies in: level → `plan`; else the axis its direction
/// barely runs along (under 0.35 of its length) with the side its far end
/// is on; else `inside`.
fn face(at: [f64; 3], d: [f64; 3], far: [f64; 3]) -> String {
    if d[2].abs() < 0.2 && (d[0].abs() > 0.2 && d[1].abs() > 0.2) {
        return "plan".into();
    }
    let mid = [(at[0] + far[0]) / 2.0, (at[1] + far[1]) / 2.0];
    let (k, name) = if d[0].abs() < d[1].abs() {
        (0, "x")
    } else {
        (1, "y")
    };
    if d[k].abs() < 0.35 && mid[k].abs() > 0.05 {
        format!("{name}{}", if mid[k] > 0.0 { "+" } else { "-" })
    } else if d[2].abs() < 0.2 {
        "plan".into()
    } else {
        "inside".into()
    }
}

/// A member's profile from its axes and section.
/// The root radius of a built-up section's angles, m (none: 0).
fn built_up_root(s: Option<&Shape>) -> f64 {
    match s {
        Some(
            Shape::DoubleAngle { r, .. } | Shape::StarAngle { r, .. } | Shape::CrossAngle { r, .. },
        ) => *r,
        _ => 0.0,
    }
}

pub(crate) fn profile(axes: [[f64; 3]; 3], s: &crate::ExportSection) -> Profile {
    let [w, h] = s.size;
    let mut shaped = true;
    // The lower left of the outline box from the centroid.
    let ll = [-(s.centroid[0] + w / 2.0), -(s.centroid[1] + h / 2.0)];
    let shift = |pts: Vec<[f64; 2]>| -> Vec<[f64; 2]> {
        pts.into_iter()
            .map(|p| [p[0] + ll[0], p[1] + ll[1]])
            .collect()
    };
    // A built-up section's parts, each drawn on its own.
    let parts: Vec<Vec<[f64; 2]>> = s
        .shape
        .as_ref()
        .and_then(Shape::built_up_parts)
        .map(|parts| parts.into_iter().map(&shift).collect())
        .unwrap_or_default();
    let part_angles: Vec<PartAngle> = s
        .shape
        .as_ref()
        .and_then(Shape::built_up_angles)
        .map(|angles| {
            angles
                .iter()
                .map(|g| PartAngle {
                    heel: [g.heel[0] + ll[0], g.heel[1] + ll[1]],
                    towards: g.towards,
                    t: g.t,
                    r: built_up_root(s.shape.as_ref()),
                })
                .collect()
        })
        .unwrap_or_default();
    let (outline, angle) = match s.shape {
        Some(Shape::EqualAngle { h, t, .. }) | Some(Shape::UnequalAngle { h, t, .. }) => {
            let b = match s.shape {
                Some(Shape::UnequalAngle { b, .. }) => b,
                _ => h,
            };
            (
                shift(vec![[0.0, 0.0], [b, 0.0], [b, t], [t, t], [t, h], [0.0, h]]),
                Some(Angle {
                    heel: ll,
                    b,
                    h,
                    t,
                    r: match s.shape {
                        Some(Shape::EqualAngle { r, .. } | Shape::UnequalAngle { r, .. }) => r,
                        _ => 0.0,
                    },
                }),
            )
        }
        Some(Shape::Channel { h, b, tw, tf, .. }) => (
            shift(vec![
                [0.0, 0.0],
                [b, 0.0],
                [b, tf],
                [tw, tf],
                [tw, h - tf],
                [b, h - tf],
                [b, h],
                [0.0, h],
            ]),
            None,
        ),
        Some(Shape::CircularHollow { d, .. }) | Some(Shape::RoundBar { d }) => (
            (0..16)
                .map(|k| {
                    let a = k as f64 * std::f64::consts::TAU / 16.0;
                    [d / 2.0 * a.cos(), d / 2.0 * a.sin()]
                })
                .collect(),
            None,
        ),
        // Built-up: the outer edge, the space between the angles filled
        // (for the member's size and where it is picked; its steel is
        // drawn by its parts).
        Some(ref sh) if sh.is_built_up() => {
            (shift(sh.built_up_outline().unwrap_or_default()), None)
        }
        // I and H sections, hollow sections and poles: their outline as
        // the 3D view draws it (about the centroid; a box before).
        Some(
            ref sh @ (Shape::ISection { .. }
            | Shape::RectangularHollow { .. }
            | Shape::PolygonalHollow { .. }),
        ) => (ohl_structures_fe::drawn::outline(sh), None),
        _ if w > 0.0 && h > 0.0 => (shift(vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]), None),
        // Only values (a `[[section]]` table): a square of its area.
        _ => {
            shaped = false;
            let a = s.area.max(1e-6).sqrt() / 2.0;
            (vec![[-a, -a], [a, -a], [a, a], [-a, a]], None)
        }
    };
    Profile {
        axes,
        outline,
        parts,
        angle,
        part_angles,
        section: s.name.clone(),
        section_id: s.id.clone(),
        shaped,
    }
}

/// The angle between two members' lines, 0 to 90°.
fn angle_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    dot(a, b).abs().clamp(0.0, 1.0).acos().to_degrees()
}

/// A joint like another, its member ends matched to the other's.
#[derive(Debug, Clone, PartialEq)]
pub struct Similar {
    /// The joint.
    pub joint: String,
    /// Each member end of the joint compared with, matched: (its member,
    /// this joint's member).
    pub pairs: Vec<(String, String)>,
}

/// The joints like `id` (stage 3 of the joint details: its details
/// copied to them): as many member ends, matched one to one by
/// cross-section, class and angle to what they bolt onto (within 1°),
/// so mirror joints count; `id` itself left out.
pub fn similar_joints(d: &JointDetails, id: &str) -> Vec<Similar> {
    let Some(from) = d.joint(id) else {
        return Vec::new();
    };
    let key = |a: &Arrival| {
        (
            a.profile.as_ref().map(|p| p.section_id.clone()),
            a.class.clone(),
        )
    };
    let angle = |a: &Arrival| a.angle.as_ref().map(|x| x.1);
    let mut out = Vec::new();
    for j in &d.joints {
        if j.id == id || j.arrivals.len() != from.arrivals.len() || from.arrivals.is_empty() {
            continue;
        }
        let mut used = vec![false; j.arrivals.len()];
        let mut pairs = Vec::new();
        for a in &from.arrivals {
            let found = j.arrivals.iter().enumerate().position(|(k, b)| {
                !used[k]
                    && key(a) == key(b)
                    && match (angle(a), angle(b)) {
                        (Some(x), Some(y)) => (x - y).abs() <= 1.0,
                        (None, None) => true,
                        _ => false,
                    }
            });
            match found {
                Some(k) => {
                    used[k] = true;
                    pairs.push((a.member.clone(), j.arrivals[k].member.clone()));
                }
                None => break,
            }
        }
        if pairs.len() == from.arrivals.len() {
            out.push(Similar {
                joint: j.id.clone(),
                pairs,
            });
        }
    }
    out
}

/// A splice's covers an end bolts through ([`through_cover`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Through {
    /// The splice.
    pub splice: String,
    /// The leg of the member it bolts onto that the covers lie on.
    pub leg: CoverLeg,
    /// The outer covers' thickness on that leg, m.
    pub outer: f64,
    /// The inner covers' thickness on that leg, m.
    pub inner: f64,
    /// That member's leg's thickness, m.
    pub leg_t: f64,
}

/// The splice whose outer cover end `a` (bolted onto a member, lapped on
/// its outer face) bolts through at joint `joint` (O44 J7, 2026-11-19: the
/// request "bracing bolted through the outer splice cover"): a splice of
/// the joint joining the member `a` bolts onto, with an outer cover on the
/// leg of it `a` lies on. None: `a` is one of the splice's members (or
/// onto it), one part through the joint, on an inner face, onto a plate,
/// or the member is no single angle or has no outer cover there.
pub(crate) fn through_cover(
    a: &Arrival,
    all: &[Arrival],
    splices: &[TypeSplice],
    joint: &str,
) -> Option<Through> {
    if a.continuous.is_some() || a.sits.value != Some(Face::Outside) {
        return None;
    }
    let o = a.onto.value.as_deref()?;
    let host = all.iter().find(|b| b.member == o)?;
    let q = host.profile.as_ref()?;
    let g = q.angle?;
    let s = splices.iter().find(|s| {
        s.joint == joint && s.members.iter().any(|m| m == o) && !s.members.contains(&a.member)
    })?;
    let f = host_flange(a, host)?;
    let y = dot(f.across, q.axes[1]).abs() > 0.5;
    let leg = if y == (g.b >= g.h) {
        CoverLeg::Long
    } else {
        CoverLeg::Short
    };
    let on = |face: CoverFace| -> f64 {
        s.covers
            .iter()
            .filter(|c| c.face == face && c.leg.is_none_or(|l| l == leg))
            .map(|c| c.thickness.si())
            .sum()
    };
    let outer = on(CoverFace::Outer);
    (outer > 0.0).then(|| Through {
        splice: s.id.clone(),
        leg,
        outer,
        inner: on(CoverFace::Inner),
        leg_t: g.t,
    })
}

/// What the bolts of `a` clamp: its leg's thickness and what it bolts
/// onto's. Onto a splice: its leg and the inner covers on that leg (the
/// head's side), and the outer covers (the nut's; none: 0).
fn grip(
    a: &Arrival,
    all: &[Arrival],
    plates: &[&ohl_structures::connections::TypePlate],
    splices: &[TypeSplice],
    joint: &str,
) -> [f64; 2] {
    let own = a
        .profile
        .as_ref()
        .and_then(|p| p.angle)
        .map_or(0.008, |g| g.t);
    // (O44 L34, question 44) An end astride a gusset: its bolts through
    // its angle, the gusset and its other angle beyond.
    if crate::astride::astride_end(a)
        && let Some(p) = a
            .onto
            .value
            .as_ref()
            .and_then(|o| plates.iter().find(|p| &p.id == o))
    {
        return [own, p.thickness.si() + own];
    }
    if let Some(s) = a
        .onto
        .value
        .as_ref()
        .and_then(|o| splices.iter().find(|s| &s.id == o && s.joint == joint))
    {
        let leg = bolted_cover_leg(a);
        let on = |f: CoverFace| -> f64 {
            s.covers_on(leg)
                .iter()
                .filter(|c| c.face == f)
                .map(|c| c.thickness.si())
                .sum()
        };
        return [own + on(CoverFace::Inner), on(CoverFace::Outer)];
    }
    let onto = a.onto.value.as_ref().and_then(|o| {
        plates
            .iter()
            .find(|p| &p.id == o)
            .map(|p| p.thickness.si())
            .or_else(|| {
                let q = all
                    .iter()
                    .find(|b| &b.member == o)
                    .and_then(|b| b.profile.as_ref())?;
                // A built-up member's: the angle of it `a` is seated on.
                q.angle
                    .map(|g| g.t)
                    .or_else(|| facing(a, q, None, true).map(|(c, _)| c.t))
            })
    });
    [own, onto.unwrap_or(own)]
}

/// The part of a bolt a face belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoltPart {
    /// The hexagonal head, on the leg bolted's own side.
    Head,
    /// The round shank through both thicknesses.
    Shank,
    /// The hexagonal nut, beyond what the leg bolts onto.
    Nut,
}

/// The proportions a bolt is drawn with, in bolt diameters (for the
/// drawings only — no standard's dimensions): across the head's and the
/// nut's flats, the head's height, the nut's, the shank beyond the nut.
pub const BOLT_DRAWN: [f64; 4] = [1.5, 0.65, 0.8, 0.3];

/// The faces of a bolt of diameter `d` at `p` (on the face between the
/// two thicknesses `grip`), its axis `axis` towards the head, its sizes
/// `drawn` (the library bolt's, else [`BOLT_DRAWN`]): polygons in the
/// structure's axes, each with its part.
pub fn bolt_faces(
    p: [f64; 3],
    axis: [f64; 3],
    d: f64,
    grip: [f64; 2],
    drawn: [Option<f64>; 3],
) -> Vec<(Vec<[f64; 3]>, BoltPart)> {
    let [flats, head, nut, beyond] = BOLT_DRAWN;
    // The library bolt's sizes, else the proportions (in diameters).
    let flats = drawn[0].map_or(flats, |x| x / d);
    let head = drawn[1].map_or(head, |x| x / d);
    let nut = drawn[2].map_or(nut, |x| x / d);
    let n = scale(axis, 1.0 / norm(axis).max(1e-12));
    let u = {
        let t = if n[2].abs() < 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let c = cross(n, t);
        scale(c, 1.0 / norm(c))
    };
    let v = cross(n, u);
    // A prism of `sides` round the axis from `a0` to `a1` along it,
    // `r` its corners' radius.
    let prism = |sides: usize, r: f64, a0: f64, a1: f64, part: BoltPart| {
        let ring = |a: f64| -> Vec<[f64; 3]> {
            (0..sides)
                .map(|k| {
                    let t = k as f64 * std::f64::consts::TAU / sides as f64;
                    add(
                        add(p, scale(n, a)),
                        add(scale(u, r * t.cos()), scale(v, r * t.sin())),
                    )
                })
                .collect()
        };
        let (lo, hi) = (ring(a0), ring(a1));
        let mut out = vec![(lo.clone(), part), (hi.clone(), part)];
        for k in 0..sides {
            let k2 = (k + 1) % sides;
            out.push((vec![lo[k], lo[k2], hi[k2], hi[k]], part));
        }
        out
    };
    // Across the flats to the corners' radius.
    let hex = flats * d / 3f64.sqrt();
    let mut out = prism(6, hex, grip[0], grip[0] + head * d, BoltPart::Head);
    out.extend(prism(
        12,
        d / 2.0,
        -(grip[1] + nut * d + beyond * d),
        grip[0],
        BoltPart::Shank,
    ));
    out.extend(prism(6, hex, -(grip[1] + nut * d), -grip[1], BoltPart::Nut));
    out
}
