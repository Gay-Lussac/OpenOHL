// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The code the two lattice structure-code plugins, **asce10** (ASCE
//! 10-97) and **sia263** (SIA 263:2013), have in common, moved here from
//! both unchanged (2026-12-01) so that it lives once. Used by these two
//! plugins only; each re-exports what it uses under its own module paths
//! (`crate::model::Section`, `crate::check::usage_order`, …), so their
//! code and results are the same as before.
//!
//! Only plain data and rules that are the same in both codes are here:
//! what differs between the codes (a member's design data, the
//! capacities, the bolt and plate checks, the wit-bindgen conversions)
//! stays in each plugin. AGPL-3.0-or-later, as the two plugins.
//!
//! - [`bracing`]: buckling lengths from what braces a member.
//! - [`model`]: the records OpenOHL sends that both codes read the same
//!   (a section, a member's forces, its bolts, …).
//! - [`check`]: a member's usage record, the marks in what governs, the
//!   largest moments along a member, the order of usages.
//! - [`joints`], [`groups`], [`bends`]: the records of plate, bolt group
//!   and bend checks.
//! - [`capacity`]: an end's proved shear planes, torsional and
//!   torsional-flexural buckling by elastic theory.
//! - [`limits`]: a slenderness limit's record.
//! - [`pole`]: the records of a pole's check, a hollow shaft's section and
//!   the governing section of each load case (2026-12-22, from the core).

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

/// Metres in millimetres (for the words of a result).
pub fn mm(x: f64) -> f64 {
    x * 1000.0
}
