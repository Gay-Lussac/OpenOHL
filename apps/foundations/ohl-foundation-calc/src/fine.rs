// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How finely beams in and on the ground are divided, and how far their
//! rounds go. Every result is calculated with [`Fine::RULE`]; the tests here
//! divide finer and go farther to see how much that leaves.

/// How fine, over the rule of [`crate::beam`] and [`crate::frame`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fine {
    /// So many times the elements.
    pub times: f64,
    /// The change or the unbalance at which rounds end, over the rule's.
    pub near: f64,
}

impl Fine {
    /// What every result is calculated with.
    pub const RULE: Self = Self {
        times: 1.0,
        near: 1.0,
    };

    /// The rounds allowed, `most` by the rule: more where they go farther.
    pub fn rounds(self, most: usize) -> usize {
        if self.near < 1.0 { 10 * most } else { most }
    }
}

#[cfg(test)]
mod tests;
