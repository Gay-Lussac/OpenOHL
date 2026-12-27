// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The vegetation points found, held small** (2026-12-27: a finding took
//! some 500 bytes, 5.4 million of them 2.7 GB). [`FoundList`] holds them in
//! blocks, each column as small as its numbers allow: the coordinates as
//! whole steps of the survey's grid ([`Steps`]), the spans, classes and
//! positions as small whole numbers, the margins and tree bases as they
//! are. What is read back is what was put in, to the last bit: a block with
//! a coordinate that is not on the grid is held as it came.
//!
//! [`FoundBySpan`] gives the findings of a check
//! ([`crate::vegetation::VegetationCheck::finish_found`]) span by span, in
//! the order of their places, points in the same place in the order they
//! were checked in, however they were shared out between the cores.

use crate::geometry::P3;
use crate::vegetation::Found;
use crate::work_sites::{Finding, Findings};

/// Findings in a block.
const BLOCK: usize = 4096;

/// The grid coordinates are thought to lie on: the coordinate of `n` whole
/// steps is `n / per + origin`. Looked at, not relied on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steps {
    /// Steps in a metre.
    pub per: f64,
    /// Where they are counted from.
    pub origin: P3,
}

impl Steps {
    /// Whole millimetres.
    pub const MILLIMETRES: Self = Self {
        per: 1000.0,
        origin: [0.0; 3],
    };

    /// The coordinate of `n` steps along axis `k`.
    pub fn at(&self, k: usize, n: i64) -> f64 {
        n as f64 / self.per + self.origin[k]
    }

    /// The steps of `v` along axis `k`, where they give `v` back bit for
    /// bit.
    fn of(&self, k: usize, v: f64) -> Option<i64> {
        let n = ((v - self.origin[k]) * self.per).round();
        // (Beyond 2⁵³ a step is no longer whole; not a number: neither.)
        if n.is_nan() || n.abs() > 9e15 {
            return None;
        }
        let n = n as i64;
        (self.at(k, n).to_bits() == v.to_bits()).then_some(n)
    }
}

/// The points of a block.
#[derive(Debug, Clone)]
enum Points {
    /// Steps from the first point.
    Steps {
        first: [i64; 3],
        steps: Box<[[i32; 3]]>,
    },
    /// As they came.
    Plain(Box<[P3]>),
}

impl Points {
    fn of(steps: &Steps, points: &[P3]) -> Self {
        Self::on(steps, points).unwrap_or_else(|| Self::Plain(points.into()))
    }

    /// None: a point is not on the grid, or too far from the first.
    fn on(steps: &Steps, points: &[P3]) -> Option<Self> {
        let of = |p: &P3| -> Option<[i64; 3]> {
            Some([steps.of(0, p[0])?, steps.of(1, p[1])?, steps.of(2, p[2])?])
        };
        let first = of(points.first()?)?;
        let mut out = Vec::with_capacity(points.len());
        for p in points {
            let n = of(p)?;
            let d = |k: usize| i32::try_from(n[k] - first[k]).ok();
            out.push([d(0)?, d(1)?, d(2)?]);
        }
        Some(Self::Steps {
            first,
            steps: out.into(),
        })
    }

    fn at(&self, on: &Steps, i: usize) -> P3 {
        match self {
            Self::Steps { first, steps } => {
                let d = steps[i];
                [0, 1, 2].map(|k| on.at(k, first[k] + i64::from(d[k])))
            }
            Self::Plain(p) => p[i],
        }
    }
}

/// Whole numbers of a block, from the smallest one on.
#[derive(Debug, Clone)]
enum Whole {
    /// All the same.
    Same(u32),
    Bytes(u32, Box<[u8]>),
    Short(u32, Box<[u16]>),
    Long(Box<[u32]>),
}

impl Whole {
    fn of(values: &[u32]) -> Self {
        let low = values.iter().copied().min().unwrap_or(0);
        let more = values.iter().map(|v| v - low);
        match values.iter().copied().max().unwrap_or(0) - low {
            0 => Self::Same(low),
            // (Each fits, by the largest.)
            0x01..=0xff => Self::Bytes(low, more.map(|v| v as u8).collect()),
            0x100..=0xffff => Self::Short(low, more.map(|v| v as u16).collect()),
            _ => Self::Long(values.into()),
        }
    }

