// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A selection of a stored cloud's points as a **description**, not a
//! list of points drawn (O41 phase 2): areas drawn in plan, a height band
//! above or below a surface, classes, an intensity range, return numbers,
//! combined by add, subtract, intersect and invert. It is evaluated
//! against the store block by block, so it reaches every point of the
//! cloud — not only those a view draws.
//!
//! A [`Selection`] is a list of [`Step`]s applied in order to a set that
//! starts empty: *add* (union), *subtract* (difference), *intersect*;
//! then, when [`Selection::invert`], everything else of the cloud. Each
//! step's [`Filter`] holds a point when every criterion it gives holds
//! (a criterion not given holds for every point).
//!
//! **Exact per point.** A point is decided from its stored integer
//! coordinates (the cloud's scale) and its stored class, intensity and
//! returns:
//! - An [`Area`] is a closed polygon in plan: a point within half the
//!   cloud's scale of an edge is *inside* (its edge belongs to it), so
//!   *outside* is everything not inside — a point on the edge is never
//!   both or neither.
//! - A [`Band`] holds a point whose height above the surface there
//!   (negative: below) lies between `from` and `to`, both included. Where
//!   the surface has no height (outside its triangles) the point is not
//!   in the band: such points are counted ([`Counts::no_surface`]) and
//!   said.
//! - Classes, the intensity range (both ends included) and the return
//!   numbers are compared as stored.
//!
//! **Blocks skipped.** Each block (a chunk of the plan and a class) is
//! first decided as a whole from its chunk's rectangle and its class:
//! wholly out (not read), wholly in (counted from its stored count when
//! only counting), or partly (read and decided point by point). Only the
//! area (a rectangle with no edge of the polygon through it, enlarged by
//! the half scale, lies wholly inside or outside) and the classes decide a
//! block whole; the band, the intensity and the returns are always
//! decided per point. The result is the same as deciding every point.
//!
//! Withheld points ([`crate::edit`]) are selected apart ([`Of::Withheld`]:
//! to restore them), never together with the others.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use rusqlite::{Connection, params};

use crate::codec::{self, Columns};
use crate::edit::{StoredPoint, Watch, cloud_named, has_withheld_table};
use crate::{CloudInfo, StoreError, err};

/// A surface heights are taken from (a terrain surface of the project):
/// its height at (x, y), m, none outside it.
pub trait Surface: Sync {
    /// The height at (x, y), m; none where it has none.
    fn height(&self, x: f64, y: f64) -> Option<f64>;
}

impl<F: Fn(f64, f64) -> Option<f64> + Sync> Surface for F {
    fn height(&self, x: f64, y: f64) -> Option<f64> {
        self(x, y)
    }
}

/// An area drawn in plan (A1): a closed polygon, its points inside or
/// outside.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    /// Its corners in order, project coordinates (x, y), m; closed from
    /// the last back to the first.
    pub corners: Vec<[f64; 2]>,
    /// The points inside (else those outside).
    pub inside: bool,
}

/// A height band above or below a surface (A4): the points whose height
/// above the surface lies between `from` and `to` (m, both included;
/// negative: below it).
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    /// The surface, by its name in the project.
    pub surface: String,
    /// The lowest height above the surface, m.
    pub from: f64,
    /// The highest height above the surface, m.
    pub to: f64,
}

/// Return numbers (A5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Returns {
    /// Return numbers from the first to the second, both included (1:
    /// the first return of a pulse).
    Numbers(u8, u8),
    /// The last return of its pulse (its number is the pulse's number of
    /// returns).
    Last,
}

/// What a step holds: the points meeting every criterion given.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Filter {
    /// In or out of an area drawn.
    pub area: Option<Area>,
    /// In a height band above or below a surface.
    pub band: Option<Band>,
    /// Of these classes.
    pub classes: Option<Vec<u8>>,
    /// Of an intensity from the first to the second, both included.
    pub intensity: Option<(u16, u16)>,
    /// Of these return numbers.
    pub returns: Option<Returns>,
}

/// How a step combines with the set before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// The points of the step added (union).
    Add,
    /// The points of the step taken away (difference).
    Subtract,
    /// Only the points also in the step kept (intersection).
    Intersect,
}

impl Op {
    /// Its name, as the window shows it.
    pub fn name(self) -> &'static str {
        match self {
            Op::Add => "add",
            Op::Subtract => "subtract",
            Op::Intersect => "intersect",
        }
    }
}

