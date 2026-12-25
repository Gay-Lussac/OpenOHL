// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Members cut at an attachment point placed along them. The joint of the
//! cut holds nothing by itself, so a design code takes each buckling axis
//! of the pieces between the points that hold it, as of any other member
//! (`cut_from` in the file, sent to the plugin by
//! `member-check-whole-lengths`, 2026-12-25). Two cases are left, said with
//! the result where the bracing gives a longer length than the piece keeps:
//!
//! - pieces cut by an earlier version, which wrote the whole member's
//!   length as their `lk`: it reads as one given by hand, and may be one;
//! - a plugin without that interface, which takes the whole member's length
//!   as given.
//!
//! Built, in active development, not approved yet.

use ohl_structures_fe::bracing::{IN_LINE_DEG, Point, Run};
use ohl_structures_fe::{CapacityMethod, Model};

/// Two members hold a joint every way when their directions are at least
/// this far apart, degrees (as the design codes' plugins take it).
const APART_DEG: f64 = 20.0;

/// Whether point `p` of `run` is held in every direction: a support, two
/// members apart, or (as the plugins) a run's end other members frame into.
fn held(run: &Run, p: &Point) -> bool {
    let end = p.at <= 1e-9 || p.at >= run.length - 1e-9;
    let apart = APART_DEG.to_radians().cos();
    let r = &p.restraints;
    p.support
        || (end && !r.is_empty())
        || r.iter().enumerate().any(|(k, a)| {
            r[..k].iter().any(|b| {
                let c: f64 = (0..3).map(|i| a.direction[i] * b.direction[i]).sum();
                c.abs() < apart
            })
        })
}

/// The members of `model` cut by an earlier version, each as its pieces in
/// order (indices; [`ohl_structures::on_members::cut_earlier`]).
fn cut_earlier(model: &Model) -> Vec<Vec<usize>> {
    let points: Vec<[f64; 3]> = model.nodes.iter().map(|n| n.point).collect();
    let rows: Vec<(Option<f64>, [usize; 2])> = model
        .members
        .iter()
        .map(|m| {
            let written = m.cut_from.is_none() && m.k == 1.0 && m.design.length_ratios.is_none();
            (m.lk.filter(|_| written), [m.i, m.j])
        })
        .collect();
    ohl_structures::on_members::cut_earlier(&points, &rows, IN_LINE_DEG.to_radians())
}

/// Whether the plugin of `model`'s method takes the pieces of a cut member
/// from the bracing (its `member-check-whole-lengths` export).
fn taken(model: &Model) -> bool {
    let Some(p) = model.capacity_plugin.as_ref() else {
        return false;
    };
    // (Not looked for yet: where this session looks for plugins.)
    let dir = (p.dir.clone()).or_else(|| crate::resolve(p, &crate::session_roots()).ok());
    dir.zip(crate::host().ok())
        .is_some_and(|(d, h)| h.has_member_check_whole_lengths(&d).unwrap_or(false))
}

/// The cut members (`cut`: their pieces) whose bracing may give a longer
/// buckling length than their `lk`, in words.
fn longer(model: &Model, cut: &[Vec<usize>]) -> Vec<String> {
    let bracing = ohl_structures_fe::bracing::bracing(model);
    let mut found = Vec::new();
    for pieces in cut {
        let Some(lk) = model.members[pieces[0]].lk else {
            continue;
        };
        let Some((run, _)) = bracing.of(pieces[0]) else {
            continue;
        };
        let spans = (run.members.iter().zip(&run.spans)).filter(|(m, _)| pieces.contains(m));
        let (from, to) = spans.fold((f64::INFINITY, 0.0f64), |(a, b), (_, s)| {
            (a.min(s.0), b.max(s.1))
        });
        let holds = || run.points.iter().filter(|p| held(run, p)).map(|p| p.at);
        let before = holds().filter(|a| *a <= from + 1e-6).reduce(f64::max);
        let after = holds().filter(|a| *a >= to - 1e-6).reduce(f64::min);
        let length = after.unwrap_or(run.length) - before.unwrap_or(0.0);
        // A free end: twice its length.
        let free = before.is_none() || after.is_none();
        let length = if free { 2.0 * length } else { length };
        if length > lk * (1.0 + 1e-6) {
            let ids: Vec<&str> = pieces
                .iter()
                .map(|&m| model.members[m].id.as_str())
                .collect();
            found.push(format!(
                "{} (keeps {lk:.2} m, the bracing may give up to {length:.2} m)",
                ids.join(" + ")
            ));
        }
    }
    found
}

