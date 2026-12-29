// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Work sites: the findings of the vegetation check
//! ([`crate::vegetation`]) grouped into areas for the people who cut
//! (2026-12-25).
//!
//! Two findings no farther apart in plan than the **grouping distance**
//! are in the same site, and so are any two joined by a chain of such
//! steps: a site ends where the next finding is farther than that from
//! every one of its own. Every finding is in one site, exactly once; the
//! sites do not depend on the order the findings are given in; nothing is
//! left out or rounded — the grouping only sorts what the check found.
//!
//! How it is made fast: the findings are put in square cells of the
//! distance over √2, all of a cell within the distance of each other; of
//! two cells near each other only whether **one** pair is near enough is
//! asked, by boxes halved until they are apart or near. So the work grows
//! with the number of findings, not with the pairs (100 000 findings in
//! one dense wood: 10¹⁰ pairs).

use std::collections::HashMap;

use crate::geometry::P3;
use crate::positions::Positions;

/// The grouping distance by default, m: trees a crew reaches without
/// moving on.
pub const DEFAULT_DISTANCE: f64 = 10.0;

/// A finding to group: a vegetation point found against one span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finding {
    /// The point (a danger tree: its top).
    pub point: P3,
    /// Its class.
    pub class: u8,
    /// The span it was found against (the caller's number).
    pub span: u32,
    /// Its grow-in margin, m (none: it does not grow in).
    pub grow: Option<f64>,
    /// Its fall-in margin, m (none: it does not fall onto the span).
    pub fall: Option<f64>,
}

impl Finding {
    /// The smaller of its margins, m.
    pub fn margin(&self) -> f64 {
        let of = |m: Option<f64>| m.unwrap_or(f64::INFINITY);
        of(self.grow).min(of(self.fall))
    }

    /// What it is, in words.
    pub fn kind(&self) -> &'static str {
        match (self.grow, self.fall) {
            (Some(_), Some(_)) => "grows and falls in",
            (None, _) => "falls in",
            _ => "grows in",
        }
    }

    /// By place, then by everything else: one order whatever order the
    /// findings came in.
    fn order(&self, other: &Self) -> std::cmp::Ordering {
        let key = |f: &Self| {
            let of = |m: Option<f64>| m.unwrap_or(f64::INFINITY);
            [
                f.point[0],
                f.point[1],
                f.point[2],
                f64::from(f.class),
                f64::from(f.span),
                of(f.grow),
                of(f.fall),
            ]
        };
        key(self)
            .iter()
            .zip(&key(other))
            .map(|(a, b)| a.total_cmp(b))
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    }

    /// The same vegetation point (found against another span).
    fn same_point(&self, other: &Self) -> bool {
        self.point == other.point && self.class == other.class
    }
}

/// Findings read one at a time, however they are held (2026-12-27: of a
/// run millions are held small, [`crate::found::FoundBySpan`]).
pub trait Findings: Sync {
    /// How many.
    fn count(&self) -> usize;

    /// The `i`th.
    fn at(&self, i: usize) -> Finding;

    /// The `i`th, where there is one.
    fn get(&self, i: usize) -> Option<Finding> {
        (i < self.count()).then(|| self.at(i))
    }
}

impl Findings for Vec<Finding> {
    fn count(&self) -> usize {
        self.len()
    }

    fn at(&self, i: usize) -> Finding {
        self[i]
    }
}

