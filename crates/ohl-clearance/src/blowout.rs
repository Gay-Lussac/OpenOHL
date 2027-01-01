// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Blowout: how far wires swung by the wind reach sideways. The swung
//! shapes are the solved shapes of a windy weather case (wind square to
//! each span, suspension strings swinging with it); this module measures
//! them against the edges of the right of way — a half width either side
//! of the route centreline — and reports where they go beyond.
//!
//! Clearances of blown-out wires to points (buildings, trees: LiDAR
//! classes) and to other wires are the radial clearances of the rules
//! ([`crate::rules`]) checked in the windy case.

use ohl_line::Line;
use ohl_line::route::project;

use crate::checks::Wire;
use crate::geometry::P3;

/// How far one wire reaches sideways from the centreline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowResult {
    /// Index of the wire.
    pub wire: usize,
    /// Largest offset to the right of the centreline (the outer
    /// subconductor's surface), m (negative: the wire stays left of it),
    /// and where (the centre line's point).
    pub right: (f64, P3),
    /// Largest offset to the left, m, and where.
    pub left: (f64, P3),
    /// Beyond the right-of-way edge, m: the larger of the two sides'
    /// overshoot (≤ 0: inside, by that margin).
    pub encroachment: f64,
}

/// A route's centreline and the structures on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Centreline {
    /// Structures of the route.
    pub structures: Vec<String>,
    /// The centreline (alignment, else through the structures).
    pub points: Vec<P3>,
}

/// The centrelines of a line's routes.
pub fn centrelines(line: &Line) -> Vec<Centreline> {
    line.alignment_views()
        .iter()
        .map(|r| Centreline {
            structures: r.structures.clone(),
            points: r.centreline(line),
        })
        .filter(|c| c.points.len() >= 2)
        .collect()
}

/// The sideways reach of every wire against a right of way `left` and
/// `right` m either side of its route's centreline: the routes holding
/// both structures the wire hangs between (all routes for a wire on none,
/// each point then measured to the nearest). Bundles reach out by their
/// radius, and every wire by its surface ([`Wire::outer_radius`]: the
/// outer envelope of the subconductors' surfaces). Wires without points
/// have no result.
///
/// Cost: wire points × centreline segments.
pub fn row_check(
    wires: &[Wire],
    centrelines: &[Centreline],
    left: f64,
    right: f64,
) -> Vec<RowResult> {
    let mut out = Vec::new();
    for (k, w) in wires.iter().enumerate() {
        let r = w.outer_radius();
        // (Its first two ends: those after them are clamps on it.)
        let on = |c: &&Centreline| {
            w.ends.len() >= 2
                && w.end_structures()
                    .take(2)
                    .all(|e| c.structures.iter().any(|s| s == e))
        };
        let mut routes: Vec<&Centreline> = centrelines.iter().filter(on).collect();
        if routes.is_empty() {
            routes = centrelines.iter().collect();
        }
        let mut best: Option<RowResult> = None;
        for p in &w.points {
            let Some(offset) = routes
                .iter()
                .map(|c| project(&c.points, *p).1)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            else {
                continue;
            };
            let b = best.get_or_insert(RowResult {
                wire: k,
                right: (f64::NEG_INFINITY, *p),
                left: (f64::NEG_INFINITY, *p),
                encroachment: f64::NEG_INFINITY,
            });
            if offset + r > b.right.0 {
                b.right = (offset + r, *p);
            }
            if -offset + r > b.left.0 {
                b.left = (-offset + r, *p);
            }
        }
        if let Some(mut b) = best {
            b.encroachment = (b.right.0 - right).max(b.left.0 - left);
            out.push(b);
        }
    }
    out
}

