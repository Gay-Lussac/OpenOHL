// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Views at the rows of the internal clearance check (roadmap O34 part 3,
//! the printable internal clearance report): what the check had at a
//! row's place, kept while the weather case is still solved — the
//! structure's members inside a box round the part's point found, the
//! line's wires (spans and jumpers) and the strings there as solved in the
//! row's case, to be drawn to scale looking along the line. Nothing is
//! computed again and no row changes: a view only reads the bodies and
//! the solved wires the check measured ([`crate::internal::check`]).
//!
//! At most [`crate::zone_cut::MAX_CUTS`] rows below their requirement get
//! one (the worst first) and each rule's lowest that keeps it.

use std::collections::BTreeMap;

use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;

use crate::geometry::P3;
use crate::internal::{InternalReport, InternalRow, Part, SolvedCase, StructureBody};
use crate::zone_cut::MAX_CUTS;

/// The least half size of a view's box, m.
pub const MIN_HALF: f64 = 6.0;

/// The largest half size of a view's box, m.
pub const MAX_HALF: f64 = 25.0;

/// A view at one row of the internal clearance check.
#[derive(Debug, Clone, PartialEq)]
pub struct InternalView {
    /// The row, as the check gave it.
    pub row: InternalRow,
    /// Below its requirement (else a rule's lowest).
    pub below: bool,
    /// The direction looked along (in plan, unit x y): the line's wire
    /// nearest the part.
    pub along: [f64; 2],
    /// The box's half size round the part's point, m.
    pub half: f64,
    /// The structure's members and the edges of its equipment inside the box
    /// (each piece clipped to it); the nearest one's pieces flagged.
    pub members: Vec<([P3; 2], bool)>,
    /// The line's wires inside the box in the row's case (polylines
    /// clipped to it); the part's own flagged.
    pub wires: Vec<(Vec<P3>, bool)>,
    /// The strings inside the box in the row's case: top, wire point.
    pub strings: Vec<[P3; 2]>,
}

impl InternalView {
    /// Across, right looking along (unit, x y).
    pub fn across(&self) -> [f64; 2] {
        [self.along[1], -self.along[0]]
    }

    /// `p` in the view: (across from the part's point, m; height, m).
    pub fn uz(&self, p: P3) -> [f64; 2] {
        let o = self.row.at;
        let a = self.across();
        [(p[0] - o[0]) * a[0] + (p[1] - o[1]) * a[1], p[2]]
    }

    /// How far `p` lies in front of (negative) or behind the part's point
    /// looking along, m.
    pub fn depth(&self, p: P3) -> f64 {
        let o = self.row.at;
        (p[0] - o[0]) * self.along[0] + (p[1] - o[1]) * self.along[1]
    }
}