/// One step of a selection.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// How it combines with the set before it.
    pub op: Op,
    /// The points it holds.
    pub filter: Filter,
}

/// A selection: its steps in order, from an empty set; inverted at the
/// end when `invert`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Selection {
    /// The steps, in order.
    pub steps: Vec<Step>,
    /// Everything else of the cloud instead (applied last).
    pub invert: bool,
}

/// Which points of a cloud a selection looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    /// The points (not withheld): those the views draw and checks read.
    Points,
    /// The withheld points (to restore them).
    Withheld,
}

/// What a selection holds, counted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Counts {
    /// Points per class.
    pub per_class: BTreeMap<u8, u64>,
    /// Points looked at for a height band where the surface has none
    /// (outside it): never in the band.
    pub no_surface: u64,
    /// Blocks read and decided point by point.
    pub blocks_read: usize,
    /// Blocks wholly in (counted, or all their points taken, without a
    /// test per point).
    pub blocks_whole: usize,
    /// Blocks wholly out (not read).
    pub blocks_skipped: usize,
    /// The points of the cloud looked at in all ([`Of`]).
    pub points: u64,
}

impl Counts {
    /// Points selected.
    pub fn total(&self) -> u64 {
        self.per_class.values().sum()
    }
}

/// The points selected in one block, as stored.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    /// The block: chunk x, chunk y, class.
    pub block: (i64, i64, u8),
    /// Each point with its index in the block, by index going up.
    pub points: Vec<(u64, StoredPoint)>,
}

impl Selection {
    /// Why it cannot be evaluated: an area of fewer than three corners or
    /// of no area, a coordinate or height not a number, a band or range
    /// upside down, no class ticked, a return number out of 1–15.
    pub fn check(&self) -> Result<(), String> {
        for (k, s) in self.steps.iter().enumerate() {
            let at = |m: &str| format!("step {}: {m}", k + 1);
            let f = &s.filter;
            if let Some(a) = &f.area {
                if a.corners.len() < 3 {
                    return Err(at("an area needs at least three corners"));
                }
                if a.corners.iter().flatten().any(|v| !v.is_finite()) {
                    return Err(at("an area's corners must be numbers"));
                }
                if polygon_area(&a.corners).abs() < 1e-9 {
                    return Err(at("the area drawn encloses nothing"));
                }
            }
            if let Some(b) = &f.band {
                if !(b.from.is_finite() && b.to.is_finite()) {
                    return Err(at("a band's heights must be numbers"));
                }
                if b.from > b.to {
                    return Err(at("a band's lower height is above its upper height"));
                }
            }
            if f.classes.as_ref().is_some_and(Vec::is_empty) {
                return Err(at("no class ticked"));
            }
            if let Some((lo, hi)) = f.intensity
                && lo > hi
            {
                return Err(at("the intensity range is upside down"));
            }
            if let Some(Returns::Numbers(lo, hi)) = f.returns
                && !(1 <= lo && lo <= hi && hi <= 15)
            {
                return Err(at(
                    "return numbers run from 1 to 15, the first not above the last",
                ));
            }
        }
        Ok(())
    }

    /// The surfaces its bands name (each once).
    pub fn surfaces(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for s in &self.steps {
            if let Some(b) = &s.filter.band
                && !out.contains(&b.surface.as_str())
            {
                out.push(&b.surface);
            }
        }
        out
    }

    /// The selection in words (for the window and the log).
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        for (k, s) in self.steps.iter().enumerate() {
            let f = &s.filter;
            let mut c = Vec::new();
            if let Some(a) = &f.area {
                c.push(format!(
                    "{} an area of {} corners",
                    if a.inside { "inside" } else { "outside" },
                    a.corners.len()
                ));
            }
            if let Some(b) = &f.band {
                c.push(format!(
                    "{:.2} to {:.2} m above {}",
                    b.from, b.to, b.surface
                ));
            }
            if let Some(cl) = &f.classes {
                let names: Vec<String> = cl.iter().map(u8::to_string).collect();
                c.push(format!("class {}", names.join(", ")));
            }
            if let Some((lo, hi)) = f.intensity {
                c.push(format!("intensity {lo}–{hi}"));
            }
            match f.returns {
                Some(Returns::Numbers(lo, hi)) if lo == hi => c.push(format!("return {lo}")),
                Some(Returns::Numbers(lo, hi)) => c.push(format!("returns {lo}–{hi}")),
                Some(Returns::Last) => c.push("last returns".into()),
                None => {}
            }
            let what = if c.is_empty() {
                "every point".to_owned()
            } else {
                c.join(", ")
            };
            parts.push(if k == 0 && s.op == Op::Add {
                what
            } else {
                format!("{} {what}", s.op.name())
            });
        }
        let mut out = if parts.is_empty() {
            "no point".to_owned()
        } else {
            parts.join("; ")
        };
        if self.invert {
            out = format!("everything but ({out})");
        }
        out
    }
}

