// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The circuits and directions as they were worked out before O17's
//! question 29 (2026-12-11): every section searched for by its id, every
//! jumper gone through for each conductor path. Kept for the tests that
//! find [`super::circuits`] and [`super::directions`] the same (here and on
//! a synthetic country); not for use.

use std::collections::BTreeMap;

use super::{Circuit, Directions};
use crate::{Line, SectionPoint};

/// [`super::conductor_paths`] as before.
pub fn conductor_paths_searched(line: &Line) -> Vec<Vec<String>> {
    let n = line.sections.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut union = |a: usize, b: usize| {
        let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
        if ra != rb {
            parent[ra.max(rb)] = ra.min(rb);
        }
    };
    // Sections at each attachment point.
    let mut at: BTreeMap<(&str, u32), Vec<usize>> = BTreeMap::new();
    for (k, s) in line.sections.iter().enumerate() {
        for p in &s.points {
            at.entry((p.structure.as_str(), p.set)).or_default().push(k);
        }
    }
    for list in at.values() {
        for w in list.windows(2) {
            union(w[0], w[1]);
        }
    }
    for j in &line.jumpers {
        // Each end's section: at its section point, or that a tap hangs on
        // (a tap joins the jumper to its wire).
        let end = |e: &crate::JumperEnd| match e {
            crate::JumperEnd::Wire(p) => at
                .get(&(p.structure.as_str(), p.set))
                .and_then(|v| v.first().copied()),
            crate::JumperEnd::Tap { tap } => line
                .tap_section(tap, 0)
                .and_then(|s| line.sections.iter().position(|x| x.id == s.id)),
        };
        if let (Some(a), Some(b)) = (end(&j.from), end(&j.to)) {
            union(a, b);
        }
    }
    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for k in 0..n {
        let r = find(&mut parent, k);
        groups
            .entry(r)
            .or_default()
            .push(line.sections[k].id.clone());
    }
    groups.into_values().collect()
}

/// [`super::circuits`] as before.
pub fn circuits_searched(line: &Line) -> Vec<Circuit> {
    use std::collections::{BTreeSet, VecDeque};
    #[derive(Clone)]
    enum Edge {
        Section(String),
        Jumper(String),
    }
    let mut out = Vec::new();
    for path in conductor_paths_searched(line) {
        let sections: Vec<&crate::Section> = path
            .iter()
            .filter_map(|id| line.sections.iter().find(|s| &s.id == id))
            .collect();
        // Attachments and what joins them.
        let mut next: BTreeMap<SectionPoint, Vec<(SectionPoint, Edge)>> = BTreeMap::new();
        for s in &sections {
            for p in &s.points {
                next.entry(p.clone()).or_default();
            }
            for w in s.points.windows(2) {
                let e = Edge::Section(s.id.clone());
                next.entry(w[0].clone())
                    .or_default()
                    .push((w[1].clone(), e.clone()));
                next.entry(w[1].clone())
                    .or_default()
                    .push((w[0].clone(), e));
            }
        }
        // (A jumper on a tap branches off: not a link of the path.)
        for j in &line.jumpers {
            let (Some(from), Some(to)) = (j.from.point(), j.to.point()) else {
                continue;
            };
            if next.contains_key(from) && next.contains_key(to) {
                let e = Edge::Jumper(j.id.clone());
                next.get_mut(from)
                    .expect("known")
                    .push((to.clone(), e.clone()));
                next.get_mut(to).expect("known").push((from.clone(), e));
            }
        }
        let ends: Vec<SectionPoint> = next
            .iter()
            .filter(|(_, n)| n.len() <= 1)
            .map(|(p, _)| p.clone())
            .collect();
        let Some(first) = sections.first().and_then(|s| s.points.first()).cloned() else {
            continue;
        };
        // The chosen starts (ends of it listed in the line), else the end
        // first along the line.
        let along = |p: &SectionPoint| {
            line.wire_point(p)
                .and_then(|w| line.place_along([w.position[0], w.position[1]]))
                .unwrap_or((usize::MAX, f64::INFINITY))
        };
        let by_place = |a: &SectionPoint, b: &SectionPoint| {
            let (x, y) = (along(a), along(b));
            x.0.cmp(&y.0).then(x.1.total_cmp(&y.1))
        };
        let mut starts: Vec<SectionPoint> = ends
            .iter()
            .filter(|p| line.circuit_starts.contains(p))
            .cloned()
            .collect();
        let chosen = !starts.is_empty();
        if !chosen {
            starts = vec![
                ends.iter()
                    .min_by(|a, b| by_place(a, b))
                    .cloned()
                    .unwrap_or(first),
            ];
        }
        starts.sort_by(by_place);
        // Breadth first from all its starts: the order of everything.
        let (mut order, mut secs, mut jumps) = (Vec::new(), Vec::new(), Vec::new());
        let mut seen: BTreeSet<SectionPoint> = starts.iter().cloned().collect();
        let mut queue: VecDeque<SectionPoint> = starts.iter().cloned().collect();
        while let Some(p) = queue.pop_front() {
            order.push(p.clone());
            for (q, e) in &next[&p] {
                match e {
                    Edge::Section(id) if !secs.contains(id) => secs.push(id.clone()),
                    Edge::Jumper(id) if !jumps.contains(id) => jumps.push(id.clone()),
                    _ => {}
                }
                if seen.insert(q.clone()) {
                    queue.push_back(q.clone());
                }
            }
        }
        let mut others: Vec<SectionPoint> = ends
            .iter()
            .filter(|p| !starts.contains(p))
            .cloned()
            .collect();
        others.sort_by_key(|p| order.iter().position(|q| q == p));
        out.push(Circuit {
            sections: secs,
            jumpers: jumps,
            starts,
            ends: others,
            chosen,
            order,
        });
    }
    out
}

/// [`super::directions`] as before.
pub fn directions_searched(line: &Line) -> Directions {
    let mut out = Directions::default();
    for c in circuits_searched(line) {
        let place = |p: &SectionPoint| c.order.iter().position(|q| q == p);
        for id in &c.sections {
            let Some(s) = line.sections.iter().find(|s| &s.id == id) else {
                continue;
            };
            if let (Some(a), Some(b)) = (
                s.points.first().and_then(place),
                s.points.last().and_then(place),
            ) {
                out.sections.insert(id.clone(), a <= b);
            }
        }
        for id in &c.jumpers {
            let Some(j) = line.jumpers.iter().find(|j| &j.id == id) else {
                continue;
            };
            if let (Some(a), Some(b)) =
                (j.from.point().and_then(place), j.to.point().and_then(place))
            {
                out.jumpers.insert(id.clone(), a <= b);
            }
        }
    }
    out
}