    fn at(&self, i: usize) -> u32 {
        match self {
            Self::Same(v) => *v,
            Self::Bytes(low, v) => low + u32::from(v[i]),
            Self::Short(low, v) => low + u32::from(v[i]),
            Self::Long(v) => v[i],
        }
    }
}

/// What the findings of a block have of one kind: those that grow in, or
/// those that fall in.
#[derive(Debug, Clone)]
struct Side {
    /// Per finding how many before it have it (none: every one has it, or
    /// none has).
    before: Option<Whole>,
    margins: Box<[f64]>,
    /// The positions ([`u32::MAX`]: none).
    positions: Whole,
}

impl Side {
    fn of(n: usize, of: impl Fn(usize) -> Option<(f64, Option<usize>)>) -> Self {
        let mut before = Vec::with_capacity(n);
        let (mut margins, mut positions) = (Vec::new(), Vec::new());
        for i in 0..n {
            before.push(margins.len() as u32);
            if let Some((m, k)) = of(i) {
                margins.push(m);
                positions.push(k.map_or(NONE, |k| k as u32));
            }
        }
        let every = margins.is_empty() || margins.len() == n;
        Self {
            before: (!every).then(|| Whole::of(&before)),
            margins: margins.into(),
            positions: Whole::of(&positions),
        }
    }

    /// The place of finding `i` in the columns.
    fn place(&self, i: usize) -> usize {
        self.before.as_ref().map_or(i, |b| b.at(i) as usize)
    }

    fn at(&self, i: usize) -> (f64, Option<usize>) {
        let i = self.place(i);
        let k = self.positions.at(i);
        (self.margins[i], (k != NONE).then_some(k as usize))
    }
}

/// No position.
const NONE: u32 = u32::MAX;

/// Findings held small.
#[derive(Debug, Clone)]
struct Block {
    points: Points,
    classes: Whole,
    spans: Whole,
    /// Bit 1: it grows in; bit 2: it falls in.
    kinds: Whole,
    grow: Side,
    fall: Side,
    /// The heights of the bases of those that fall in.
    bases: Box<[f64]>,
}

impl Block {
    fn of(steps: &Steps, all: &[(u32, Found)]) -> Self {
        let whole =
            |of: &dyn Fn(&(u32, Found)) -> u32| Whole::of(&all.iter().map(of).collect::<Vec<_>>());
        let points: Vec<P3> = all.iter().map(|f| f.1.point).collect();
        let nan = f64::NAN;
        Self {
            points: Points::of(steps, &points),
            classes: whole(&|f| u32::from(f.1.class)),
            spans: whole(&|f| f.0),
            kinds: whole(&|f| u32::from(f.1.grows) | u32::from(f.1.falls) << 1),
            grow: Side::of(all.len(), |i| {
                let f = &all[i].1;
                (f.grows).then(|| (f.grow_margin.unwrap_or(nan), f.position))
            }),
            fall: Side::of(all.len(), |i| {
                let f = &all[i].1;
                (f.falls).then(|| (f.fall_margin.unwrap_or(nan), f.fall_position))
            }),
            bases: (all.iter().filter(|f| f.1.falls))
                .map(|f| f.1.base.map_or(nan, |b| b[2]))
                .collect(),
        }
    }

    fn at(&self, steps: &Steps, i: usize) -> Found {
        let point = self.points.at(steps, i);
        let kinds = self.kinds.at(i);
        let grow = (kinds & 1 != 0).then(|| self.grow.at(i));
        let fall = (kinds & 2 != 0).then(|| self.fall.at(i));
        Found {
            point,
            class: self.classes.at(i) as u8,
            grow_margin: grow.map(|g| g.0),
            fall_margin: fall.map(|f| f.0),
            grows: grow.is_some(),
            falls: fall.is_some(),
            position: grow.and_then(|g| g.1),
            fall_position: fall.and_then(|f| f.1),
            // (A tree stands straight below its top.)
            base: fall.map(|_| [point[0], point[1], self.bases[self.fall.place(i)]]),
        }
    }
}

