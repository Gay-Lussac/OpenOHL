// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The records of a joint's bolt groups both codes share (moved from both
//! plugins' `groups`, 2026-12-01): a ply, a load, a tee and the bolts in
//! tension, a group's result.

/// A ply the bolts bear on.
#[derive(Debug, Clone, PartialEq)]
pub struct Ply {
    /// Its id (a member's or a plate's).
    pub part: String,
    /// A member (an angle's leg, its free edge rolled); false: a plate.
    pub member: bool,
    /// Thickness, m.
    pub thickness: f64,
    /// Yield strength, Pa.
    pub fy: Option<f64>,
    /// Ultimate strength, Pa.
    pub fu: Option<f64>,
    /// A redundant member.
    pub redundant: bool,
    /// Its edges' distances are known.
    pub known: bool,
}

/// One bolt in one case: its force and, per ply, the distances along the
/// direction it pushes that ply (to the edge, to the next hole) and square
/// to it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Load {
    /// The force's size, N.
    pub force: f64,
    /// Per ply: to the edge along it, m (none: no edge).
    pub ends: Vec<Option<f64>>,
    /// Per ply: to the nearer edge square to it, m (none: none).
    pub sides: Vec<Option<f64>>,
    /// Per ply: to the next hole's centre along it, m (none: none).
    pub ahead: Vec<Option<f64>>,
}

/// A flange a bolt bends as it pulls (a T-stub's flange; theory page).
#[derive(Debug, Clone, PartialEq)]
pub struct Tee {
    /// The member or plate.
    pub part: String,
    /// Its thickness, m.
    pub thickness: f64,
    /// Its yield strength, Pa.
    pub fy: Option<f64>,
    /// From the bolt to its free edge, m (`a`).
    pub edge: f64,
    /// From the bolt to the web's face, m (`b`).
    pub web: f64,
    /// Its length along the bolts the bolt takes, m (`w`).
    pub width: f64,
}

/// A bolt's data in tension.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BoltTension {
    /// Its library's tension capacity (its ultimate tensile load f_ub
    /// A_s), N.
    pub capacity: Option<f64>,
    /// The flanges it bends.
    pub tees: Vec<Tee>,
    /// The plates it bends (2026-11-19): flanges without a web — the
    /// whole moment of the pull at the bolt line (each plugin's `groups::plate_prying`).
    pub plates: Vec<Tee>,
    /// The plies it pulls whose bending is not known, in words.
    pub unknown: Vec<String>,
}

/// A group's bolts in tension: per bolt its data, per case per bolt its
/// pull, N.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroupTension {
    /// Per bolt (the group's order).
    pub bolts: Vec<BoltTension>,
    /// Per case, per bolt.
    pub loads: Vec<Vec<f64>>,
}

/// What a group gives: per case its usage and the check (none: nothing
/// checked in that case), the governing check, notes and what is not on
/// the safe side.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroupResult {
    /// Per case.
    pub usages: Vec<Option<(f64, String)>>,
    /// The governing check over the cases.
    pub governs: String,
    /// Notes.
    pub notes: Vec<String>,
    /// Not on the safe side or not checked.
    pub not_safe: Vec<String>,
}