/// Twice the signed area of a polygon, m².
fn polygon_area(c: &[[f64; 2]]) -> f64 {
    let n = c.len();
    // From its first corner: with the coordinates themselves (millions of
    // metres) an area of a few square millimetres was lost to rounding
    // (2026-12-18: the footprint of a file of one point refused).
    let Some(&o) = c.first() else {
        return 0.0;
    };
    (0..n)
        .map(|i| {
            let (a, b) = (c[i], c[(i + 1) % n]);
            let (a, b) = ([a[0] - o[0], a[1] - o[1]], [b[0] - o[0], b[1] - o[1]]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// Whether a block, or a criterion, holds none, some or all of a block's
/// points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tri {
    No,
    Some,
    All,
}

impl Tri {
    fn and(self, o: Tri) -> Tri {
        match (self, o) {
            (Tri::No, _) | (_, Tri::No) => Tri::No,
            (Tri::All, Tri::All) => Tri::All,
            _ => Tri::Some,
        }
    }

    fn or(self, o: Tri) -> Tri {
        match (self, o) {
            (Tri::All, _) | (_, Tri::All) => Tri::All,
            (Tri::No, Tri::No) => Tri::No,
            _ => Tri::Some,
        }
    }

    fn not(self) -> Tri {
        match self {
            Tri::No => Tri::All,
            Tri::All => Tri::No,
            Tri::Some => Tri::Some,
        }
    }
}

/// An area made ready: its corners, the half scale an edge holds.
struct Polygon<'a> {
    c: &'a [[f64; 2]],
    inside: bool,
    eps: f64,
}

impl Polygon<'_> {
    /// Whether (x, y) lies in the closed polygon (within `eps` of an edge:
    /// in).
    fn holds(&self, x: f64, y: f64) -> bool {
        let n = self.c.len();
        let mut odd = false;
        for i in 0..n {
            let (a, b) = (self.c[i], self.c[(i + 1) % n]);
            if near_segment([x, y], a, b, self.eps) {
                return true;
            }
            if (a[1] > y) != (b[1] > y) {
                let t = (y - a[1]) / (b[1] - a[1]);
                if x < a[0] + t * (b[0] - a[0]) {
                    odd = !odd;
                }
            }
        }
        odd
    }

    /// The criterion at (x, y).
    fn at(&self, x: f64, y: f64) -> bool {
        self.holds(x, y) == self.inside
    }

    /// The criterion over the rectangle `lo`–`hi`: whole when no edge
    /// passes through it (enlarged by `eps`), then as its centre.
    fn over(&self, lo: [f64; 2], hi: [f64; 2]) -> Tri {
        let (lo, hi) = (
            [lo[0] - 2.0 * self.eps, lo[1] - 2.0 * self.eps],
            [hi[0] + 2.0 * self.eps, hi[1] + 2.0 * self.eps],
        );
        let n = self.c.len();
        if (0..n).any(|i| segment_meets_rect(self.c[i], self.c[(i + 1) % n], lo, hi)) {
            return Tri::Some;
        }
        if self.at(0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])) {
            Tri::All
        } else {
            Tri::No
        }
    }
}

/// Whether `p` lies within `eps` of the segment `a`–`b`.
fn near_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2], eps: f64) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
    ex * ex + ey * ey <= eps * eps
}