/// Findings, each of a span (the caller's number), in the order they were
/// put in. Of each: its margins and positions of the kinds it is of, and
/// the base straight below it where it falls in.
#[derive(Debug, Clone)]
pub struct FoundList {
    steps: Steps,
    full: Vec<Block>,
    /// The block begun, as they came.
    open: Vec<(u32, Found)>,
}

impl Default for FoundList {
    fn default() -> Self {
        Self::new(Steps::MILLIMETRES)
    }
}

impl FoundList {
    /// None yet; their coordinates are thought to lie on `steps`.
    pub fn new(steps: Steps) -> Self {
        Self {
            steps,
            full: Vec::new(),
            open: Vec::new(),
        }
    }

    /// The grid their coordinates are thought to lie on.
    pub fn steps(&self) -> Steps {
        self.steps
    }

    /// Takes the finding `f` of span `span`.
    pub fn push(&mut self, span: u32, f: Found) {
        self.open.push((span, f));
        if self.open.len() == BLOCK {
            self.full.push(Block::of(&self.steps, &self.open));
            self.open.clear();
        }
    }

    /// No more are put in: the last ones held small too.
    pub fn close(&mut self) {
        self.open.shrink_to_fit();
    }

    /// How many.
    pub fn len(&self) -> usize {
        self.full.len() * BLOCK + self.open.len()
    }

    /// None at all.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The `i`th finding and its span.
    pub fn get(&self, i: usize) -> (u32, Found) {
        let k = i % BLOCK;
        match self.full.get(i / BLOCK) {
            Some(b) => (b.spans.at(k), b.at(&self.steps, k)),
            None => self.open[k],
        }
    }

    /// The `i`th finding's point.
    pub fn point(&self, i: usize) -> P3 {
        let k = i % BLOCK;
        match self.full.get(i / BLOCK) {
            Some(b) => b.points.at(&self.steps, k),
            None => self.open[k].1.point,
        }
    }

    /// The `i`th finding's span.
    pub fn span(&self, i: usize) -> u32 {
        let k = i % BLOCK;
        match self.full.get(i / BLOCK) {
            Some(b) => b.spans.at(k),
            None => self.open[k].0,
        }
    }

    /// Every one, with its span.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (u32, Found)> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }

    /// The bytes they take.
    pub fn bytes(&self) -> usize {
        let whole = |w: &Whole| match w {
            Whole::Same(_) => 0,
            Whole::Bytes(_, v) => v.len(),
            Whole::Short(_, v) => 2 * v.len(),
            Whole::Long(v) => 4 * v.len(),
        };
        let side = |s: &Side| {
            s.before.as_ref().map_or(0, whole) + 8 * s.margins.len() + whole(&s.positions)
        };
        let block = |b: &Block| {
            let points = match &b.points {
                Points::Steps { steps, .. } => std::mem::size_of_val(&steps[..]),
                Points::Plain(p) => std::mem::size_of_val(&p[..]),
            };
            std::mem::size_of::<Block>()
                + points
                + whole(&b.classes)
                + whole(&b.spans)
                + whole(&b.kinds)
                + side(&b.grow)
                + side(&b.fall)
                + 8 * b.bases.len()
        };
        self.full.iter().map(block).sum::<usize>()
            + self.open.capacity() * std::mem::size_of::<(u32, Found)>()
    }
}

/// Which points were checked when: the call and the block of its points.
type When = (u32, u64);

/// The findings of one core, in the order it met them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Met {
    list: FoundList,
    /// From which finding on they are of which points.
    marks: Vec<(usize, When)>,
}

impl Met {
    pub(crate) fn new(steps: Steps) -> Self {
        Self {
            list: FoundList::new(steps),
            marks: Vec::new(),
        }
    }

    pub(crate) fn steps(&self) -> Steps {
        self.list.steps
    }

    /// Takes the finding `f` of span `span`, met among the points `when`
    /// (no earlier than those before it).
    pub(crate) fn push(&mut self, when: When, span: u32, f: Found) {
        if self.marks.last().is_none_or(|m| m.1 != when) {
            self.marks.push((self.list.len(), when));
        }
        self.list.push(span, f);
    }

