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

/// How far around a section the alignments are read when it is solved
/// alone, m: the line's direction at the section is read from the nearest
/// one, and a span point placed by station from its route (the tile
/// packager's sub-line, a working set's context).
pub const SOLVE_NEAR: f64 = 500.0;

/// What solving each of `sections` alone reads in `line` (and
/// `structures`, `alignments` with their points and routes): its
/// structures; every section and jumper at them (a jumper tapped on a span
/// of a section there too, with what its taps lead to); its spacers and
/// the sections they join; the structures of every section kept; the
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
        // Jumpers with what their taps lead to (sections, jumpers).
        let mut todo: Vec<String> = jumpers.iter().cloned().collect();
        while let Some(j) = todo.pop() {
            let Some(jp) = index.jumper(line, &j) else {
                continue;
            };
            keep.insert((Of::Jumper, j.clone()));
            for end in [&jp.from, &jp.to] {
                match end {
                    JumperEnd::Tap { tap: Tap::Span(r) } => {
                        keep.insert((Of::Section, r.section.clone()));
                    }
                    JumperEnd::Tap {
                        tap: Tap::Jumper { jumper, .. },
                    } => {
                        if !keep.contains(&(Of::Jumper, jumper.clone())) {
                            todo.push(jumper.clone());
                        }
                    }
                    JumperEnd::Wire(_) => {}
                }
            }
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
            for (k, b) in bounds.iter().enumerate() {
                if b.is_some_and(|b| b.intersects(&near_box)) {
                    aligned.insert(line.alignments[k].id.clone());
                }
            }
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