/// What a run of `model` says of its members cut at an attachment point
/// whose bracing may give a longer buckling length than the one their
/// pieces keep; none: no such member, or the simple check, which takes no
/// length from the bracing.
pub fn cut_members_note(model: &Model) -> Option<String> {
    if model.analysis.capacity == CapacityMethod::Simple {
        return None;
    }
    let list = |found: &[String]| {
        let more = found.len().saturating_sub(6);
        let first = found.iter().take(6).cloned().collect::<Vec<_>>().join("; ");
        match more {
            0 => first,
            _ => format!("{first}; and {more} more"),
        }
    };
    let mut said = Vec::new();
    let earlier = cut_earlier(model);
    if !earlier.is_empty() {
        let found = longer(model, &earlier);
        if !found.is_empty() {
            said.push(format!(
                "NOT ON THE SAFE SIDE: {} member(s) cut at an attachment point by an earlier \
                 version keep the whole member's length (their lk) on every axis, as if it were \
                 given by hand, so the longer one from the bracing does not count: a joint at \
                 the member's end is not held in every direction, and its usage can be too low. \
                 To make it safe with a design code that works lengths out from the bracing \
                 (ASCE 10-97, SIA 263): OHL-Structure, Design › Member cross-sections, \
                 \"Lengths kept from a cut…\"; or place the point on a joint of the bracing: {}",
                found.len(),
                list(&found)
            ));
        }
    }
    let mut pieces: std::collections::BTreeMap<&str, Vec<usize>> = Default::default();
    for (k, m) in model.members.iter().enumerate() {
        if let Some(from) = m.cut_from.as_deref().filter(|_| m.lk_from_cut && m.check) {
            pieces.entry(from).or_default().push(k);
        }
    }
    if !pieces.is_empty() && !taken(model) {
        let found = longer(model, &pieces.into_values().collect::<Vec<_>>());
        if !found.is_empty() {
            said.push(format!(
                "NOT ON THE SAFE SIDE: {} member(s) cut at an attachment point are checked over \
                 the whole member's length on every axis: the plugin of this method does not take \
                 such pieces from the bracing (it has no member-check-whole-lengths export), \
                 which gives a longer length where a joint at the member's end is not held in \
                 every direction, and its usage can be too low. To make it safe: a version of the \
                 plugin that takes them, the longer length given as the pieces' lk, or the point \
                 placed on a joint of the bracing: {}",
                found.len(),
                list(&found)
            ));
        }
    }
    (!said.is_empty()).then(|| said.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A leg up z, its foot held, 3 m to N1 and 3 m on to N2 (held in both
    /// faces); its lower member cut at P, 1.5 m up. `at_n1`: the bracing at
    /// N1.
    fn leg(at_n1: &[&str], lk: &str, capacity: &str) -> Model {
        let mut t = format!(
            "[analysis]\nnonlinear = false\n{capacity}\n\
             [[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\nyield = \"355 MPa\"\n\
             [[section]]\nid = \"s\"\nmaterial = \"steel\"\narea = \"10 cm2\"\ni_min = \"20 cm4\"\n"
        );
        for (id, p, fixed) in [
            ("N0", [0.0, 0.0, 0.0], true),
            ("P", [0.0, 0.0, 1.5], false),
            ("N1", [0.0, 0.0, 3.0], false),
            ("N2", [0.0, 0.0, 6.0], false),
            ("X1", [2.0, 0.0, 3.0], true),
            ("Y1", [0.0, 2.0, 3.0], true),
            ("X2", [2.0, 0.0, 6.0], true),
            ("Y2", [0.0, 2.0, 6.0], true),
        ] {
            let [x, y, z] = p;
            let support = if fixed { "support = \"pinned\"\n" } else { "" };
            t.push_str(&format!(
                "[[node]]\nid = \"{id}\"\npoint = [\"{x} m\", \"{y} m\", \"{z} m\"]\n{support}"
            ));
        }
        let mut members = vec![
            ("L1", "N0", "P", lk),
            ("L1-2", "P", "N1", lk),
            ("L2", "N1", "N2", ""),
            ("BX2", "N2", "X2", ""),
            ("BY2", "N2", "Y2", ""),
        ];
        members.extend(at_n1.iter().map(|to| (*to, "N1", *to, "")));
        for (id, a, b, more) in members {
            t.push_str(&format!(
                "[[member]]\nid = \"{id}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"s\"\n{more}\n"
            ));
        }
        Model::parse(&t).unwrap_or_else(|e| panic!("{e}"))
    }

    /// N1 held along x only: along y the leg buckles over the 6 m from the
    /// foot to N2, the pieces keep 3 m (up to four times the strength).
    /// Held both ways, the pieces' length emptied, or the simple check:
    /// nothing to say.
    #[test]
    fn a_cut_member_whose_bracing_gives_more_is_said() {
        let lk = "lk = \"3.0 m\"";
        let said = cut_members_note(&leg(&["X1"], lk, "")).unwrap();
        for w in [
            "NOT ON THE SAFE SIDE",
            "1 member(s)",
            "L1 + L1-2",
            "3.00 m",
            "6.00 m",
        ] {
            assert!(said.contains(w), "{w}: {said}");
        }
        assert_eq!(cut_members_note(&leg(&["X1", "Y1"], lk, "")), None);
        assert_eq!(cut_members_note(&leg(&["X1"], "", "")), None);
        // A length of another size is one given by hand.
        assert_eq!(cut_members_note(&leg(&["X1"], "lk = \"2.5 m\"", "")), None);
        let simple = "capacity = \"simple\"";
        assert_eq!(cut_members_note(&leg(&["X1"], lk, simple)), None);
        // Cut now, its plugin not known to take the pieces: said too, in
        // other words.
        let from = "cut_from = \"L1\"";
        let without = "capacity = \"plugin:no-such/method\"";
        let said = cut_members_note(&leg(&["X1"], from, without)).unwrap();
        assert!(
            said.contains("member-check-whole-lengths") && said.contains("3.00 m"),
            "{said}"
        );
        assert_eq!(cut_members_note(&leg(&["X1", "Y1"], from, without)), None);
        assert_eq!(cut_members_note(&leg(&["X1"], from, simple)), None);
    }
}