    /// When finding `i` was met.
    fn when(&self, i: usize) -> When {
        let k = self.marks.partition_point(|m| m.0 <= i);
        self.marks[k - 1].1
    }
}

/// The findings of a check, span by span.
#[derive(Debug, Clone)]
pub struct FoundBySpan {
    met: Vec<Met>,
    /// Where each of `met` begins in the numbers of `order`.
    begins: Vec<usize>,
    order: Vec<u32>,
    /// Where each span's begin in `order`, and the end.
    starts: Vec<usize>,
}

impl FoundBySpan {
    /// The findings `met`, of `spans` spans, put in order.
    ///
    /// Expected cost: about 1 µs a finding, on every core.
    pub(crate) fn of(met: Vec<Met>, spans: usize) -> Self {
        let mut begins = Vec::with_capacity(met.len());
        let mut n = 0;
        for m in &met {
            begins.push(n);
            n += m.list.len();
        }
        // (They would take more than 100 GB.)
        assert!(u32::try_from(n).is_ok(), "{n} findings are too many");
        let mut starts = vec![0usize; spans + 1];
        for m in &met {
            for i in 0..m.list.len() {
                starts[m.list.span(i) as usize + 1] += 1;
            }
        }
        for k in 0..spans {
            starts[k + 1] += starts[k];
        }
        let mut next = starts.clone();
        let mut order = vec![0u32; n];
        for (m, b) in met.iter().zip(&begins) {
            for i in 0..m.list.len() {
                let at = &mut next[m.list.span(i) as usize];
                order[*at] = (b + i) as u32;
                *at += 1;
            }
        }
        let mut out = Self {
            met,
            begins,
            order,
            starts,
        };
        let spans: Vec<usize> = (0..spans).collect();
        // Some spans at a time: their places are not all held at once.
        for some in spans.chunks(4 * ohl_core::parallel::count().max(1)) {
            let sorted = ohl_core::parallel::each_part(some, |&k| out.sorted(k));
            for (&k, s) in some.iter().zip(sorted) {
                out.order[out.starts[k]..out.starts[k + 1]].copy_from_slice(&s);
            }
        }
        out
    }

    /// The numbers of span `k`'s findings by their places, those in the
    /// same place as they were checked.
    fn sorted(&self, k: usize) -> Vec<u32> {
        let mut all: Vec<(P3, u32)> = self.order[self.starts[k]..self.starts[k + 1]]
            .iter()
            .map(|&i| {
                let (m, i_in) = self.of_number(i);
                (m.list.point(i_in), i)
            })
            .collect();
        all.sort_unstable_by(|(a, i), (b, j)| {
            (0..3)
                .map(|k| a[k].total_cmp(&b[k]))
                .find(|o| o.is_ne())
                .unwrap_or_else(|| {
                    let when = |n: u32| {
                        let (m, i) = self.of_number(n);
                        (m.when(i), n)
                    };
                    when(*i).cmp(&when(*j))
                })
        });
        all.into_iter().map(|a| a.1).collect()
    }

    /// Where number `i` is.
    fn of_number(&self, i: u32) -> (&Met, usize) {
        let k = self.begins.partition_point(|b| *b <= i as usize) - 1;
        (&self.met[k], i as usize - self.begins[k])
    }

    /// The `i`th finding and its span, the spans in their order.
    pub fn get(&self, i: usize) -> (u32, Found) {
        let (m, i) = self.of_number(self.order[i]);
        m.list.get(i)
    }

    /// How many in all.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// None at all.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// Span `k`'s findings.
    pub fn of_span(&self, k: usize) -> impl ExactSizeIterator<Item = Found> + '_ {
        (self.starts[k]..self.starts[k + 1]).map(|i| self.get(i).1)
    }

    /// The grid the coordinates are thought to lie on.
    pub fn steps(&self) -> Steps {
        self.met.first().map_or(Steps::MILLIMETRES, Met::steps)
    }
}

/// The same findings of the same spans.
impl PartialEq for FoundBySpan {
    fn eq(&self, other: &Self) -> bool {
        self.starts == other.starts && (0..self.len()).all(|i| self.get(i) == other.get(i))
    }
}

