// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **One value kept by what it was made from** (decided 2026-11-10: what
//! the views and windows worked out again on every frame). A [`Kept`]
//! holds the last value and its key; asked with the same key it hands the
//! value out again, with another it is made again. The key must name
//! every input of the value (the line's version, the solve's serial, the
//! libraries' revision…): nothing here looks at the value's inputs
//! themselves. Only *when* a value is computed changes, never the value.

use std::sync::Mutex;

#[cfg(test)]
thread_local! {
    /// [`searched`] on this thread (tests).
    static SEARCHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the lists and views leave their lookups aside and search the
/// line as they did before (O17 phase W's question 27): the reference the
/// tests compare the rows and the wires with, bit for bit
/// (`with_searches`). Never outside the tests.
pub(crate) fn searched() -> bool {
    #[cfg(test)]
    {
        SEARCHED.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        false
    }
}

/// Runs `f` as before the lookups (tests): the app's own lookups left
/// aside ([`searched`]) and the line's searched
/// ([`ohl_line::lookups::searched`]); nothing kept is used or kept.
#[cfg(test)]
pub(crate) fn with_searches<R>(f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            SEARCHED.with(|s| s.set(self.0));
        }
    }
    let _back = Back(SEARCHED.with(|s| s.replace(true)));
    ohl_line::lookups::searched(f)
}

/// A key that is a shared value itself, the same one (not an equal one):
/// for a value made from something replaced whole, never changed in
/// place. It holds the value weakly: kept, it keeps no more than the
/// allocation alive, so another value is never taken for it.
#[derive(Debug)]
pub struct Same<T>(std::sync::Weak<T>);

impl<T> Same<T> {
    pub fn of(value: &std::sync::Arc<T>) -> Self {
        Self(std::sync::Arc::downgrade(value))
    }
}

impl<T> PartialEq for Same<T> {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Weak::ptr_eq(&self.0, &other.0)
    }
}

/// The last value made and what it was made from.
#[derive(Debug)]
pub struct Kept<K, V>(Mutex<Option<(K, V)>>);

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<K: PartialEq, V: Clone> Kept<K, V> {
    /// The value for `key`: the one kept when it was made for the same
    /// key, otherwise made now and kept (values are shared ones, `Arc`s:
    /// the copy handed out is a count). `make` runs outside the lock: it
    /// may ask other kept values.
    pub fn get(&self, key: K, make: impl FnOnce() -> V) -> V {
        if let Some((k, v)) = self.lock().as_ref()
            && *k == key
        {
            return v.clone();
        }
        let v = make();
        *self.lock() = Some((key, v.clone()));
        v
    }

    /// Whether the value kept is the one for `key`.
    pub fn holds(&self, key: &K) -> bool {
        self.lock().as_ref().is_some_and(|(k, _)| k == key)
    }

    /// `value`, made elsewhere for `key` (by the same code as
    /// [`Kept::get`] would), kept for it from now on.
    pub fn put(&self, key: K, value: V) {
        *self.lock() = Some((key, value));
    }

    /// The value kept for `from` kept for `to` from now on, as `change`
    /// makes it; kept for another key, or nothing: left as it is. For a
    /// change of the inputs whose effect on the value is known.
    pub fn carry(&self, from: &K, to: K, change: impl FnOnce(V) -> V) {
        let mut kept = self.lock();
        if kept.as_ref().is_some_and(|(k, _)| k == from)
            && let Some((_, v)) = kept.take()
        {
            *kept = Some((to, change(v)));
        }
    }

    /// The value kept and its key, whatever it is: what a value for
    /// another key may be made from.
    pub fn last(&self) -> Option<(K, V)>
    where
        K: Clone,
    {
        self.lock().clone()
    }

    /// The value kept, whatever its key (the benchmarks).
    #[cfg(test)]
    pub fn peek(&self) -> Option<V> {
        self.lock().as_ref().map(|(_, v)| v.clone())
    }

    /// Nothing kept any more: made again when next asked.
    pub fn forget(&self) {
        *self.lock() = None;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<(K, V)>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Made once per key, again when the key changes or after `forget`.
    #[test]
    fn a_kept_value_is_made_once_per_key() {
        let kept: Kept<(u64, u64), Arc<Vec<u64>>> = Kept::default();
        let mut made = 0;
        let mut ask = |key: (u64, u64)| {
            kept.get(key, || {
                made += 1;
                Arc::new(vec![key.0, key.1])
            })
        };
        assert_eq!(*ask((1, 1)), vec![1, 1]);
        assert_eq!(*ask((1, 1)), vec![1, 1]);
        assert_eq!(*ask((1, 2)), vec![1, 2]);
        assert_eq!(*ask((1, 2)), vec![1, 2]);
        assert_eq!(*ask((1, 1)), vec![1, 1]);
        kept.forget();
        assert_eq!(*ask((1, 1)), vec![1, 1]);
        assert_eq!(made, 4);
    }

    /// Carried to another key as changed; nothing done for another one.
    #[test]
    fn a_kept_value_is_carried_to_another_key() {
        let kept: Kept<u64, u64> = Kept::default();
        kept.carry(&1, 2, |v| v + 1);
        assert_eq!(kept.get(1, || 10), 10);
        kept.carry(&3, 4, |v| v + 1);
        assert_eq!(kept.get(1, || 20), 10);
        kept.carry(&1, 2, |v| v + 1);
        assert_eq!(kept.get(2, || 20), 11);
    }
}
