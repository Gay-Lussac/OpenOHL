// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A part of a line: what solving some of its sections reads (the country
//! server's sub-lines, phase 6; a parameter set's part, O17 C3's question
//! 11). Moved here from `ohl_session::interest` (the same code), so that
//! the solve itself can take a part ([`crate::parameters::per_set`]).

use std::collections::BTreeSet;

use ohl_core::grid::Bounds;

use crate::index::{LineIndex, Of};
use crate::{JumperEnd, Line, Tap};

/// `ohl_session::Session::drawing_part` of any line (phase 12: an offline working
/// set's neighbours, taken again from the part the server wrote — the
/// same sub-line for the sections it holds whole).
pub fn line_part(
    line: &Line,
    structures: &[String],
    sections: &[String],
    alignments: &[String],
    near: f64,
) -> Line {
    let index = LineIndex::of(line);
    part_of(line, &index, structures, sections, alignments, near)
}

/// [`line_part`] with the line's index `index` made once (the session's
/// own, a set's parts).
pub fn part_of(
    line: &Line,
    index: &LineIndex,
    structures: &[String],
    sections: &[String],
    alignments: &[String],
    near: f64,
) -> Line {
    {
        let keep = solve_reads(line, index, structures, sections, alignments, near);
        let mut out = line.settings_only();
        out.alignment = line.alignment.clone();
        let places = |of: Of| -> Vec<usize> {
            let mut v: Vec<usize> = keep
                .iter()
                .filter(|(k, _)| *k == of)
                .filter_map(|(_, id)| index.position(of, id))
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        out.routes = places(Of::Route)
            .into_iter()
            .map(|k| line.routes[k].clone())
            .collect();
        out.alignments = places(Of::Alignment)
            .into_iter()
            .map(|k| line.alignments[k].clone())
            .collect();
        out.alignment_points = places(Of::AlignmentPoint)
            .into_iter()
            .map(|k| line.alignment_points[k].clone())
            .collect();
        out.structures = places(Of::Structure)
            .into_iter()
            .map(|k| line.structures[k].clone())
            .collect();
        out.sections = places(Of::Section)
            .into_iter()
            .map(|k| line.sections[k].clone())
            .collect();
        out.jumpers = places(Of::Jumper)
            .into_iter()
            .map(|k| line.jumpers[k].clone())
            .collect();
        out.spacers = places(Of::Spacer)
            .into_iter()
            .map(|k| line.spacers[k].clone())
            .collect();
        out
    }
}

/// Boxes by the square cells they cover ([`solve_reads`]): a box covering
/// too many cells (or not finite) is always looked at.
struct BoundsCells {
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
    always: Vec<usize>,
}

impl BoundsCells {
    /// The cells' side, m.
    const SIDE: f64 = 2000.0;
    /// A box covering more cells than this is always looked at.
    const MOST: i64 = 4096;

    fn cell(v: f64) -> i64 {
        (v / Self::SIDE).floor() as i64
    }

    /// The cells (inclusive ranges) of `b`; none: too many or not finite.
    fn range(b: &Bounds) -> Option<((i64, i64), (i64, i64))> {
        let ok = b.min.iter().chain(&b.max).all(|v| v.is_finite());
        if !ok {
            return None;
        }
        let (x0, x1) = (Self::cell(b.min[0]), Self::cell(b.max[0]));
        let (y0, y1) = (Self::cell(b.min[1]), Self::cell(b.max[1]));
        let n = (x1 - x0 + 1).saturating_mul(y1 - y0 + 1);
        (x1 >= x0 && y1 >= y0 && n <= Self::MOST).then_some(((x0, x1), (y0, y1)))
    }

    fn of(bounds: &[Option<Bounds>]) -> Self {
        let mut cells: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        let mut always = Vec::new();
        for (k, b) in bounds.iter().enumerate() {
            let Some(b) = b else { continue };
            match Self::range(b) {
                Some(((x0, x1), (y0, y1))) => {
                    for x in x0..=x1 {
                        for y in y0..=y1 {
                            cells.entry((x, y)).or_default().push(k);
                        }
                    }
                }
                None => always.push(k),
            }
        }
        Self { cells, always }
    }

    /// Calls `f` with every box that may meet `b` (some more than once).
    fn meeting(&self, b: &Bounds, mut f: impl FnMut(usize)) {
        for &k in &self.always {
            f(k);
        }
        match Self::range(b) {
            Some(((x0, x1), (y0, y1))) => {
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        for &k in self.cells.get(&(x, y)).into_iter().flatten() {
                            f(k);
                        }
                    }
                }
            }
            None => {
                for ks in self.cells.values() {
                    for &k in ks {
                        f(k);
                    }
                }
            }
        }
    }
}

/// How far around a section the alignments are read when it is solved
/// alone, m: the line's direction at the section is read from the nearest
/// one, and a span point placed by station from its route (the tile
/// packager's sub-line, a working set's context).
pub const SOLVE_NEAR: f64 = 500.0;

