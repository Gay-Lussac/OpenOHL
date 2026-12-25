// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What one call works out once: a member's capacities (the same in every
//! load case but for its crossing partner in tension or not), kept for the
//! call only ([`start`], [`stop`]) — the core worked them out again for
//! every case (2026-11-18: a tower of 3 000 members in many load cases
//! within the plugins' time limit).

use crate::asce10::Capacity;
use ohl_lattice_common::memo::{Kept, MemberKey};

thread_local! {
    static CAPACITIES: Kept<MemberKey, Capacity> = Kept::default();
}

/// Keeps what is worked out until [`stop`].
pub fn start() {
    CAPACITIES.with(Kept::start);
}

/// Forgets it.
pub fn stop() {
    CAPACITIES.with(Kept::stop);
}

/// `f`'s capacities of member `id` with partner `partner` and lengths
/// `lengths` (their key), once per call.
pub fn capacity(
    id: &str,
    partner: Option<bool>,
    lengths: u64,
    f: impl FnOnce() -> Capacity,
) -> Capacity {
    CAPACITIES.with(|c| c.get(|| (id.to_owned(), partner, lengths), f))
}
