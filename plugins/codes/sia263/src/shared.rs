// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the SIA 263 check took from OpenOHL's ASCE 10-97 code in the core
//! (`ohl_structures_fe::asce10` before 2026-11-18), copied unchanged: the
//! capacities' record, the bolts at a member's end, and torsional and
//! torsional-flexural buckling by elastic theory.

pub use ohl_lattice_common::capacity::{
    proved_planes, torsional_flexural_radius, torsional_radius, torsional_slenderness,
    unheld_lengths,
};

/// The capacities of one member and what they rest on.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Capacity {
    /// Compression capacity, N, and what governs it in words.
    pub compression: Option<(f64, String)>,
    /// Tension capacity, N, and what governs it in words.
    pub tension: Option<(f64, String)>,
    /// The slenderness (the largest λ_K).
    pub kl_r: Option<f64>,
    /// What the compression capacity assumed for missing data, in words.
    pub compression_assumed: Vec<String>,
    /// What the tension capacity assumed for missing data, in words.
    pub tension_assumed: Vec<String>,
    /// Slenderness above the class's limit, in words.
    pub limit: Option<String>,
    /// Why the code gives no compression resistance (the check refuses
    /// the member then; none: it gives one).
    pub refused: Option<String>,
    /// For a member with connections: per end, its conditions and where
    /// each comes from, in words; empty without.
    pub joints: Vec<String>,
}