/// The part of segment `a`–`b` inside the box `lo`..`hi` (Liang–Barsky).
fn clip(a: P3, b: P3, lo: P3, hi: P3) -> Option<[P3; 2]> {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for k in 0..3 {
        let d = b[k] - a[k];
        if d.abs() < 1e-12 {
            if a[k] < lo[k] || a[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (mut ta, mut tb) = ((lo[k] - a[k]) / d, (hi[k] - a[k]) / d);
        if ta > tb {
            std::mem::swap(&mut ta, &mut tb);
        }
        t0 = t0.max(ta);
        t1 = t1.min(tb);
        if t0 > t1 {
            return None;
        }
    }
    let at = |t: f64| {
        [
            a[0] + t * (b[0] - a[0]),
            a[1] + t * (b[1] - a[1]),
            a[2] + t * (b[2] - a[2]),
        ]
    };
    Some([at(t0), at(t1)])
}

/// The runs of `points` inside the box, each a polyline.
fn clip_polyline(points: &[P3], lo: P3, hi: P3) -> Vec<Vec<P3>> {
    let mut out: Vec<Vec<P3>> = Vec::new();
    let mut run: Vec<P3> = Vec::new();
    for w in points.windows(2) {
        match clip(w[0], w[1], lo, hi) {
            Some([a, b]) => {
                if run.last() != Some(&a) {
                    if run.len() >= 2 {
                        out.push(std::mem::take(&mut run));
                    }
                    run.clear();
                    run.push(a);
                }
                run.push(b);
            }
            None => {
                if run.len() >= 2 {
                    out.push(std::mem::take(&mut run));
                }
                run.clear();
            }
        }
    }
    if run.len() >= 2 {
        out.push(run);
    }
    out
}

/// The rows given a view: the first [`MAX_CUTS`] below their requirement
/// (the rows come worst first), then each rule's lowest row that keeps it.
pub fn wanted(report: &InternalReport) -> Vec<(usize, bool)> {
    let mut out: Vec<(usize, bool)> = report
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.pass())
        .take(MAX_CUTS)
        .map(|(k, _)| (k, true))
        .collect();
    let mut seen: Vec<usize> = Vec::new();
    for (k, r) in report.rows.iter().enumerate() {
        if seen.contains(&r.rule) {
            continue;
        }
        seen.push(r.rule);
        if r.pass() {
            out.push((k, false));
        }
    }
    out
}

/// A wire's box in plan (x0, y0, x1, y1), its section and span index.
type WireBox = ([f64; 4], usize, usize);

/// The views of `report`'s rows ([`wanted`]) from what the check read:
/// `solved` its weather cases as solved, `bodies` the structures' bodies.
/// A row whose case is not among `solved` gets none.
///
/// Expected cost: per view, the structure's members and the case's wires
/// against one box (a structure of 2 000 members and a line of 100 000
/// spans: about a millisecond, the wires found by their boxes).
pub fn views(
    report: &InternalReport,
    solved: &[SolvedCase],
    bodies: &[StructureBody],
) -> Vec<InternalView> {
    let wanted = wanted(report);
    // Each case's wires with their boxes in plan, once.
    let mut boxes: Vec<Option<Vec<WireBox>>> = vec![None; solved.len()];
    let mut out = Vec::with_capacity(wanted.len());
    for (k, below) in wanted {
        let row = &report.rows[k];
        let Some(c) = solved.iter().position(|s| s.name == row.case) else {
            continue;
        };
        let case = &solved[c];
        let wires = boxes[c].get_or_insert_with(|| wire_boxes(case));
        // What hangs in the row's state otherwise than as drawn.
        let (sections, jumper) = state_of(row, case);
        let half = (row.required.max(row.distance.abs()) + 4.0).clamp(MIN_HALF, MAX_HALF);
        let o = row.at;
        // In plan first: a box holding the view's box however turned.
        let reach = half * std::f64::consts::SQRT_2;
        let meets = |b: &[f64; 4]| {
            !(b[2] < o[0] - reach
                || b[0] > o[0] + reach
                || b[3] < o[1] - reach
                || b[1] > o[1] + reach)
        };
        // The part's own wire, and the direction looked along: the wire
        // nearest the part's point in plan.
        let own = |section: &str, span: usize| match &row.part {
            Part::Conductor {
                section: s,
                span: k,
            } => s == section && *k == span,
            Part::Jumper(j) => section.strip_prefix("jumper:") == Some(j.as_str()),
            _ => false,
        };
        // Measured in its other stable shape in still air: that drawn too,
        // as the part's own (the one it is solved in beside it).
        let other: Option<&[P3]> = match &row.part {
            Part::JumperOther(j) => jumper
                .or_else(|| case.jumpers.iter().find(|x| &x.jumper == j))
                .and_then(|x| x.other_still.as_deref()),
            _ => None,
        };
        let mut near: Vec<(&[P3], bool)> = Vec::new();
        let mut along: Option<(f64, [f64; 2])> = None;
        let instead = |s: usize| match case.sections.get(s) {
            Some(shape) => sections.contains_key(shape.section.as_str()),
            None => {
                jumper.is_some_and(|j| j.jumper == case.jumpers[s - case.sections.len()].jumper)
            }
        };
        let in_state = sections.iter().flat_map(|(id, shape)| {
            let spans = shape.spans.iter().enumerate();
            spans.map(|(k, sp)| (&*sp.points, own(id, k)))
        });
        let drawn_wires = wires
            .iter()
            .filter(|(b, s, _)| meets(b) && !instead(*s))
            .map(|(_, s, span)| {
                let (id, points) = points_of(case, *s, *span);
                (points, own(&id, *span))
            })
            .chain(in_state)
            .chain(jumper.map(|j| (&*j.points, true)))
            .chain(other.map(|q| (q, true)));
        for (points, mine) in drawn_wires {
            for w in points.windows(2) {
                let (q, _) = crate::geometry::closest_on_segment(o, w[0], w[1]);
                let d = crate::geometry::distance(o, q) - if mine { 1e6 } else { 0.0 };
                let dir = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                let n = dir[0].hypot(dir[1]);
                if n > 1e-9 && along.is_none_or(|(best, _)| d < best) {
                    along = Some((d, [dir[0] / n, dir[1] / n]));
                }
            }
            near.push((points, mine));
        }
        let along = along.map_or([1.0, 0.0], |(_, a)| a);
        // Clipped to the box in the view's own axes (across, along, up),
        // so that nothing reaches past the drawing's edges.
        let across = [along[1], -along[0]];
        let to_view = |p: &P3| {
            let (dx, dy) = (p[0] - o[0], p[1] - o[1]);
            [
                dx * across[0] + dy * across[1],
                dx * along[0] + dy * along[1],
                p[2] - o[2],
            ]
        };
        let back = |v: P3| {
            [
                o[0] + v[0] * across[0] + v[1] * along[0],
                o[1] + v[0] * across[1] + v[1] * along[1],
                o[2] + v[2],
            ]
        };
        let (lo, hi) = ([-half; 3], [half; 3]);
        let clip_seg =
            |a: &P3, b: &P3| clip(to_view(a), to_view(b), lo, hi).map(|[a, b]| [back(a), back(b)]);
        let mut drawn: Vec<(Vec<P3>, bool)> = Vec::new();
        for (points, mine) in near {
            let view: Vec<P3> = points.iter().map(to_view).collect();
            drawn.extend(
                clip_polyline(&view, lo, hi)
                    .into_iter()
                    .map(|run| (run.into_iter().map(back).collect(), mine)),
            );
        }
        let mut strings = Vec::new();
        for shape in case.sections {
            let shape = sections
                .get(shape.section.as_str())
                .copied()
                .unwrap_or(shape);
            for st in shape.strings.iter().flatten() {
                if let Some(s) = clip_seg(&st.top, &st.bottom) {
                    strings.push(s);
                }
            }
        }
        let mut members = Vec::new();
        if let Some(body) = bodies.iter().find(|b| b.structure == row.structure) {
            for (m, equipment) in body.parts() {
                let nearest = row.grounded.is_none()
                    && m.id.is_some()
                    && (&m.id, equipment) == (&row.member, row.equipment);
                let line = match m.line[..] {
                    // (A piece of equipment without a size or a rod, a point:
                    // a small cross.)
                    [p] => cross(p),
                    _ => m.line.windows(2).map(|w| [w[0], w[1]]).collect(),
                };
                for [a, b] in &line {
                    if let Some(s) = clip_seg(a, b) {
                        members.push((s, nearest));
                    }
                }
            }
        }
        out.push(InternalView {
            row: row.clone(),
            below,
            along,
            half,
            members,
            wires: drawn,
            strings,
        });
    }
    out
}

/// The sections of `row`'s state solved under another set than they are drawn
/// with, by id, and its jumper in that state ([`crate::internal_sets`]).
fn state_of<'a>(
    row: &InternalRow,
    case: &SolvedCase<'a>,
) -> (BTreeMap<&'a str, &'a SectionShape>, Option<&'a JumperShape>) {
    let (Some(under), Some(sets)) = (&row.under, case.sets) else {
        return (BTreeMap::new(), None);
    };
    let sections = (under.sections.iter())
        .filter_map(|(id, set)| sets.of.shape(sets, id, *set))
        .map(|s| (s.section.as_str(), s))
        .collect();
    let jumper = match &row.part {
        Part::Jumper(id) | Part::JumperOther(id) => (sets.jumpers.iter())
            .filter(|w| w.jumper == *id && Some(w.own) == under.jumper)
            .find(|w| w.sections.iter().all(|x| under.sections.contains(x)))
            .and_then(|w| w.solved.as_ref().ok()),
        _ => None,
    };
    (sections, jumper)
}