/// A work site.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkSite {
    /// Its findings (their places in the list given), the worst margin
    /// first.
    pub findings: Vec<usize>,
    /// How many vegetation points they are (a point found against several
    /// spans counts once).
    pub points: usize,
    /// How many of its points grow in.
    pub grow_in: usize,
    /// How many of its points are danger trees.
    pub fall_in: usize,
    /// The finding of the smallest grow-in margin.
    pub worst_grow: Option<usize>,
    /// The finding of the smallest fall-in margin.
    pub worst_fall: Option<usize>,
    /// The spans found against, in their numbers' order, each with how
    /// many findings.
    pub spans: Vec<(u32, usize)>,
    /// The middle of its points in plan (the mean of their places), and
    /// the lowest and the highest height among them, m.
    pub centre: [f64; 2],
    /// See `centre`.
    pub heights: [f64; 2],
    /// The outline of its points in plan (their convex hull,
    /// anticlockwise, not closed): one place, two, or a polygon.
    pub outline: Vec<[f64; 2]>,
    /// The largest distance between two of its points in plan, m.
    pub length: f64,
    /// Its extent square to that, m.
    pub width: f64,
    /// The outline's area, m² (of the points: crowns beyond them and the
    /// room to work in are not counted).
    pub area: f64,
}

impl WorkSite {
    /// Its smallest margin, m.
    pub fn worst(&self, list: &dyn Findings) -> f64 {
        self.findings
            .first()
            .map_or(f64::INFINITY, |&k| list.at(k).margin())
    }
}

/// The findings of a run in work sites.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkSites {
    /// The grouping distance, m.
    pub distance: f64,
    /// The sites, the one of the worst margin first: a site's number is
    /// its place here from 1.
    pub sites: Vec<WorkSite>,
    /// Per finding of the list given: its site (its place in `sites`).
    pub site_of: Vec<u32>,
}

/// Which findings are joined, as a forest of parents.
struct Joined(Vec<u32>);

impl Joined {
    fn root(&mut self, mut k: u32) -> u32 {
        while self.0[k as usize] != k {
            // Halved on the way: the next look is shorter.
            let up = self.0[self.0[k as usize] as usize];
            self.0[k as usize] = up;
            k = up;
        }
        k
    }

    /// Joined under the smaller number.
    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

/// A box in plan: its least and largest coordinates.
fn bounds(at: &[[f64; 2]]) -> [[f64; 2]; 2] {
    at.iter().fold(
        [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]],
        |[lo, hi], p| {
            [
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            ]
        },
    )
}

/// Whether a place of `a` lies within `d` of one of `b`. The places are
/// sorted about as they are halved.
fn near(a: &mut [[f64; 2]], b: &mut [[f64; 2]], d: f64) -> bool {
    let (ba, bb) = (bounds(a), bounds(b));
    let gap = |k: usize| (ba[0][k] - bb[1][k]).max(bb[0][k] - ba[1][k]).max(0.0);
    if gap(0).hypot(gap(1)) > d {
        return false;
    }
    if a.len() * b.len() <= 64 {
        return a
            .iter()
            .any(|p| b.iter().any(|q| (p[0] - q[0]).hypot(p[1] - q[1]) <= d));
    }
    // The larger box halved at its middle place along its longer side; the
    // half nearer the other box first.
    let size = |x: &[[f64; 2]; 2]| (x[1][0] - x[0][0]).max(x[1][1] - x[0][1]);
    let (cut, other, bc, bo) = if b.len() == 1 || (a.len() > 1 && size(&ba) >= size(&bb)) {
        (a, b, ba, bb)
    } else {
        (b, a, bb, ba)
    };
    let axis = usize::from(bc[1][1] - bc[0][1] > bc[1][0] - bc[0][0]);
    let half = cut.len() / 2;
    cut.select_nth_unstable_by(half, |p, q| p[axis].total_cmp(&q[axis]));
    let (low, high) = cut.split_at_mut(half);
    let low_first = bo[0][axis] + bo[1][axis] <= bc[0][axis] + bc[1][axis];
    let (first, then) = if low_first { (low, high) } else { (high, low) };
    near(first, other, d) || near(then, other, d)
}