/// For the work sites; the spans numbered as the check's positions'.
impl Findings for FoundBySpan {
    fn count(&self) -> usize {
        self.len()
    }

    fn at(&self, i: usize) -> Finding {
        let (span, f) = self.get(i);
        Finding {
            point: f.point,
            class: f.class,
            span,
            grow: f.grow_margin.filter(|_| f.grows),
            fall: f.fall_margin.filter(|_| f.falls),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A finding as its bits.
    #[allow(clippy::type_complexity)]
    fn bits((span, f): (u32, Found)) -> (u32, [u64; 3], u8, [Option<u64>; 2], [Option<usize>; 2]) {
        let b = |v: Option<f64>| v.map(f64::to_bits);
        assert_eq!(
            (f.grows, f.falls),
            (b(f.grow_margin).is_some(), f.base.is_some())
        );
        if let Some(base) = f.base {
            assert_eq!(base[0].to_bits(), f.point[0].to_bits());
            assert_eq!(base[1].to_bits(), f.point[1].to_bits());
        }
        (
            span,
            f.point.map(f64::to_bits),
            f.class,
            [b(f.grow_margin), b(f.fall_margin.or(f.base.map(|b| b[2])))],
            [f.position, f.fall_position],
        )
    }

    /// Every finding comes back to the last bit, on the grid, off it, far
    /// away, not a number, of one kind only or of both, with a position or
    /// none; those on the grid take a quarter of what they took.
    #[test]
    fn findings_come_back_to_the_last_bit() {
        let steps = Steps {
            per: 1000.0,
            origin: [2_600_000.0, 1_200_000.37, 0.0],
        };
        let n = 5 * BLOCK + 321;
        let mut seed = 7u64;
        let mut r = || {
            seed = (seed.wrapping_mul(6_364_136_223_846_793_005))
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let made: Vec<(u32, Found)> = (0..n)
            .map(|i| {
                let mut p = [0, 1, 2].map(|k| steps.at(k, (r() * 3e6) as i64 - 1_000_000));
                match i {
                    7 => p[1] += 1e-7,
                    i if i == BLOCK + 7 => p[0] = 1e9,
                    i if i == 2 * BLOCK + 7 => p[2] = f64::NAN,
                    _ => {}
                }
                // The last whole block: all of one kind.
                let (grows, falls) = match i / BLOCK {
                    4 => (true, false),
                    _ => (r() < 0.7, r() < 0.5),
                };
                let f = Found {
                    point: p,
                    class: 3 + (r() * 3.0) as u8,
                    grow_margin: grows.then(|| -r()),
                    fall_margin: falls.then(|| -30.0 * r()),
                    grows,
                    falls,
                    position: Some((r() * 300.0) as usize).filter(|k| grows && k % 9 > 0),
                    fall_position: {
                        let position = (r() * 70_000.0) as usize;
                        falls.then_some(position)
                    },
                    base: falls.then(|| [p[0], p[1], 400.0 + r()]),
                };
                ((i / 3000) as u32, f)
            })
            .collect();
        let mut list = FoundList::new(steps);
        for (span, f) in &made {
            list.push(*span, *f);
        }
        assert_eq!(list.len(), n);
        for (i, f) in made.iter().enumerate() {
            assert!(bits(list.get(i)) == bits(*f), "{i}: {f:?}");
            assert_eq!(list.point(i).map(f64::to_bits), f.1.point.map(f64::to_bits));
            assert_eq!(list.span(i), f.0);
        }
        assert!(list.iter().map(bits).eq(made.iter().copied().map(bits)));
        let plain = |b: &&Block| matches!(b.points, Points::Plain(_));
        assert_eq!(list.full.iter().filter(plain).count(), 3);
        // Those on the grid alone.
        let mut small = FoundList::new(steps);
        for (span, f) in &made[3 * BLOCK..5 * BLOCK] {
            small.push(*span, *f);
        }
        small.close();
        let each = small.bytes() / small.len();
        assert!(4 * each < std::mem::size_of::<Found>(), "{each} bytes");
    }
}