/// A cross 0.2 m wide about `p`, square to the axes.
fn cross(p: P3) -> Vec<[P3; 2]> {
    let end = |k: usize, by: f64| {
        let mut q = p;
        q[k] += by;
        q
    };
    (0..3).map(|k| [end(k, -0.1), end(k, 0.1)]).collect()
}

/// The case's spans and jumpers with their boxes in plan: (box, the
/// section's index (the jumpers after the sections), the span).
fn wire_boxes(case: &SolvedCase) -> Vec<([f64; 4], usize, usize)> {
    let bbox = |points: &[P3]| {
        points.iter().fold(
            [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            |b, p| {
                [
                    b[0].min(p[0]),
                    b[1].min(p[1]),
                    b[2].max(p[0]),
                    b[3].max(p[1]),
                ]
            },
        )
    };
    let n = case.sections.len();
    case.sections
        .iter()
        .enumerate()
        .flat_map(|(s, shape)| {
            shape
                .spans
                .iter()
                .enumerate()
                .map(move |(k, sp)| (bbox(&sp.points), s, k))
        })
        .chain(
            case.jumpers
                .iter()
                .enumerate()
                .map(|(j, js)| (bbox(&js.points), n + j, 0)),
        )
        .collect()
}

/// The id (`jumper:<id>` for a jumper) and the points of a wire of
/// [`wire_boxes`].
fn points_of<'a>(case: &'a SolvedCase, s: usize, span: usize) -> (String, &'a [P3]) {
    match case.sections.get(s) {
        Some(shape) => (shape.section.clone(), &shape.spans[span].points),
        None => {
            let j = &case.jumpers[s - case.sections.len()];
            (format!("jumper:{}", j.jumper), &j.points)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segment_is_clipped_to_the_box() {
        let lo = [0.0, 0.0, 0.0];
        let hi = [10.0, 10.0, 10.0];
        assert_eq!(
            clip([-5.0, 5.0, 5.0], [15.0, 5.0, 5.0], lo, hi),
            Some([[0.0, 5.0, 5.0], [10.0, 5.0, 5.0]])
        );
        assert_eq!(clip([-5.0, 20.0, 5.0], [15.0, 20.0, 5.0], lo, hi), None);
        let runs = clip_polyline(
            &[
                [-5.0, 5.0, 5.0],
                [5.0, 5.0, 5.0],
                [5.0, 5.0, 50.0],
                [8.0, 5.0, 50.0],
                [8.0, 5.0, 5.0],
            ],
            lo,
            hi,
        );
        assert_eq!(runs.len(), 2);
        assert_eq!(
            runs[0],
            vec![[0.0, 5.0, 5.0], [5.0, 5.0, 5.0], [5.0, 5.0, 10.0]]
        );
        assert_eq!(runs[1], vec![[8.0, 5.0, 10.0], [8.0, 5.0, 5.0]]);
    }
}