/// Whether the segment `a`–`b` meets the rectangle `lo`–`hi` (clipped as
/// Liang and Barsky clip a line).
fn segment_meets_rect(a: [f64; 2], b: [f64; 2], lo: [f64; 2], hi: [f64; 2]) -> bool {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for k in 0..2 {
        if d[k] == 0.0 {
            if a[k] < lo[k] || a[k] > hi[k] {
                return false;
            }
            continue;
        }
        let (mut u, mut v) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
        if u > v {
            std::mem::swap(&mut u, &mut v);
        }
        t0 = t0.max(u);
        t1 = t1.min(v);
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// A filter made ready.
struct Ready<'a> {
    area: Option<Polygon<'a>>,
    band: Option<(&'a dyn Surface, f64, f64)>,
    classes: Option<[bool; 256]>,
    intensity: Option<(u16, u16)>,
    returns: Option<Returns>,
}

/// One point as a filter looks at it.
struct At {
    p: [f64; 3],
    intensity: u16,
    returns: u8,
}

impl Ready<'_> {
    /// The filter over block (chunk `lo`–`hi`, `class`).
    fn over(&self, lo: [f64; 2], hi: [f64; 2], class: u8) -> Tri {
        let mut t = Tri::All;
        if let Some(c) = &self.classes
            && !c[class as usize]
        {
            return Tri::No;
        }
        if let Some(a) = &self.area {
            t = t.and(a.over(lo, hi));
        }
        if self.band.is_some() || self.returns.is_some() {
            t = t.and(Tri::Some);
        }
        if let Some((lo, hi)) = self.intensity
            && !(lo == 0 && hi == u16::MAX)
        {
            t = t.and(Tri::Some);
        }
        t
    }

    /// The filter at one point (its class decided by the block); `no
    /// surface` set when a band met no surface there.
    fn at(&self, q: &At, no_surface: &mut bool) -> bool {
        if let Some((lo, hi)) = self.intensity
            && !(lo <= q.intensity && q.intensity <= hi)
        {
            return false;
        }
        match self.returns {
            Some(Returns::Numbers(lo, hi)) => {
                let r = q.returns >> 4;
                if !(lo <= r && r <= hi) {
                    return false;
                }
            }
            Some(Returns::Last) => {
                let (r, n) = (q.returns >> 4, q.returns & 0x0f);
                if !(n > 0 && r == n) {
                    return false;
                }
            }
            None => {}
        }
        if let Some(a) = &self.area
            && !a.at(q.p[0], q.p[1])
        {
            return false;
        }
        if let Some((s, from, to)) = self.band {
            match s.height(q.p[0], q.p[1]) {
                Some(h) => {
                    let d = q.p[2] - h;
                    if !(from <= d && d <= to) {
                        return false;
                    }
                }
                None => {
                    *no_surface = true;
                    return false;
                }
            }
        }
        true
    }
}

/// A selection made ready against a cloud.
struct Plan<'a> {
    steps: Vec<(Op, Ready<'a>)>,
    invert: bool,
}

impl Plan<'_> {
    fn over(&self, lo: [f64; 2], hi: [f64; 2], class: u8) -> (Tri, Vec<Tri>) {
        let each: Vec<Tri> = self
            .steps
            .iter()
            .map(|(_, f)| f.over(lo, hi, class))
            .collect();
        let mut t = Tri::No;
        for ((op, _), f) in self.steps.iter().zip(&each) {
            t = match op {
                Op::Add => t.or(*f),
                Op::Subtract => t.and(f.not()),
                Op::Intersect => t.and(*f),
            };
        }
        (if self.invert { t.not() } else { t }, each)
    }

    /// Whether the point is selected (`each`: the steps over its block);
    /// `no_surface` set when a band met no surface there.
    fn at(&self, each: &[Tri], q: &At, no_surface: &mut bool) -> bool {
        let mut s = false;
        for ((op, f), t) in self.steps.iter().zip(each) {
            // Each step decided only when it can change the set.
            let wanted = match op {
                Op::Add => !s,
                Op::Subtract | Op::Intersect => s,
            };
            if !wanted {
                continue;
            }
            let v = match t {
                Tri::No => false,
                Tri::All => true,
                Tri::Some => f.at(q, no_surface),
            };
            s = match op {
                Op::Add => v,
                Op::Subtract => !v,
                Op::Intersect => v,
            };
        }
        s != self.invert
    }
}

/// A block listed: id, chunk x, chunk y, class, count.
type Listed = (i64, i64, i64, u8, u64);

/// What a block read gives.
struct Done {
    counts: BTreeMap<u8, u64>,
    no_surface: u64,
    picked: Option<Picked>,
}

/// Points read in one batch before they are decided in parallel.
const BATCH: u64 = 2_000_000;

