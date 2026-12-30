// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The sections of a line whose wires can come near those of some of its
//! sections, before any of them is solved (by the bounds of their spans,
//! [`crate::bound`]): what a check of some routes reads of the others, or
//! says it left out (moved here from OHL-Design 2026-12-30).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_line::{Line, Section};

/// A cell of the grid the other routes' sections are looked up in, m.
const CHORD_CELL: f64 = 500.0;

/// The sections that can come near those checked, by the bounds of their
/// spans before they are solved ([`crate::bound`]: a wire within its
/// margin of its chord, however it swings and sags).
pub struct Near {
    grid: crate::bound::SegmentGrid,
    /// The largest margin of a checked span.
    margin: f64,
    /// The highest a wire of any of them can be, m.
    pub top: f64,
    checked: BTreeMap<String, Vec<crate::SpanChord>>,
    others: Vec<(String, Vec<crate::SpanChord>)>,
}

impl Near {
    /// Those of `line`: the sections `checked`, and the `others` looked
    /// for.
    pub fn of(
        line: &Line,
        checked: &dyn Fn(&Section) -> bool,
        others: &dyn Fn(&Section) -> bool,
    ) -> Self {
        let by_id: HashMap<&str, &ohl_line::Structure> =
            line.structures.iter().map(|s| (s.id.as_str(), s)).collect();
        let chords = |s: &Section| crate::bound::chords_of(s, |id| by_id.get(id).copied());
        let mut out = Self {
            grid: crate::bound::SegmentGrid::new(CHORD_CELL),
            margin: 0.0,
            top: 0.0,
            checked: BTreeMap::new(),
            others: Vec::new(),
        };
        for s in line.sections.iter().filter(|s| checked(s)) {
            let cs = chords(s);
            for c in &cs {
                out.grid.add(c.a, c.b);
                out.margin = out.margin.max(c.margin);
                out.top = out.top.max(c.top);
            }
            out.checked.insert(s.id.clone(), cs);
        }
        for s in line.sections.iter().filter(|s| others(s)) {
            let cs = chords(s);
            out.top = cs.iter().map(|c| c.top).fold(out.top, f64::max);
            out.others.push((s.id.clone(), cs));
        }
        out
    }

    /// The others with a wire that can come within `reach`, m, of one
    /// checked; and the bounds of the sections checked and found.
    pub fn within(
        mut self,
        reach: f64,
    ) -> (BTreeSet<String>, BTreeMap<String, Vec<crate::SpanChord>>) {
        let mut found = BTreeSet::new();
        for (id, cs) in self.others {
            // Any point of either wire lies within its margin of its chord.
            if cs.iter().any(|c| {
                self.grid
                    .nearest(c.a, c.b, reach + c.margin + self.margin)
                    .is_some()
            }) {
                found.insert(id.clone());
                self.checked.insert(id, cs);
            }
        }
        (found, self.checked)
    }
}

/// The first wire of `wires` outside its span's bound (`bounds`): the others
/// were picked by those bounds, so one farther away may have been left out.
pub fn outside_bound<'a>(
    wires: impl IntoIterator<Item = &'a ohl_clearance::Wire>,
    bounds: &BTreeMap<String, Vec<crate::SpanChord>>,
) -> Option<&'a ohl_clearance::Wire> {
    wires.into_iter().find(|w| {
        let span = |c: &&crate::SpanChord| c.span == w.span;
        (bounds.get(&w.section))
            .and_then(|of| of.iter().find(span))
            .is_some_and(|c| !c.holds(&w.points))
    })
}