/// `findings` in work sites of the grouping distance `distance` (m; 0 or
/// less, or not a number: every place alone).
pub fn work_sites(findings: &dyn Findings, distance: f64) -> WorkSites {
    let d = if distance.is_finite() {
        distance.max(0.0)
    } else {
        0.0
    };
    let n = findings.count();
    // One order whatever the order given: the first coordinate at hand, the
    // findings read where it is the same.
    let order: Vec<u32> = {
        let mut by_x: Vec<(f64, u32)> = (0..n as u32)
            .map(|k| (findings.at(k as usize).point[0], k))
            .collect();
        by_x.sort_unstable_by(|(x, a), (y, b)| {
            x.total_cmp(y)
                .then_with(|| findings.at(*a as usize).order(&findings.at(*b as usize)))
                .then(a.cmp(b))
        });
        by_x.into_iter().map(|a| a.1).collect()
    };
    let places: Vec<[f64; 2]> = (order.iter())
        .map(|&k| {
            let p = findings.at(k as usize).point;
            [p[0], p[1]]
        })
        .collect();
    let place = |k: u32| places[k as usize];
    // (Numbers below are places in `order`.)
    let mut joined = Joined((0..n as u32).collect());
    for k in 1..n as u32 {
        if place(k) == place(k - 1) {
            joined.join(k, k - 1);
        }
    }
    if d > 0.0 {
        join_near(&mut joined, n as u32, d, &place);
    }
    // The groups in the order of their first finding.
    let mut group: HashMap<u32, usize> = HashMap::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    for k in 0..n as u32 {
        let r = joined.root(k);
        let g = *group.entry(r).or_insert_with(|| {
            members.push(Vec::new());
            members.len() - 1
        });
        members[g].push(order[k as usize] as usize);
    }
    drop((group, joined, places, order));
    let mut sites: Vec<WorkSite> = members.into_iter().map(|m| site(findings, m)).collect();
    // The worst first (the order above stays for equal margins).
    sites.sort_by_cached_key(|s| Smallest(s.worst(findings)));
    let mut site_of = vec![0; n];
    for (k, s) in sites.iter().enumerate() {
        for &f in &s.findings {
            site_of[f] = k as u32;
        }
    }
    WorkSites {
        distance: d,
        sites,
        site_of,
    }
}

/// A margin to sort by.
#[derive(PartialEq)]
struct Smallest(f64);

impl Eq for Smallest {}