/// Evaluates `sel` on `cloud` (`of`: its points or its withheld points),
/// the surfaces of its bands found in `surfaces` by name: the counts per
/// class, and when `collect` the points selected block by block. `watch`
/// counts the points looked at (the whole cloud's in all, those of the
/// blocks skipped too) and stops it (refused, [`Watch::STOPPED`]).
///
/// Cost: listing the blocks, then reading and deciding those partly in
/// (~10⁷ points a second per core, on up to 8 cores); a block wholly in
/// is read only when `collect`. Refused: [`Selection::check`], a surface
/// not found.
pub fn evaluate(
    conn: &Connection,
    cloud: &CloudInfo,
    sel: &Selection,
    surfaces: &[(&str, &dyn Surface)],
    of: Of,
    collect: bool,
    watch: Option<&Watch>,
) -> Result<(Counts, Vec<Picked>), StoreError> {
    sel.check().map_err(err)?;
    let eps = 0.5 * cloud.scale;
    let mut steps = Vec::with_capacity(sel.steps.len());
    for s in &sel.steps {
        let f = &s.filter;
        let band = match &f.band {
            Some(b) => {
                let found = surfaces
                    .iter()
                    .find(|(n, _)| *n == b.surface)
                    .ok_or_else(|| {
                        err(format!("no surface \"{}\" for the height band", b.surface))
                    })?;
                Some((found.1, b.from, b.to))
            }
            None => None,
        };
        let classes = f.classes.as_ref().map(|cs| {
            let mut w = [false; 256];
            for &c in cs {
                w[c as usize] = true;
            }
            w
        });
        steps.push((
            s.op,
            Ready {
                area: f.area.as_ref().map(|a| Polygon {
                    c: &a.corners,
                    inside: a.inside,
                    eps,
                }),
                band,
                classes,
                intensity: f.intensity,
                returns: f.returns,
            },
        ));
    }
    let plan = Plan {
        steps,
        invert: sel.invert,
    };
    let table = match of {
        Of::Points => "pointcloud_block",
        Of::Withheld if has_withheld_table(conn)? => "pointcloud_withheld",
        Of::Withheld => return Ok((Counts::default(), Vec::new())),
    };
    let listed: Vec<Listed> = conn
        .prepare(&format!(
            "SELECT id, cx, cy, class, count FROM {table} WHERE cloud = ?1 ORDER BY cx, cy, class"
        ))?
        .query_map(params![cloud.id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get::<_, i64>(3)? as u8,
                r.get::<_, i64>(4)?.max(0) as u64,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let c = cloud.chunk_size;
    let mut counts = Counts::default();
    let mut picked = Vec::new();
    // Blocks to read: (listed, the steps over it, whole).
    let mut batch: Vec<(Listed, Vec<Tri>, bool)> = Vec::new();
    let mut held = 0u64;
    let units = (c / cloud.scale).round() as i64;
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8);
    let flush = |batch: &mut Vec<(Listed, Vec<Tri>, bool)>,
                 counts: &mut Counts,
                 picked: &mut Vec<Picked>|
     -> Result<(), StoreError> {
        let done = read_batch(conn, table, &plan, units, cloud, batch, collect, threads)?;
        for d in done {
            for (k, n) in d.counts {
                *counts.per_class.entry(k).or_default() += n;
            }
            counts.no_surface += d.no_surface;
            if let Some(p) = d.picked
                && !p.points.is_empty()
            {
                picked.push(p);
            }
        }
        if let Some(w) = watch {
            let n: u64 = batch.iter().map(|b| b.0.4).sum();
            w.done.fetch_add(n, Ordering::Relaxed);
            if w.stop.is_cancelled() {
                return Err(err(Watch::STOPPED));
            }
        }
        batch.clear();
        Ok(())
    };
    for l in listed {
        let (_, cx, cy, class, n) = l;
        counts.points += n;
        let lo = [cx as f64 * c, cy as f64 * c];
        let hi = [(cx + 1) as f64 * c, (cy + 1) as f64 * c];
        let (t, each) = plan.over(lo, hi, class);
        match t {
            Tri::No => {
                counts.blocks_skipped += 1;
                if let Some(w) = watch {
                    w.done.fetch_add(n, Ordering::Relaxed);
                }
                continue;
            }
            Tri::All if !collect => {
                counts.blocks_whole += 1;
                *counts.per_class.entry(class).or_default() += n;
                if let Some(w) = watch {
                    w.done.fetch_add(n, Ordering::Relaxed);
                }
                continue;
            }
            Tri::All => counts.blocks_whole += 1,
            Tri::Some => counts.blocks_read += 1,
        }
        held += n;
        batch.push((l, each, t == Tri::All));
        if held >= BATCH {
            flush(&mut batch, &mut counts, &mut picked)?;
            held = 0;
        }
    }
    flush(&mut batch, &mut counts, &mut picked)?;
    if let Some(w) = watch
        && w.stop.is_cancelled()
    {
        return Err(err(Watch::STOPPED));
    }
    Ok((counts, picked))
}

/// Reads the blocks of `batch` (sequentially: one connection) and decides
/// their points on `threads` cores.
#[allow(clippy::too_many_arguments)]
fn read_batch(
    conn: &Connection,
    table: &str,
    plan: &Plan<'_>,
    units: i64,
    cloud: &CloudInfo,
    batch: &[(Listed, Vec<Tri>, bool)],
    collect: bool,
    threads: usize,
) -> Result<Vec<Done>, StoreError> {
    type Raw = (i64, Vec<u8>, Option<Vec<u8>>, Option<Vec<u8>>);
    let mut stmt = conn.prepare(&format!(
        "SELECT z0, xyz, intensity, returns FROM {table} WHERE id = ?1"
    ))?;
    let raws: Vec<Raw> = batch
        .iter()
        .map(|(l, _, _)| {
            stmt.query_row(params![l.0], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
        })
        .collect::<Result<_, _>>()?;
    let withheld = table == "pointcloud_withheld";
    let one = |(((_, cx, cy, class, n), each, whole), raw): (&(Listed, Vec<Tri>, bool), &Raw)| -> Result<Done, String> {
        let n = codec::block_count(*n as i64)?;
        let (z0, xyz, intensity, returns) = raw;
        let (x, y, z) = Columns::decode_xyz(xyz, n)?;
        let int = match intensity {
            Some(b) => Columns::decode_intensity(b, n)?,
            None => vec![0; n],
        };
        let ret = match returns {
            Some(b) => Columns::decode_returns(b, n)?,
            None => vec![0; n],
        };
        let mut out = Done {
            counts: BTreeMap::new(),
            no_surface: 0,
            picked: collect.then(|| Picked {
                block: (*cx, *cy, *class),
                points: Vec::new(),
            }),
        };
        let mut chosen = 0u64;
        for i in 0..n {
            let xyz = [
                cx * units + i64::from(x[i]),
                cy * units + i64::from(y[i]),
                z0 + i64::from(z[i]),
            ];
            let q = At {
                p: xyz.map(|v| v as f64 * cloud.scale),
                intensity: int[i],
                returns: ret[i],
            };
            let mut none = false;
            let on = *whole || plan.at(each, &q, &mut none);
            if none {
                out.no_surface += 1;
            }
            if on {
                chosen += 1;
                if let Some(p) = &mut out.picked {
                    p.points.push((
                        i as u64,
                        StoredPoint {
                            xyz,
                            class: *class,
                            intensity: int[i],
                            returns: ret[i],
                            withheld,
                        },
                    ));
                }
            }
        }
        if chosen > 0 {
            out.counts.insert(*class, chosen);
        }
        Ok(out)
    };
    let jobs: Vec<_> = batch.iter().zip(&raws).collect();
    let per = jobs.len().div_ceil(threads.max(1)).max(1);
    let parts: Vec<Result<Vec<Done>, String>> = std::thread::scope(|s| {
        let handles: Vec<_> = jobs
            .chunks(per)
            .map(|part| s.spawn(move || part.iter().map(|j| one(*j)).collect()))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a selection thread"))
            .collect()
    });
    let mut out = Vec::with_capacity(batch.len());
    for p in parts {
        out.extend(p.map_err(err)?);
    }
    Ok(out)
}

impl crate::Store {
    /// [`evaluate`] on cloud `name`.
    #[allow(clippy::too_many_arguments)]
    pub fn select(
        &self,
        name: &str,
        sel: &Selection,
        surfaces: &[(&str, &dyn Surface)],
        of: Of,
        collect: bool,
        watch: Option<&Watch>,
    ) -> Result<(Counts, Vec<Picked>), StoreError> {
        let _one = crate::importing::one_state(&self.conn)?;
        let cloud = cloud_named(&self.conn, name)?;
        evaluate(&self.conn, &cloud, sel, surfaces, of, collect, watch)
    }
}
