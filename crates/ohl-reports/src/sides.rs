// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Which spans of a structure are its **back** spans and which its
//! **ahead** spans, one rule for every report naming them: seen along the
//! line's direction at the structure, on the first alignment whose run
//! holds it the sum of the unit vectors from the structure before it and to
//! the one after it; on none, the structure's own ahead axis. A span is
//! ahead when it leaves the structure with a part along that direction (or
//! square to it), whatever the order of its section's points.

use std::collections::HashMap;

use ohl_line::{Line, Point, SectionPoint};

/// The directions of a line at its structures.
pub(crate) struct Sides<'a> {
    /// Each structure's place and the line's direction there (a unit
    /// vector in plan).
    at: HashMap<&'a str, (Point, [f64; 2])>,
}

/// `v` as a unit vector (none: no length).
fn unit(v: [f64; 2]) -> Option<[f64; 2]> {
    let n = v[0].hypot(v[1]);
    (n > 1e-9).then(|| [v[0] / n, v[1] / n])
}

impl<'a> Sides<'a> {
    /// Those of `line`.
    ///
    /// Expected cost: linear in the structures and the alignments' runs.
    pub fn of(line: &'a Line) -> Self {
        let mut at: HashMap<&str, (Point, [f64; 2])> = HashMap::new();
        for s in &line.structures {
            let ahead = ohl_line::links::axes(s.orientation_deg).1;
            at.entry(&s.id).or_insert((s.position, ahead));
        }
        let mut found: HashMap<String, [f64; 2]> = HashMap::new();
        for view in line.alignment_views() {
            let run: Vec<(&String, Point)> = view
                .run()
                .filter_map(|id| Some((id, at.get(id.as_str())?.0)))
                .collect();
            for (k, (id, p)) in run.iter().enumerate() {
                let to = |q: &Point, from: &Point| unit([q[0] - from[0], q[1] - from[1]]);
                let back = k.checked_sub(1).and_then(|j| to(p, &run[j].1));
                let ahead = run.get(k + 1).and_then(|(_, q)| to(q, p));
                let sum = [back, ahead]
                    .into_iter()
                    .flatten()
                    .fold([0.0; 2], |a, v| [a[0] + v[0], a[1] + v[1]]);
                // (Turning straight back: the way it goes on.)
                if let Some(d) = unit(sum).or(ahead)
                    && !found.contains_key(*id)
                {
                    found.insert((*id).clone(), d);
                }
            }
        }
        for (id, d) in found {
            if let Some(e) = at.get_mut(id.as_str()) {
                e.1 = d;
            }
        }
        Self { at }
    }

    /// Whether the span from structure `id` to structure `other` is one of
    /// its ahead spans.
    pub fn is_ahead(&self, id: &str, other: &str) -> bool {
        match (self.at.get(id), self.at.get(other)) {
            (Some((p, d)), Some((q, _))) => (q[0] - p[0]) * d[0] + (q[1] - p[1]) * d[1] >= 0.0,
            _ => true,
        }
    }

    /// The ahead axis of a structure turned `orientation_deg`, looking
    /// along the line's direction at structure `id`: (right, ahead), unit
    /// vectors in plan.
    pub fn axes(&self, id: &str, orientation_deg: f64) -> ([f64; 2], [f64; 2]) {
        let (r, a) = ohl_line::links::axes(orientation_deg);
        match self.at.get(id) {
            Some((_, d)) if a[0] * d[0] + a[1] * d[1] < 0.0 => ([-r[0], -r[1]], [-a[0], -a[1]]),
            _ => (r, a),
        }
    }
}

/// The structure at the other end of span `span` of a section through
/// `points`, seen from structure `id`.
pub(crate) fn other_end<'p>(points: &'p [SectionPoint], span: usize, id: &str) -> Option<&'p str> {
    let (a, b) = (points.get(span)?, points.get(span + 1)?);
    Some(if a.structure == id {
        &b.structure
    } else {
        &a.structure
    })
}

/// `names`, each once, joined.
pub(crate) fn joined<'n>(names: impl IntoIterator<Item = &'n str>) -> String {
    let mut out: Vec<&str> = Vec::new();
    for n in names {
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::example;

    /// Along the example's alignment the structure before is back, the one
    /// after ahead, whichever way the structure itself is turned.
    #[test]
    fn back_and_ahead_follow_the_alignment() {
        let (mut line, ..) = example();
        for s in &mut line.structures {
            s.orientation_deg += 180.0;
        }
        let views = line.alignment_views();
        let sides = Sides::of(&line);
        let run: Vec<&String> = views[0].run().collect();
        assert!(run.len() > 2);
        for w in run.windows(2) {
            assert!(sides.is_ahead(w[0], w[1]) && !sides.is_ahead(w[1], w[0]));
            let o = line.structure(w[0]).unwrap().orientation_deg;
            let (right, ahead) = sides.axes(w[0], o);
            let (p, q) = (
                line.structure(w[0]).unwrap().position,
                line.structure(w[1]).unwrap().position,
            );
            assert!((q[0] - p[0]) * ahead[0] + (q[1] - p[1]) * ahead[1] > 0.0);
            // Right of ahead.
            assert!((ahead[1] - right[0]).abs() < 1e-12 && (ahead[0] + right[1]).abs() < 1e-12);
        }
    }
}
