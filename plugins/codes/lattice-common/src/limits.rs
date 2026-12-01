// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A slenderness limit's record (moved from both plugins' `limits`,
//! 2026-12-01); each code's limits stay in its plugin.

/// One limit, as the interface gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    /// What is bounded.
    pub name: String,
    /// The member's value.
    pub value: f64,
    /// Largest allowed.
    pub maximum: Option<f64>,
    /// Smallest allowed.
    pub minimum: Option<f64>,
    /// Only for a member carrying compression.
    pub compression: bool,
    /// The clause.
    pub clause: String,
}
