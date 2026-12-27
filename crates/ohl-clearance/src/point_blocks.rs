// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The points of the point rules checked on every core (2026-12-27: one
//! thread took three quarters of a check of the wires against 200 million
//! points).
//!
//! The points come one after another from the caller's reader. They are
//! numbered and handed out in blocks of [`BLOCK`]; each core checks the
//! blocks it takes with a check of its own ([`PointCheck`], empty), and
//! remembers with each smallest clearance the number of its point. The
//! checks are then put together: per wire and measure the smallest
//! clearance, of equal ones that of the first point; the counts added up
//! (whole numbers). That is what one point after another gives, to the
//! last bit, however the blocks were shared out: the bounds by which a
//! wire piece is passed over ([`PointCheck`]) lie below the clearance by
//! more than its rounding, so that what is passed over never depends on
//! the points checked before.

use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex};

use crate::checks::{PointCheck, PointEvent, WireSet};

/// Points in a block.
const BLOCK: usize = 1 << 16;

/// A point and its class.
type Point = ([f64; 3], u8);

/// A block of points and the number of its first one.
type Block = (u64, Vec<Point>);

/// Calls its argument with each point (x, y, z, class).
pub(crate) type Feed<'a> =
    &'a mut dyn FnMut(&mut dyn FnMut(f64, f64, f64, u8)) -> Result<(), String>;

/// A core's own check of a rule.
struct Own<'a> {
    check: PointCheck,
    set: &'a WireSet,
    /// The number of the point of each wire's smallest clearance
    /// (vertical, radial).
    of: Vec<[u64; 2]>,
    events: Vec<PointEvent>,
}

impl Own<'_> {
    /// Takes point number `n` (from 1, rising).
    fn visit(&mut self, n: u64, &(p, class): &Point) {
        if (self.check).visit_as(self.set, n, p, class, &mut self.events) {
            for e in self.events.iter().filter(|e| e.hit.is_some()) {
                self.of[e.item as usize][e.measure as usize] = n;
            }
        }
    }
}

/// Each check of `checks` (its wires in `sets`, both or neither) of every
/// point `feed` gives, on every core: the results of
/// [`PointCheck::visit`] of one point after another. An error of `feed` is
/// returned (the results are then not all there).
///
/// Expected cost: about 0.1 µs a point and rule, on every core but those
/// left free ([`ohl_core::parallel::count`]). Exit clause: the reader's,
/// which waits while [`BLOCK`]s are being checked.
pub(crate) fn check_points(
    checks: &mut [Option<PointCheck>],
    sets: &[Option<WireSet>],
    feed: Feed<'_>,
) -> Result<(), String> {
    check_points_on(ohl_core::parallel::count(), BLOCK, checks, sets, feed)
}

/// [`check_points`] on `threads` threads, `size` points in a block.
pub(crate) fn check_points_on(
    threads: usize,
    size: usize,
    checks: &mut [Option<PointCheck>],
    sets: &[Option<WireSet>],
    feed: Feed<'_>,
) -> Result<(), String> {
    let one = |checks: &mut [Option<PointCheck>], (p, class): Point| {
        for (check, set) in checks.iter_mut().zip(sets) {
            if let (Some(check), Some(set)) = (check, set) {
                check.visit(set, p[0], p[1], p[2], class);
            }
        }
    };
    if threads < 2 {
        return feed(&mut |x, y, z, c| one(checks, ([x, y, z], c)));
    }
    // The points of the block begun, and how many were handed out.
    let mut block: Vec<Point> = Vec::with_capacity(size);
    let mut given = 0u64;
    let begun = &*checks;
    let work = |take: Arc<Mutex<Receiver<Block>>>| -> Vec<Option<Own>> {
        let mut own: Vec<Option<Own>> = begun
            .iter()
            .zip(sets)
            .map(|(check, set)| {
                let set = set.as_ref()?;
                Some(Own {
                    check: check.as_ref()?.fresh(),
                    set,
                    of: vec![[0; 2]; set.wires.len()],
                    events: Vec::new(),
                })
            })
            .collect();
        loop {
            // (Held for the taking only.)
            let next = take.lock().map(|t| t.recv());
            let Ok(Ok((first, points))) = next else {
                return own;
            };
            for (n, p) in (first..).zip(&points) {
                own.iter_mut().flatten().for_each(|o| o.visit(n, p));
            }
        }
    };
    let (fed, parts) = std::thread::scope(|s| {
        // (Some blocks waiting: neither the reader nor a core stands
        // still for the other. Held by the cores alone once they run: were
        // every one gone by a panic, the reader is not kept waiting.)
        let (give, take) = sync_channel::<Block>(2 * threads);
        let mut take = Some(take);
        let mut cores = Vec::new();
        let fed = feed(&mut |x, y, z, c| {
            block.push(([x, y, z], c));
            if block.len() < size {
                return;
            }
            if let Some(t) = take.take() {
                let t = Arc::new(Mutex::new(t));
                let work = &work;
                cores.extend((0..threads).map(|_| {
                    let t = t.clone();
                    s.spawn(move || work(t))
                }));
            }
            let full = std::mem::replace(&mut block, Vec::with_capacity(size));
            let first = given + 1;
            given += full.len() as u64;
            let _ = give.send((first, full));
        });
        drop(give);
        let parts: Vec<Vec<Option<Own>>> = cores
            .into_iter()
            .map(|c| c.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect();
        (fed, parts)
    });
    fed?;
    // Put together: the smallest, of equal ones the first point's.
    let mut merged: Vec<_> = (checks.iter())
        .map(|c| vec![[0u64; 2]; c.as_ref().map_or(0, |c| c.results.len())])
        .collect();
    for part in parts {
        for ((check, own), of) in checks.iter_mut().zip(part).zip(&mut merged) {
            if let (Some(check), Some(own)) = (check, own) {
                check.take_in(own.check, &own.of, of);
            }
        }
    }
    for check in checks.iter_mut().flatten() {
        check.offered += given;
    }
    // The last points, less than a block, in their turn after them.
    for p in block {
        one(checks, p);
    }
    Ok(())
}