/// What solving each of `sections` alone reads in `line` (and
/// `structures`, `alignments` with their points and routes): its
/// structures; every section and jumper at them (a jumper tapped on a span
/// of a section there too), each jumper with the structures and the
/// sections of both its ends, the structures of its helping strings, what
/// its taps lead to and the jumpers hanging on it; its spacers and the
/// sections they join; the structures of every section kept; the
/// alignments whose points' bounds come within `near` of those
/// structures, with their points and routes; the structures' own routes.
pub fn solve_reads(
    line: &Line,
    index: &LineIndex,
    structures: &[String],
    sections: &[String],
    alignments: &[String],
    near: f64,
) -> BTreeSet<(Of, String)> {
    let mut keep: BTreeSet<(Of, String)> = BTreeSet::new();
    for id in structures {
        keep.insert((Of::Structure, id.clone()));
    }
    let mut aligned: BTreeSet<String> = alignments.iter().cloned().collect();
    // The alignments' bounds, by place (their points found in the line).
    let bounds: Vec<Option<Bounds>> = line
        .alignments
        .iter()
        .map(|a| {
            Bounds::of_points(
                a.points
                    .iter()
                    .filter_map(|p| index.alignment_point(line, p).map(|p| &p.position)),
            )
        })
        .collect();
    // The alignments by place (O17, C3's question 19): those whose bounds
    // meet a section's surroundings found through the cells they cover,
    // not by every alignment for every section (the same alignments).
    let by_place = BoundsCells::of(&bounds);
    let mut seen: Vec<usize> = vec![0; bounds.len()];
    let mut round = 0usize;
    for id in sections {
        let Some(s) = index.section(line, id) else {
            continue;
        };
        let mut secs: BTreeSet<String> = [id.clone()].into();
        let mut at: BTreeSet<String> = BTreeSet::new();
        for p in &s.points {
            at.insert(p.structure.clone());
        }
        let mut jumpers: BTreeSet<String> = BTreeSet::new();
        for t in &at {
            secs.extend(index.referrers_of(Of::Structure, t, Of::Section).cloned());
            jumpers.extend(index.referrers_of(Of::Structure, t, Of::Jumper).cloned());
        }
        for x in &secs {
            jumpers.extend(index.referrers_of(Of::Section, x, Of::Jumper).cloned());
        }
        for x in index.referrers_of(Of::Section, id, Of::Spacer) {
            keep.insert((Of::Spacer, x.clone()));
            if let Some(k) = index.position(Of::Spacer, x) {
                let sp = &line.spacers[k];
                secs.insert(sp.a.section.clone());
                secs.insert(sp.b.section.clone());
            }
        }
        // Jumpers with what their load on a clamp is worked out from: the
        // structures of both their ends and of their helping strings (one
        // missing, the jumper would weigh nothing), the sections holding
        // their far ends (one that pulls does so from where its clamps
        // are), what their taps lead to (sections with their structures,
        // jumpers), and the jumpers hanging on them, whose load goes on to
        // their ends.
        let mut todo: Vec<String> = jumpers.iter().cloned().collect();
        let mut done: BTreeSet<String> = BTreeSet::new();
        while let Some(j) = todo.pop() {
            let Some(jp) = index.jumper(line, &j) else {
                continue;
            };
            if !done.insert(j.clone()) {
                continue;
            }
            for end in [&jp.from, &jp.to] {
                match end {
                    JumperEnd::Tap { tap: Tap::Span(r) } => {
                        keep.insert((Of::Section, r.section.clone()));
                        if let Some(tapped) = index.section(line, &r.section) {
                            at.extend(tapped.points.iter().map(|p| p.structure.clone()));
                        }
                    }
                    JumperEnd::Tap {
                        tap: Tap::Jumper { jumper, .. },
                    } => todo.push(jumper.clone()),
                    JumperEnd::Wire(p) => {
                        at.insert(p.structure.clone());
                        let there = index.at_point(&p.structure, p.set, Of::Section);
                        secs.extend(there.cloned());
                    }
                }
            }
            for c in jp.supports() {
                at.insert(c.structure_id(jp).to_owned());
            }
            todo.extend(index.referrers_of(Of::Jumper, &j, Of::Jumper).cloned());
            keep.insert((Of::Jumper, j));
        }
        for x in &secs {
            keep.insert((Of::Section, x.clone()));
            if let Some(sx) = index.section(line, x) {
                for p in &sx.points {
                    at.insert(p.structure.clone());
                }
            }
        }
        let near_box = Bounds::of_points(
            at.iter()
                .filter_map(|t| index.structure(line, t).map(|s| &s.position)),
        )
        .map(|b| b.grown(near));
        for t in at {
            if let Some(st) = index.structure(line, &t) {
                for r in &st.routes {
                    keep.insert((Of::Route, r.clone()));
                }
            }
            keep.insert((Of::Structure, t));
        }
        if let Some(near_box) = near_box {
            round += 1;
            let stamp = round;
            by_place.meeting(&near_box, |k| {
                if seen[k] == stamp {
                    return;
                }
                seen[k] = stamp;
                if bounds[k].is_some_and(|b| b.intersects(&near_box)) {
                    aligned.insert(line.alignments[k].id.clone());
                }
            });
        }
    }
    for a in &aligned {
        let Some(k) = index.position(Of::Alignment, a) else {
            continue;
        };
        let al = &line.alignments[k];
        keep.insert((Of::Alignment, a.clone()));
        keep.insert((Of::Route, al.route.clone()));
        for p in &al.points {
            keep.insert((Of::AlignmentPoint, p.clone()));
        }
    }
    keep
}
