// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The vegetation check of a point cloud, a batch of points at a time: the
//! points are checked as they are read and let go, never all held
//! (2026-12-29: the same for `ohl lidar vegetation` and for the window of
//! OHL-Design, which held every vegetation point of the routes checked, 16
//! bytes each).
//!
//! The results are those of every point checked at once, to the last bit:
//! each point is checked once, whole, against every span it can count for
//! ([`VegetationCheck`]), and what is kept of several points does not
//! depend on how they are shared out.

use std::time::{Duration, Instant};

use ohl_clearance::vegetation::VegetationCheck;
use ohl_core::budget::{Budget, CancelToken};
use ohl_lidar::Corridor;
use ohl_pointcloud::PointSource;
use ohl_terrain::Terrain;

/// A vegetation point: whole millimetres from an origin, and its class.
pub type Point = ([i32; 3], u8);

/// How long reading the points may take beside checking them: about a
/// minute per 10⁸ points from LAZ.
pub const READING: Duration = Duration::from_secs(1800);

/// `p` in whole millimetres from `origin`: what is checked, and so what
/// everything about the points goes by.
pub fn millimetres(p: [f64; 3], origin: [f64; 3]) -> [i32; 3] {
    [0, 1, 2].map(|k| ((p[k] - origin[k]) * 1000.0).round() as i32)
}

/// Where [`millimetres`] lie.
pub fn metres(p: [i32; 3], origin: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| f64::from(p[k]) / 1000.0 + origin[k])
}

/// What is read and checked.
pub struct Batches<'a> {
    /// The points.
    pub source: &'a dyn PointSource,
    /// Where they are read.
    pub area: &'a Corridor,
    /// Their classes.
    pub classes: &'a [u8],
    /// What their millimetres are counted from.
    pub origin: [f64; 3],
    /// The ground, for falling trees.
    pub ground: Option<&'a Terrain>,
    /// The most points held (16 bytes each).
    pub size: usize,
    /// How long the checks may take together; the reading [`READING`] more.
    pub limit: Duration,
    /// Stops it; cancelled as well where a check fails, to end the reading.
    pub cancel: CancelToken,
}

/// Reads the points of `b` and checks them with `check`. Every one is
/// checked, or it is an error.
///
/// Expected cost: that of the points ([`VegetationCheck`]; up to some
/// 0.1 ms of processor a tree that could fall in), a batch on every core.
/// Exit clause: [`Batches::limit`], [`Batches::cancel`].
pub fn check(check: &mut VegetationCheck, b: &Batches<'_>) -> Result<(), String> {
    let mut spent = Duration::ZERO;
    let mut go = |batch: &mut Vec<Point>| -> Result<(), String> {
        let started = Instant::now();
        let budget = Budget::new()
            .time_limit(b.limit.saturating_sub(spent))
            .cancel_token(b.cancel.clone());
        let origin = b.origin;
        let point = |(p, c): &Point| {
            let [x, y, z] = metres(*p, origin);
            (x, y, z, *c)
        };
        let done = check.visit_parallel(b.ground, batch, point, &budget);
        spent += started.elapsed();
        batch.clear();
        done
    };
    let size = b.size.max(1);
    let mut batch: Vec<Point> = Vec::with_capacity(size.min(1 << 22));
    let mut failed = None;
    let read = b.source.visit(
        Some(b.area),
        Some(b.classes),
        // (The checks run between the points read.)
        &Budget::new()
            .time_limit(READING + b.limit)
            .cancel_token(b.cancel.clone()),
        &mut |x, y, z, c| {
            if failed.is_some() {
                return;
            }
            batch.push((millimetres([x, y, z], b.origin), c));
            if batch.len() == size
                && let Err(e) = go(&mut batch)
            {
                failed = Some(e);
                b.cancel.cancel();
            }
        },
    );
    if let Some(e) = failed {
        return Err(e);
    }
    read?;
    go(&mut batch)
}
