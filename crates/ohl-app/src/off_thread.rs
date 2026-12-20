// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The heavy pieces of the display made off the window's thread
//! (2026-12-20: a route ticked on a country network still took single
//! pieces of 60–210 ms in a frame, the structures' and the wires' items,
//! the wires placed in the tiles, the profile's drawing and corridor).
//!
//! A view that would make such a piece starts a [`Piece`] instead: the
//! work runs on a thread of its own on a copy of the model that shares
//! its line, its solutions and what it keeps ([`crate::model::Model::shared_copy`]),
//! and the view keeps showing what it had until the piece is there; it
//! then takes it when what it was made from is still what the model
//! holds, else makes it again. The piece is made by the same code from
//! the same data: the same, to the bit, as made on the window's thread
//! (the tests compare them).

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;

/// A piece of the display being made on its own thread, and what it is
/// made for (`K`: compared by the view before it takes it). Dropped (a
/// piece for what the model no longer holds, replaced), its work is
/// cancelled ([`Cancel`]): it lets go of its copy of the model at its next
/// step instead of running on (code review 2026-12-20, M6: while it holds
/// the line, every edit copies it).
pub struct Piece<K, T> {
    /// What it is made for.
    pub key: K,
    rx: Receiver<T>,
    cancel: Cancel,
}

