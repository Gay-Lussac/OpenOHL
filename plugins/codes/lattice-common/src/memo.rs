// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What one call of a plugin works out once: the same function of the same
//! data, the same numbers, kept for the call only (from both plugins'
//! `memo`, 2026-12-25).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::Hash;

/// A member's capacities by its id, its crossing partner in tension or not,
/// and the key of its lengths worked out from the bracing (0: none).
pub type MemberKey = (String, Option<bool>, u64);

/// Values worked out once between [`Kept::start`] and [`Kept::stop`], every
/// time outside of them.
#[derive(Debug)]
pub struct Kept<K, V> {
    on: Cell<bool>,
    values: RefCell<HashMap<K, V>>,
}

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Self {
            on: Cell::new(false),
            values: RefCell::new(HashMap::new()),
        }
    }
}

impl<K: Eq + Hash, V: Clone> Kept<K, V> {
    /// Keeps what is worked out until [`Kept::stop`].
    pub fn start(&self) {
        self.on.set(true);
        self.values.borrow_mut().clear();
    }

    /// Forgets it.
    pub fn stop(&self) {
        self.on.set(false);
        self.values.borrow_mut().clear();
    }

    /// `f`'s value for `key`, once.
    pub fn get(&self, key: impl FnOnce() -> K, f: impl FnOnce() -> V) -> V {
        if !self.on.get() {
            return f();
        }
        let key = key();
        if let Some(v) = self.values.borrow().get(&key).cloned() {
            return v;
        }
        let v = f();
        self.values.borrow_mut().insert(key, v.clone());
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_worked_out_once_between_start_and_stop() {
        let kept: Kept<u32, u32> = Kept::default();
        let runs = Cell::new(0);
        let of = |k: u32| {
            kept.get(
                || k,
                || {
                    runs.set(runs.get() + 1);
                    k * 2
                },
            )
        };
        assert_eq!((of(1), of(1), runs.get()), (2, 2, 2));
        kept.start();
        assert_eq!((of(1), of(1), of(3), runs.get()), (2, 2, 6, 4));
        kept.stop();
        assert_eq!((of(1), runs.get()), (2, 5));
    }
}