/// The wires under the sets their routes give besides the one they are drawn
/// with (`again`, [`crate::parameter_sets::solves_again`]; 2027-01-01), in
/// `case`: each side of `results` ([`row_check`] of `wires`, those as drawn)
/// takes the largest offset of all, and the encroachment with it. Gives, per
/// result, the parameters its larger side is under (none: as drawn), and what is
/// not solved, as "S1 (its case, under route B's parameters): why".
///
/// Expected cost: per set a solve of its sections; nothing on a line of one set.
pub fn worst_of_sets(
    again: &[crate::parameter_sets::SolvedAgain],
    library: &ohl_cables::Library,
    case: &ohl_weather::WeatherCase,
    centrelines: &[Centreline],
    [left, right]: [f64; 2],
    wires: &[Wire],
    results: &mut [RowResult],
) -> (Vec<Option<String>>, Vec<String>) {
    // Per result the parameters of its right and of its left side.
    let mut under: Vec<[Option<usize>; 2]> = vec![[None; 2]; results.len()];
    let mut failed = Vec::new();
    let at: std::collections::HashMap<(&str, usize), usize> = (results.iter().enumerate())
        .map(|(k, r)| ((wires[r.wire].section.as_str(), wires[r.wire].span), k))
        .collect();
    for (i, a) in again.iter().enumerate() {
        let pass = crate::pass::Pass::set(a);
        let mut shapes = Vec::new();
        let solved = pass.sections(library, case, &ohl_wirefe::default_fe_budget());
        for (section, r) in a.line.sections.iter().zip(solved) {
            match r {
                Some(Ok(s)) => shapes.push(s),
                Some(Err(e)) => {
                    failed.push(format!("{} ({}): {e}", section.id, pass.case(&case.name)));
                }
                None => {}
            }
        }
        let wires = crate::checks::wires_of(&a.line, &shapes, &[]);
        for more in row_check(&wires, centrelines, left, right) {
            let w = &wires[more.wire];
            let Some(&k) = at.get(&(w.section.as_str(), w.span)) else {
                continue;
            };
            let r = &mut results[k];
            if more.right.0 > r.right.0 {
                (r.right, under[k][0]) = (more.right, Some(i));
            }
            if more.left.0 > r.left.0 {
                (r.left, under[k][1]) = (more.left, Some(i));
            }
            r.encroachment = (r.right.0 - right).max(r.left.0 - left);
        }
    }
    let named = (results.iter().zip(under))
        .map(|(r, [of_right, of_left])| {
            let larger = r.right.0 - right >= r.left.0 - left;
            let of = if larger { of_right } else { of_left };
            of.map(|i| format!("under {}", again[i].set.words))
        })
        .collect();
    (named, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(y: f64, bundle: Vec<[f64; 2]>) -> Wire {
        Wire {
            section: "S".into(),
            span: 0,
            circuit: "c".into(),
            phase: "L1".into(),
            potential: None,
            bundle,
            // Swung out to the right (negative y) by up to 3 m mid-span.
            points: (0..=10)
                .map(|k| {
                    let t = k as f64 / 10.0;
                    [t * 300.0, y - 12.0 * t * (1.0 - t), 20.0]
                })
                .collect(),
            ends: vec![],
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    #[test]
    fn swung_wire_beyond_the_edge() {
        let centre = vec![Centreline {
            structures: vec!["T1".into(), "T2".into()],
            points: vec![[0.0, 0.0, 0.0], [300.0, 0.0, 0.0]],
        }];
        // Outer phase 6 m right of the centreline (y = −6), swung 3 m more:
        // 9 m right; a ROW of 8 m each side: 1 m beyond.
        let r = row_check(&[wire(-6.0, vec![])], &centre, 8.0, 8.0);
        assert!((r[0].right.0 - 9.0).abs() < 1e-9, "{r:?}");
        assert!((r[0].left.0 + 6.0).abs() < 1e-9);
        assert!((r[0].encroachment - 1.0).abs() < 1e-9);
        assert!((r[0].right.1[0] - 150.0).abs() < 1e-9);
        // A twin bundle 0.2 m either side adds its radius; a wider ROW on
        // the right holds it.
        let r = row_check(
            &[wire(-6.0, vec![[-0.2, 0.0], [0.2, 0.0]])],
            &centre,
            8.0,
            10.0,
        );
        assert!((r[0].encroachment + 0.8).abs() < 1e-9, "{r:?}");
        // A branch route crossing near the wire is not its route.
        let mut on_route = wire(-6.0, vec![]);
        on_route.ends = vec!["T1:1".into(), "T2:1".into()];
        let mut both = centre.clone();
        both.push(Centreline {
            structures: vec!["T2".into(), "B1".into()],
            points: vec![[150.0, -20.0, 0.0], [150.0, 100.0, 0.0]],
        });
        // … nor with a jumper hanging on it (before 2026-12-24 it was then
        // measured to the nearest of all routes).
        let mut tapped = on_route.clone();
        tapped.ends.push("tap:S:P1".into());
        let r = row_check(&[tapped], &both, 8.0, 8.0);
        assert!((r[0].right.0 - 9.0).abs() < 1e-9 && (r[0].left.0 + 6.0).abs() < 1e-9);
        let r = row_check(&[on_route], &both, 8.0, 8.0);
        assert!((r[0].right.0 - 9.0).abs() < 1e-9 && (r[0].left.0 + 6.0).abs() < 1e-9);
    }
}
