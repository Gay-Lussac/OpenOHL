// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The conductor's **jump over time when ice drops** (roadmap O13): the
//! wire as point masses joined by straight elastic bars, let go when the
//! ice falls, and followed step by step. Built, in active development, not
//! approved yet.

pub mod chain;
pub mod follow;
mod jump;
pub mod law;
mod near;
mod notes;
mod section;

pub use follow::NoResult;
pub use jump::{
    Damping, Jump, Options, Proof, SpanJump, StringPeak, StringPull, jump, jump_beside, jump_of,
};
pub use near::{Beside, Distance, Nearest};
pub use notes::LEFT_OUT;
pub use section::{ObjectIce, Places, Prepared, START_OFF, Stretch, prepare};
