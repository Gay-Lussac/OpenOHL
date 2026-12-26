// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the two lattice structure-code plugins, **asce10** (ASCE 10-97)
//! and **sia263** (SIA 263:2013), do alike, written once: what was the
//! same to the letter (moved 2026-12-01) and what differed by a clause, a
//! factor or a word only (2026-12-25), which each code hands in. Used by
//! these two plugins only; each re-exports what it uses under its own
//! module paths (`crate::model::Section`, `crate::check::usage_order`, …).
//!
//! What is a standard's own stays in its plugin, also where the two read
//! alike: the capacities, the bolt and weld resistances, the least
//! distances, the limits on the sizes, the clauses not covered. The
//! plugin interface's records are read by `plugin/boundary.rs`, which is
//! no part of this crate: each plugin compiles it (its types are made
//! there). AGPL-3.0-or-later, as the two plugins.
//!
//! - [`model`]: the records OpenOHL sends: a member with its design data
//!   and its ends, a section, forces, bolts.
//! - [`bracing`], [`lengths`]: what braces a member; the stretch between
//!   the points that hold an axis, the length a member twists over.
//! - [`ends`]: an end's bolts, an angle's holes and bolted legs, both ends
//!   of a member together.
//! - [`check`]: a member's usage from its axial force and its moments, a
//!   redundant member's nominal force, the marks in what governs, the
//!   order of usages.
//! - [`joints`], [`groups`], [`bends`]: a member's bolts in a plate, a
//!   joint's bolt groups with the prying of flanges and plates, a bent
//!   plate's bend; each code gives a [`joints::PlateCode`], a
//!   [`groups::PryingCode`], a [`bends::BendCode`].
//! - [`capacity`]: an end's proved shear planes, torsional and
//!   torsional-flexural buckling by elastic theory.
//! - [`limits`]: a slenderness limit's record.
//! - [`memo`]: what a call works out once and keeps.
//! - [`pole`]: the records of a pole's check, a hollow shaft's section and
//!   the governing section of each load case (2026-12-22, from the core).
//! - [`undefined`]: values that are not numbers, found before the checks.

pub mod bends;
pub mod bracing;
pub mod capacity;
pub mod check;
pub mod ends;
pub mod groups;
pub mod joints;
pub mod lengths;
pub mod limits;
pub mod memo;
pub mod model;
pub mod pole;
pub mod undefined;

/// Metres in millimetres (for the words of a result).
pub fn mm(x: f64) -> f64 {
    x * 1000.0
}
