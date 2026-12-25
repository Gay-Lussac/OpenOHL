// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A structure's members as the check reads them: the records of the
//! `member-check-full` interface in the types the code was written
//! against in OpenOHL's core (`ohl_structures_fe::model`, `::design`,
//! `::member_ends`; moved 2026-11-18), so that the formulas move
//! unchanged. Only what the ASCE 10-97 check reads is kept (the records
//! the SIA 263 plugin keeps, with the ends' restraint, the library bolt's
//! name and the notes on each end besides).
//!
//! The records both codes read the same are in `ohl-lattice-common`
//! (`plugins/codes/lattice-common`, 2026-12-01), re-exported here; a
//! member's design data, its ends' design and conditions and the member
//! itself are this plugin's own.

pub use ohl_lattice_common::model::{
    Analysis, Bolts, Condition, ConnectedLeg, DefaultBolt, EndBolts, Ends, Grade, MemberClass,
    MemberForces, MemberKind, Onto, OntoLeg, Section, Source, Supported,
};

/// One end's joint detail (`[[connection]]`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EndDesign {
    /// `bolted`, `welded`, … (none: not given).
    pub kind: Option<String>,
    /// What it bolts onto.
    pub onto: Option<Onto>,
    /// The thickness of what it bolts onto, m (a plate's, a splice's
    /// covers'; none: not known).
    pub onto_thickness: Option<f64>,
    /// The leg bolted.
    pub leg: Option<ConnectedLeg>,
    /// Its bolts.
    pub bolts: Option<EndBolts>,
    /// Holes in one cross-section.
    pub holes: Option<u32>,
    /// Gauge lines from the heel, m.
    pub gauges: Vec<f64>,
    /// Edge distance, m.
    pub edge_distance: Option<f64>,
    /// End distance, m.
    pub end_distance: Option<f64>,
    /// Pitch, m.
    pub pitch: Option<f64>,
    /// Shear planes worked out, and why.
    pub planes: Option<(u32, String)>,
    /// Runs on through the joint with another member.
    pub continuous: bool,
    /// The library bolt's id (none: typed at the connection).
    pub bolt: Option<String>,
    /// What OpenOHL says about this end's data.
    pub notes: Vec<String>,
}

/// A member's design data (all optional), SI units.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MemberDesign {
    /// What it is for.
    pub class: Option<MemberClass>,
    /// Buckling lengths over the length about y, z and v.
    pub length_ratios: Option<[f64; 3]>,
    /// The flat width over thickness ratio given (local buckling).
    pub width_thickness: Option<f64>,
    /// Thickness of the connected legs, m.
    pub thickness: Option<f64>,
    /// Profiles side by side.
    pub plies: Option<u32>,
    /// The leg its end connections bolt.
    pub connected_leg: Option<ConnectedLeg>,
    /// Its end bolts.
    pub bolts: Option<Bolts>,
    /// Edge distance, m.
    pub edge_distance: Option<f64>,
    /// End distance, m.
    pub end_distance: Option<f64>,
    /// Bolt spacing, m.
    pub spacing: Option<f64>,
    /// Each end's connection.
    pub ends: [Option<EndDesign>; 2],
    /// The bolt OpenOHL sends for the holes of a member whose data gives
    /// no bolts (`member-check-default-bolts`, 2026-11-26; none: not sent,
    /// the plugin's own default).
    pub default_bolt: Option<DefaultBolt>,
}

/// The conditions of both ends of a member, as OpenOHL works them out.
#[derive(Debug, Clone, PartialEq)]
pub struct EndConditions {
    /// Eccentric, at each end.
    pub eccentric: [Condition; 2],
    /// Restrained against turning, at each end.
    pub restrained: [Condition; 2],
    /// Each end has a `[[connection]]`.
    pub connected: [bool; 2],
}

impl EndConditions {
    /// The ends' eccentricity together (none, one end, both ends), as
    /// OpenOHL's `member_ends::end_conditions` combines them.
    pub fn eccentricity(&self) -> Ends {
        both(&self.eccentric)
    }

    /// The ends' restraint together.
    pub fn restraint(&self) -> Ends {
        both(&self.restrained)
    }
}

/// Two ends' values together: one not known (the member's "one end",
/// which not said) or the two differing — one end; both true — both
/// ends; both false — none.
fn both(c: &[Condition; 2]) -> Ends {
    match (c[0].value, c[1].value) {
        (None, _) | (_, None) => Ends::OneEnd,
        (Some(true), Some(true)) => Ends::BothEnds,
        (Some(false), Some(false)) => Ends::None,
        _ => Ends::OneEnd,
    }
}

/// One member and its section.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    /// Id.
    pub id: String,
    /// Kind.
    pub kind: MemberKind,
    /// Checked as a frame.
    pub frame: bool,
    /// Design data.
    pub design: MemberDesign,
    /// Its section.
    pub section: Section,
    /// Length between its joints, m.
    pub length: f64,
    /// Effective length factor.
    pub k: f64,
    /// Effective length, m.
    pub lk: Option<f64>,
    /// Its `lk` is the whole length of the member it was cut from at an
    /// attachment point, not one given (`member-check-whole-lengths`,
    /// 2026-12-25): the bracing decides, where there is any.
    pub lk_from_cut: bool,
    /// Tension capacity given, N.
    pub capacity_tension: Option<f64>,
    /// Compression capacity given, N.
    pub capacity_compression: Option<f64>,
    /// The joints at its two ends.
    pub joints: [String; 2],
    /// Its ends' conditions.
    pub conditions: EndConditions,
    /// The legs its ends bolt onto.
    pub onto: [Option<OntoLeg>; 2],
}

impl Member {
    /// The whole bar's length, m: of a piece cut at an attachment point
    /// placed along the bar, which keeps the whole's buckling length (`k` ×
    /// its length), that length (2026-12-24; before, the piece's own).
    pub fn whole_length(&self) -> f64 {
        let k = if self.k > 0.0 { self.k.min(1.0) } else { 1.0 };
        self.lk.map_or(self.length, |lk| self.length.max(lk / k))
    }

    /// Checked as a frame (its moments).
    pub fn is_frame(&self) -> bool {
        self.frame
    }
}
