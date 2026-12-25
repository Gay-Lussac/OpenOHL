// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What one call works out once (2026-11-18: a tower of 2 400 members in
//! four load cases took more than the plugins' 5 s): a member's
//! capacities (the same in every case but for its crossing partner) and a
//! class 4 angle's effective section (the same for every member of that
//! profile and steel), kept for the call only ([`start`], [`stop`]).

use crate::shared::Capacity;
use crate::sia263::Stability;
use ohl_lattice_common::memo::{Kept, MemberKey};

/// A class 4 angle's effective section: its centroid's shift, m, and its
/// moduli over the gross ones.
type EffectiveAngle = Option<([f64; 2], f64)>;

thread_local! {
    static CAPACITIES: Kept<MemberKey, (Capacity, Option<Stability>)> = Kept::default();
    static EFFECTIVE: Kept<(String, u64, u64), EffectiveAngle> = Kept::default();
}

/// Keeps what is worked out until [`stop`].
pub fn start() {
    CAPACITIES.with(Kept::start);
    EFFECTIVE.with(Kept::start);
}

/// Forgets it.
pub fn stop() {
    CAPACITIES.with(Kept::stop);
    EFFECTIVE.with(Kept::stop);
}

/// `f`'s capacities of member `id` with partner `partner` and lengths
/// `lengths` (their key), once per call.
pub fn capacity(
    id: &str,
    partner: Option<bool>,
    lengths: u64,
    f: impl FnOnce() -> (Capacity, Option<Stability>),
) -> (Capacity, Option<Stability>) {
    CAPACITIES.with(|c| c.get(|| (id.to_owned(), partner, lengths), f))
}

/// `f`'s effective angle of profile `id` at yield `fy` (its gross minor
/// modulus `w` told apart too), once per call.
pub fn effective(id: &str, fy: f64, w: f64, f: impl FnOnce() -> EffectiveAngle) -> EffectiveAngle {
    EFFECTIVE.with(|c| c.get(|| (id.to_owned(), fy.to_bits(), w.to_bits()), f))
}