/// Whether a piece's work is still wanted ([`Piece`]): looked at between
/// its heavy steps.
#[derive(Clone, Debug, Default)]
pub struct Cancel(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Cancel {
    /// Whether nobody waits for the piece any more.
    pub fn is_set(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn set(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl<K, T> Drop for Piece<K, T> {
    fn drop(&mut self) {
        self.cancel.set();
    }
}

impl<K: std::fmt::Debug, T> std::fmt::Debug for Piece<K, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Piece")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

impl<K, T: Send + 'static> Piece<K, T> {
    /// `make` started on a thread of its own; the window drawn again when
    /// it is done. `make` looks at its [`Cancel`] between its heavy steps
    /// and gives none once it is set (the piece dropped: nobody takes it);
    /// it is not begun when the piece was dropped before its thread ran.
    pub fn start(
        ctx: &egui::Context,
        key: K,
        make: impl FnOnce(&Cancel) -> Option<T> + Send + 'static,
    ) -> Self {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let cancel = Cancel::default();
        let token = cancel.clone();
        let spawned = std::thread::Builder::new()
            .name("display piece".into())
            .stack_size(16 << 20)
            .spawn(move || {
                if token.is_set() {
                    return;
                }
                // (Cancelled: nobody waits for it, nothing sent.)
                if let Some(made) = make(&token) {
                    // (Nobody waits for it any more: dropped.)
                    let _ = tx.send(made);
                    ctx.request_repaint();
                }
            });
        if let Err(e) = spawned {
            // (No thread: never there; the view keeps what it has. Never
            // seen; said in the log.)
            log::warn!("a display piece could not start a thread: {e}");
        }
        Self { key, rx, cancel }
    }

    /// The piece when it is there (taken once): `Some(Some(_))`; not yet:
    /// `None`; its thread ended without it (a panic, made again by the
    /// caller): `Some(None)`.
    pub fn poll(&self) -> Option<Option<T>> {
        match self.rx.try_recv() {
            Ok(made) => Some(Some(made)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(None),
        }
    }
}

/// Lets go of `t` on a thread of its own when the heavy pieces are made
/// off the window's thread ([`wanted`]): a chunk index of a country takes
/// 50-120 ms to free. Else here.
pub fn dropped<T: Send + 'static>(t: T) {
    if !wanted() {
        drop(t);
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("display piece dropped".into())
        .spawn(move || drop(t));
    if let Err(e) = spawned {
        log::warn!("a thread to free a display piece: {e}");
    }
}

/// Whether the heavy pieces of this frame are made off the window's
/// thread: a large line ([`crate::frame_work::SPREAD_ABOVE`] sections),
/// or the tests asking for it (`frame_work::one_a_frame` or
/// `set_always`).
pub fn wanted() -> bool {
    ALWAYS.get() || crate::frame_work::spreading()
}

/// Whether the heavy pieces of `model`'s display are made off the
/// window's thread now ([`wanted`]): not while a structure is dragged, as
/// each step of a drag changes the line, which a piece under way would
/// have copied whole (made on the window's thread as before).
pub fn wanted_for(model: &crate::model::Model) -> bool {
    wanted() && !model.previewing
}

thread_local! {
    /// The tests: every line's heavy pieces made off the window's thread.
    static ALWAYS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The tests: every line's heavy pieces made off the window's thread
/// (`on`), or as the line's size says.
#[cfg(test)]
pub fn set_always(on: bool) {
    ALWAYS.set(on);
}

/// A value the model holds and shares with the pieces made off the
/// window's thread ([`crate::model::Model::shared_copy`]): read as the
/// value itself; changed in place as before, copied first only while a
/// piece under way still holds it (then the piece's copy stays as it was,
/// and its result is not taken: the model changed).
#[derive(Default)]
pub struct Shared<T>(std::sync::Arc<T>);

impl<T> Shared<T> {
    /// `value`, held alone.
    pub fn new(value: T) -> Self {
        Self(std::sync::Arc::new(value))
    }

    /// The value itself: taken when held alone, else a copy.
    pub fn into_inner(self) -> T
    where
        T: Clone,
    {
        std::sync::Arc::try_unwrap(self.0).unwrap_or_else(|a| (*a).clone())
    }

    /// Whether `a` and `b` are the same value (not an equal one).
    pub fn ptr_eq(a: &Self, b: &Self) -> bool {
        std::sync::Arc::ptr_eq(&a.0, &b.0)
    }
}

impl<T> Clone for Shared<T> {
    /// Another holder of the same value (a count, no copy).
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> From<T> for Shared<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T> std::ops::Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> std::ops::DerefMut for Shared<T> {
    /// The value to change: copied first when a piece under way holds it
    /// too.
    fn deref_mut(&mut self) -> &mut T {
        if std::sync::Arc::strong_count(&self.0) > 1 {
            let _s = crate::perf::span("copied for a change while shared");
            return std::sync::Arc::make_mut(&mut self.0);
        }
        std::sync::Arc::make_mut(&mut self.0)
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        *self.0 == *other.0
    }
}

impl<T: serde::Serialize> serde::Serialize for Shared<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

impl<T: FromIterator<A>, A> FromIterator<A> for Shared<T> {
    fn from_iter<I: IntoIterator<Item = A>>(iter: I) -> Self {
        Self::new(T::from_iter(iter))
    }
}

impl<'a, T> IntoIterator for &'a Shared<T>
where
    &'a T: IntoIterator,
{
    type Item = <&'a T as IntoIterator>::Item;
    type IntoIter = <&'a T as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        (&*self.0).into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A piece dropped (replaced) cancels its work: it lets go of what it
    /// holds at its next step and sends nothing; one kept is taken (code
    /// review 2026-12-20, M6).
    #[test]
    fn a_piece_dropped_lets_go_of_its_copy() {
        let ctx = egui::Context::default();
        let held = std::sync::Arc::new(vec![0_u8; 1 << 20]);
        let copy = held.clone();
        let begun = Cancel::default();
        let steps = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (b, s) = (begun.clone(), steps.clone());
        let piece = Piece::start(&ctx, 1, move |c| {
            b.set();
            for _ in 0..60_000 {
                if c.is_set() {
                    return None;
                }
                s.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            Some(copy.len())
        });
        let t = std::time::Instant::now();
        while !begun.is_set() {
            assert!(t.elapsed().as_secs() < 30);
            std::thread::yield_now();
        }
        drop(piece);
        while std::sync::Arc::strong_count(&held) > 1 {
            assert!(t.elapsed().as_secs() < 30, "the copy still held");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(steps.load(std::sync::atomic::Ordering::Relaxed) < 60_000);
        // One kept: taken.
        let piece = Piece::start(&ctx, 2, |_| Some(7));
        let made = loop {
            if let Some(made) = piece.poll() {
                break made;
            }
            assert!(t.elapsed().as_secs() < 30);
            std::thread::yield_now();
        };
        assert_eq!(made, Some(7));
    }
}