impl PartialOrd for Smallest {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Smallest {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// Joins the places within `d` of each other, by cells.
fn join_near(joined: &mut Joined, n: u32, d: f64, place: &dyn Fn(u32) -> [f64; 2]) {
    let side = d * std::f64::consts::FRAC_1_SQRT_2;
    let cell_of = |p: [f64; 2]| p.map(|v| (v / side).floor() as i64);
    let mut index: HashMap<[i64; 2], usize> = HashMap::new();
    let mut cells: Vec<([i64; 2], Vec<u32>)> = Vec::new();
    for k in 0..n {
        let c = cell_of(place(k));
        let i = *index.entry(c).or_insert_with(|| {
            cells.push((c, Vec::new()));
            cells.len() - 1
        });
        cells[i].1.push(k);
    }
    // All of a cell: its diagonal is the distance.
    for (_, m) in &cells {
        for w in m.windows(2) {
            joined.join(w[0], w[1]);
        }
    }
    // Each two cells no more than two apart, once.
    for (c, m) in &cells {
        for (i, j) in (-2..=2).flat_map(|i| (-2..=2).map(move |j| (i, j))) {
            if (i, j) <= (0, 0) {
                continue;
            }
            let Some(&o) = index.get(&[c[0].saturating_add(i), c[1].saturating_add(j)]) else {
                continue;
            };
            let o = &cells[o].1;
            if joined.root(m[0]) == joined.root(o[0]) {
                continue;
            }
            let at = |m: &[u32]| -> Vec<[f64; 2]> { m.iter().map(|&k| place(k)).collect() };
            if near(&mut at(m), &mut at(o), d) {
                joined.join(m[0], o[0]);
            }
        }
    }
}

/// The site of the findings `members` (in the order of their places).
fn site(list: &dyn Findings, members: Vec<usize>) -> WorkSite {
    let mut points = 0;
    let (mut grow_in, mut fall_in) = (0, 0);
    let (mut grows, mut falls) = (false, false);
    let mut sum = [0.0; 2];
    let mut heights = [f64::INFINITY, f64::NEG_INFINITY];
    let mut spans: std::collections::BTreeMap<u32, usize> = Default::default();
    // From its first point, so that the sum keeps its digits.
    let o = members.first().map_or([0.0; 3], |&k| list.at(k).point);
    let mut places: Vec<[f64; 2]> = Vec::new();
    // The finding before, and the first of the smallest margins: `members`
    // is in one order.
    let mut before: Option<Finding> = None;
    let mut worst: [Option<(f64, usize)>; 2] = [None; 2];
    for &k in &members {
        let f = list.at(k);
        for (worst, margin) in worst.iter_mut().zip([f.grow, f.fall]) {
            if let Some(m) = margin
                && worst.is_none_or(|w| m < w.0)
            {
                *worst = Some((m, k));
            }
        }
        *spans.entry(f.span).or_default() += 1;
        if before.is_none_or(|b| !f.same_point(&b)) {
            points += 1;
            (grows, falls) = (false, false);
            sum = [sum[0] + (f.point[0] - o[0]), sum[1] + (f.point[1] - o[1])];
            heights = [heights[0].min(f.point[2]), heights[1].max(f.point[2])];
            let at = [f.point[0], f.point[1]];
            if places.last() != Some(&at) {
                places.push(at);
            }
        }
        grow_in += usize::from(f.grow.is_some() && !grows);
        fall_in += usize::from(f.fall.is_some() && !falls);
        grows |= f.grow.is_some();
        falls |= f.fall.is_some();
        before = Some(f);
    }
    let [worst_grow, worst_fall] = worst.map(|w| w.map(|w| w.1));
    let outline = hull(&places);
    let (length, width) = extent(&outline);
    let n = points.max(1) as f64;
    let mut findings = members;
    findings.sort_by_cached_key(|&k| Smallest(list.at(k).margin()));
    findings.shrink_to_fit();
    WorkSite {
        findings,
        points,
        grow_in,
        fall_in,
        worst_grow,
        worst_fall,
        spans: spans.into_iter().collect(),
        centre: [o[0] + sum[0] / n, o[1] + sum[1] / n],
        heights,
        area: area(&outline),
        outline,
        length,
        width,
    }
}

/// Twice the area of the triangle `o`, `a`, `b` (anticlockwise positive).
fn turn(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// The convex hull of `places` (sorted by x, then y, none twice),
/// anticlockwise (Andrew's monotone chain).
fn hull(places: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if places.len() < 3 {
        return places.to_vec();
    }
    let chain = |it: &mut dyn Iterator<Item = &[f64; 2]>| {
        let mut out: Vec<[f64; 2]> = Vec::new();
        for &p in it {
            while out.len() >= 2 && turn(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut out = chain(&mut places.iter());
    out.extend(chain(&mut places.iter().rev()));
    out
}

/// The area of the outline `h`, m².
fn area(h: &[[f64; 2]]) -> f64 {
    let o = h.first().copied().unwrap_or_default();
    0.5 * h.windows(2).map(|w| turn(o, w[0], w[1])).sum::<f64>()
}

/// The largest distance between two corners of the outline `h`, and its
/// extent square to it (each corner against those farthest from its next
/// side: two feet walking round, the time of the corners).
fn extent(h: &[[f64; 2]]) -> (f64, f64) {
    let n = h.len();
    let apart = |a: usize, b: usize| (h[a][0] - h[b][0]).hypot(h[a][1] - h[b][1]);
    if n < 2 {
        return (0.0, 0.0);
    }
    let mut best = (apart(0, 1), 0, 1);
    let mut j = 1;
    for i in 0..n {
        let next = (i + 1) % n;
        for _ in 0..n {
            for k in [i, next] {
                if apart(k, j) > best.0 {
                    best = (apart(k, j), k, j);
                }
            }
            let on = (j + 1) % n;
            if n < 3 || turn(h[i], h[next], h[on]) <= turn(h[i], h[next], h[j]) {
                break;
            }
            j = on;
        }
    }
    let (length, a, b) = best;
    if length <= 0.0 {
        return (0.0, 0.0);
    }
    let u = [(h[b][0] - h[a][0]) / length, (h[b][1] - h[a][1]) / length];
    let (lo, hi) = h
        .iter()
        .map(|p| (p[1] - h[a][1]) * u[0] - (p[0] - h[a][0]) * u[1])
        .fold((0.0f64, 0.0f64), |(lo, hi), v| (lo.min(v), hi.max(v)));
    (length, hi - lo)
}

/// A span as the lists of the sites name it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpanName {
    /// The section's id.
    pub section: String,
    /// The span's index in it, from 0.
    pub span: usize,
    /// The structures it runs between (empty: not known).
    pub structures: [String; 2],
}

impl SpanName {
    /// `T4–T5 (S1 span 4)`, the span counted from 1.
    pub fn words(&self) -> String {
        let at = format!("{} span {}", self.section, self.span + 1);
        match &self.structures {
            [a, b] if a.is_empty() && b.is_empty() => at,
            [a, b] => format!("{a}–{b} ({at})"),
        }
    }
}

/// The names of the spans of `positions` in `line`: a finding's `span` of
/// [`crate::found::FoundBySpan`] is a place in it.
pub fn span_names(positions: &Positions, line: &ohl_line::Line) -> Vec<SpanName> {
    positions
        .spans
        .iter()
        .map(|s| SpanName {
            section: s.wire.section.clone(),
            span: s.wire.span,
            structures: line.span_structures(&s.wire.section, s.wire.span),
        })
        .collect()
}

/// The spans of a site in words, `; ` between them.
pub fn spans_words(site: &WorkSite, names: &[SpanName]) -> String {
    site.spans
        .iter()
        .filter_map(|(k, _)| names.get(*k as usize))
        .map(SpanName::words)
        .collect::<Vec<_>>()
        .join("; ")
}

/// Header of [`sites_csv`].
pub const SITES_CSV_HEADER: &str = "site,x,y,lowest_z,highest_z,points,grow_in,fall_in,worst_grow_margin_m,worst_fall_margin_m,length_m,width_m,area_m2,spans\n";

/// The sites as CSV: a row each, the worst first.
pub fn sites_csv(w: &WorkSites, list: &dyn Findings, names: &[SpanName]) -> String {
    use std::fmt::Write as _;
    let mut out = String::from(SITES_CSV_HEADER);
    let margin = |k: Option<usize>, of: &dyn Fn(&Finding) -> Option<f64>| {
        k.and_then(|k| of(&list.at(k)))
            .map_or(String::new(), |m| format!("{m:.3}"))
    };
    for (k, s) in w.sites.iter().enumerate() {
        let _ = writeln!(
            out,
            "{},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{:.1},{:.1},{:.1},{}",
            k + 1,
            s.centre[0],
            s.centre[1],
            s.heights[0],
            s.heights[1],
            s.points,
            s.grow_in,
            s.fall_in,
            margin(s.worst_grow, &|f| f.grow),
            margin(s.worst_fall, &|f| f.fall),
            s.length,
            s.width,
            s.area,
            ohl_core::text::csv_field(&spans_words(s, names)),
        );
    }
    out
}

/// Header of [`site_points_csv`].
pub const SITE_POINTS_CSV_HEADER: &str =
    "site,section,span,from_structure,to_structure,class,x,y,z,grow_margin_m,fall_margin_m\n";

/// Every finding of every site as CSV: a row each, the sites in their
/// order, the worst finding first.
pub fn site_points_csv(w: &WorkSites, list: &dyn Findings, names: &[SpanName]) -> String {
    let mut out = Vec::new();
    write_site_points_csv(&mut out, w, list, names).expect("written to memory");
    String::from_utf8(out).expect("text")
}

/// Writes [`site_points_csv`] to `out`, a finding at a time (2026-12-28: a
/// row takes some 100 bytes, a run finds millions).
pub fn write_site_points_csv(
    out: &mut dyn std::io::Write,
    w: &WorkSites,
    list: &dyn Findings,
    names: &[SpanName],
) -> std::io::Result<()> {
    out.write_all(SITE_POINTS_CSV_HEADER.as_bytes())?;
    let m = |v: Option<f64>| v.map_or(String::new(), |m| format!("{m:.3}"));
    let field = ohl_core::text::csv_field;
    for (k, s) in w.sites.iter().enumerate() {
        for &i in &s.findings {
            let f = list.at(i);
            let (section, span, [a, b]) = names.get(f.span as usize).map_or(
                (String::new(), String::new(), [String::new(), String::new()]),
                |n| {
                    (
                        field(&n.section),
                        n.span.to_string(),
                        [field(&n.structures[0]), field(&n.structures[1])],
                    )
                },
            );
            writeln!(
                out,
                "{},{section},{span},{a},{b},{},{:.3},{:.3},{:.3},{},{}",
                k + 1,
                f.class,
                f.point[0],
                f.point[1],
                f.point[2],
                m(f.grow),
                m(f.fall),
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64, span: u32, grow: Option<f64>, fall: Option<f64>) -> Finding {
        Finding {
            point: [x, y, 10.0 + x / 100.0],
            class: 5,
            span,
            grow,
            fall,
        }
    }

    fn numbers(seed: u64) -> impl FnMut() -> f64 {
        let mut s = seed;
        move || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Worked by hand, 10 m. (0, 0), (8, 6) and (16, 0) are 10, 10 and 16 m
    /// apart: one site by its steps, a triangle of 16 × 6 / 2 = 48 m²,
    /// 16 m long and 6 m wide, its middle at (8, 2). (16, 0) is found
    /// against two spans: two findings, one point. (40, 0) is 24 m on: a
    /// site of its own, and the worse one, so number 1.
    #[test]
    fn the_sites_by_hand() {
        let list = vec![
            at(8.0, 6.0, 1, Some(-0.5), None),
            at(16.0, 0.0, 2, None, Some(-1.0)),
            at(40.0, 0.0, 2, Some(-2.0), Some(-0.1)),
            at(0.0, 0.0, 1, Some(-0.7), None),
            at(16.0, 0.0, 1, Some(-0.2), None),
        ];
        let w = work_sites(&list, 10.0);
        assert_eq!(w.sites.len(), 2);
        assert_eq!(w.site_of, [1, 1, 0, 1, 1]);
        let (one, two) = (&w.sites[0], &w.sites[1]);
        assert_eq!(one.findings, [2]);
        assert_eq!((one.points, one.grow_in, one.fall_in), (1, 1, 1));
        assert_eq!((one.length, one.width, one.area), (0.0, 0.0, 0.0));
        assert_eq!(one.outline, [[40.0, 0.0]]);
        assert_eq!(one.centre, [40.0, 0.0]);
        // Its findings the worst first.
        assert_eq!(two.findings, [1, 3, 0, 4]);
        assert_eq!((two.points, two.grow_in, two.fall_in), (3, 3, 1));
        assert_eq!((two.worst_grow, two.worst_fall), (Some(3), Some(1)));
        assert_eq!(two.spans, [(1, 3), (2, 1)]);
        assert_eq!(two.centre, [8.0, 2.0]);
        assert_eq!(two.heights, [10.0, 10.16]);
        assert_eq!(two.outline, [[0.0, 0.0], [16.0, 0.0], [8.0, 6.0]]);
        assert_eq!((two.length, two.width, two.area), (16.0, 6.0, 48.0));
        // 9.99 m: the triangle falls apart, the two of one place stay.
        let w = work_sites(&list, 9.99);
        assert_eq!(w.sites.len(), 4);
        assert_eq!(w.site_of[1], w.site_of[4]);
        // 24 m: one site. 0 m: each place alone.
        assert_eq!(work_sites(&list, 24.0).sites.len(), 1);
        assert_eq!(work_sites(&list, 0.0).sites.len(), 4);
        assert_eq!(work_sites(&list, f64::NAN).sites.len(), 4);
        assert!(work_sites(&Vec::new(), 10.0).sites.is_empty());
        // The lists: a row per site, a row per finding.
        let names = [
            SpanName::default(),
            SpanName {
                section: "S1".into(),
                span: 0,
                structures: ["T1".into(), "T2".into()],
            },
            SpanName {
                section: "S1".into(),
                span: 1,
                structures: ["T2".into(), "T3".into()],
            },
        ];
        let w = work_sites(&list, 10.0);
        let csv = sites_csv(&w, &list, &names);
        let rows: Vec<&str> = csv.lines().collect();
        assert_eq!(
            rows[2],
            "2,8.000,2.000,10.000,10.160,3,3,1,-0.700,-1.000,16.0,6.0,48.0,T1–T2 (S1 span 1); \
             T2–T3 (S1 span 2)"
        );
        let csv = site_points_csv(&w, &list, &names);
        assert_eq!(csv.lines().count(), 1 + list.len());
        assert_eq!(
            csv.lines().nth(2).unwrap(),
            "2,S1,1,T2,T3,5,16.000,0.000,10.160,,-1.000"
        );
    }

    /// Against comparing every pair, on scattered and on clustered places,
    /// for several distances; every finding in one site exactly once.
    #[test]
    fn the_same_as_every_pair_compared() {
        for (seed, spread) in [(1, 300.0), (2, 90.0), (3, 30.0)] {
            let mut r = numbers(seed);
            let list: Vec<Finding> = (0..400)
                .map(|k| at(r() * spread, r() * 40.0, k % 7, Some(-r()), None))
                .collect();
            for d in [0.5, 2.0, 5.0, 12.0] {
                let mut group: Vec<usize> = (0..list.len()).collect();
                loop {
                    let mut changed = false;
                    for a in 0..list.len() {
                        for b in 0..list.len() {
                            let (p, q) = (list[a].point, list[b].point);
                            if (p[0] - q[0]).hypot(p[1] - q[1]) <= d && group[b] < group[a] {
                                group[a] = group[b];
                                changed = true;
                            }
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                let w = work_sites(&list, d);
                let sites: std::collections::BTreeSet<usize> = group.iter().copied().collect();
                assert_eq!(w.sites.len(), sites.len(), "{d}");
                for a in 0..list.len() {
                    for b in 0..a {
                        assert_eq!(
                            group[a] == group[b],
                            w.site_of[a] == w.site_of[b],
                            "{a} {b} {d}"
                        );
                    }
                }
                once(&w, list.len());
                // Its length and width against every pair of its points.
                for s in &w.sites {
                    let far = s
                        .findings
                        .iter()
                        .flat_map(|a| s.findings.iter().map(move |b| (*a, *b)))
                        .map(|(a, b)| {
                            let (p, q) = (list[a].point, list[b].point);
                            (p[0] - q[0]).hypot(p[1] - q[1])
                        })
                        .fold(0.0, f64::max);
                    assert!((s.length - far).abs() < 1e-9, "{} {far}", s.length);
                    assert!(s.area <= s.length * s.width + 1e-9);
                }
            }
        }
    }

    /// Every finding in one site, exactly once, and where `site_of` says.
    fn once(w: &WorkSites, n: usize) {
        let mut seen = vec![false; n];
        for (k, s) in w.sites.iter().enumerate() {
            for &f in &s.findings {
                assert!(!seen[f], "{f} twice");
                seen[f] = true;
                assert_eq!(w.site_of[f] as usize, k);
            }
        }
        assert!(seen.iter().all(|x| *x), "every finding");
    }

    /// The findings given in another order: the same sites, to the last
    /// digit.
    #[test]
    fn the_order_of_the_findings_does_not_matter() {
        let mut r = numbers(9);
        let list: Vec<Finding> = (0..3000)
            .map(|k| {
                // Coordinates of a map, margins with many equal ones, some
                // places twice.
                let (x, y) = ((r() * 900.0).round() * 0.7, (r() * 60.0).round() * 0.7);
                let m = -(r() * 4.0).round();
                at(
                    2_600_000.0 + x,
                    1_200_000.0 + y,
                    k % 5,
                    (k % 3 > 0).then_some(m),
                    (k % 3 < 2).then_some(m * 0.5),
                )
            })
            .collect();
        // What a site says, with the findings themselves for their numbers.
        let told = |w: &WorkSites, list: &[Finding]| {
            w.sites
                .iter()
                .map(|s| {
                    let f = |k: usize| list[k];
                    (
                        s.findings.iter().map(|&k| f(k)).collect::<Vec<_>>(),
                        (s.points, s.grow_in, s.fall_in, s.spans.clone()),
                        (s.worst_grow.map(f), s.worst_fall.map(f)),
                        (s.centre, s.heights, s.outline.clone()),
                        (s.length, s.width, s.area),
                    )
                })
                .collect::<Vec<_>>()
        };
        let first = told(&work_sites(&list, 2.0), &list);
        assert!(first.len() > 100, "{}", first.len());
        for seed in 20..24 {
            let mut other = list.clone();
            let mut r = numbers(seed);
            for k in (1..other.len()).rev() {
                other.swap(k, (r() * (k + 1) as f64) as usize);
            }
            assert_eq!(told(&work_sites(&other, 2.0), &other), first);
        }
    }

    /// 100 000 findings: the work stays near linear, dense or scattered,
    /// and for the worst there is: two dense clumps a little farther apart
    /// than the distance (no pair near, every one asked for).
    #[test]
    fn a_hundred_thousand_findings() {
        let n = 100_000;
        let mut r = numbers(5);
        let long: Vec<Finding> = (0..n)
            .map(|k| at(r() * 50_000.0, r() * 40.0, k % 200, Some(-r()), None))
            .collect();
        let dense: Vec<Finding> = (0..n)
            .map(|k| at(r() * 100.0, r() * 100.0, k % 2, Some(-r()), None))
            .collect();
        // Two blocks of 6 × 3 m facing each other over 10.001 m, turned by
        // 30° so that no box tells them apart at once.
        let clumps: Vec<Finding> = (0..n)
            .map(|k| {
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let (u, v) = (side * (5.0005 + 3.0 * r()), 6.0 * r());
                let (s, c) = 30f64.to_radians().sin_cos();
                at(u * c - v * s, u * s + v * c, 0, Some(-r()), None)
            })
            .collect();
        for (name, list, distance, sites) in [
            ("50 km of line", &long, 2.0, None),
            ("a wood of a hectare", &dense, 10.0, Some(1)),
            ("two clumps", &clumps, 10.0, Some(2)),
        ] {
            let t = std::time::Instant::now();
            let w = work_sites(list, distance);
            let took = t.elapsed();
            println!("{name}: {} sites, {took:.2?}", w.sites.len());
            once(&w, list.len());
            if let Some(n) = sites {
                assert_eq!(w.sites.len(), n, "{name}");
            }
            // (Every pair compared: minutes; a tenth of a second or two
            // here, unoptimised a few.)
            assert!(took.as_secs() < 20, "{name}: {took:?}");
        }
    }
}
