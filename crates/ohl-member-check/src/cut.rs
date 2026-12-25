// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Members cut at an attachment point placed along them: each piece keeps
//! the whole member's length as its buckling length (`lk`), which reads as
//! one given by hand and so wins over the length a design code works out
//! from the bracing. That one is longer where a joint at the member's end
//! does not hold it in every direction: said with the result (2026-12-25;
//! before, unsaid). Built, in active development, not approved yet.

use ohl_structures_fe::bracing::{Point, Run};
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

/// What a run of `model` says of its members cut at an attachment point
/// whose bracing may give a longer buckling length than the one their
/// pieces keep; none: no such member, or the simple check, which takes no
/// length from the bracing. Told from the file as it is (pieces in line
/// with one same `lk`, together that long), so also for pieces cut by an
/// earlier version.
pub fn cut_members_note(model: &Model) -> Option<String> {
    if model.analysis.capacity == CapacityMethod::Simple {
        return None;
    }
    let kept = |k: usize| -> Option<f64> {
        let m = &model.members[k];
        m.lk.filter(|_| m.k == 1.0 && m.design.length_ratios.is_none())
    };
    if !(0..model.members.len()).any(|k| kept(k).is_some()) {
        return None;
    }
    let mut found: Vec<String> = Vec::new();
    for run in &ohl_structures_fe::bracing::bracing(model).runs {
        let mut k = 0;
        while k < run.members.len() {
            // The pieces from `k` on that make up its `lk`.
            let whole = kept(run.members[k]).and_then(|lk| {
                let near = |l: f64| (l - lk).abs() <= 1e-6 * lk;
                let n = (k + 1..run.members.len())
                    .take_while(|&j| kept(run.members[j]) == Some(lk))
                    .find(|&j| near(run.spans[j].1 - run.spans[k].0))?;
                Some((n, lk))
            });
            let Some((last, lk)) = whole else {
                k += 1;
                continue;
            };
            let (from, to) = (run.spans[k].0, run.spans[last].1);
            let holds = || run.points.iter().filter(|p| held(run, p)).map(|p| p.at);
            let before = holds().filter(|a| *a <= from + 1e-6).reduce(f64::max);
            let after = holds().filter(|a| *a >= to - 1e-6).reduce(f64::min);
            let length = after.unwrap_or(run.length) - before.unwrap_or(0.0);
            // A free end: twice its length.
            let free = before.is_none() || after.is_none();
            let length = if free { 2.0 * length } else { length };
            if length > lk * (1.0 + 1e-6) {
                let pieces: Vec<&str> = (run.members[k..=last].iter())
                    .map(|&m| model.members[m].id.as_str())
                    .collect();
                found.push(format!(
                    "{} (keeps {lk:.2} m, the bracing may give up to {length:.2} m)",
                    pieces.join(" + ")
                ));
            }
            k = last + 1;
        }
    }
    if found.is_empty() {
        return None;
    }
    let more = found.len().saturating_sub(6);
    Some(format!(
        "NOT ON THE SAFE SIDE: {} member(s) cut at an attachment point keep their own length as \
         buckling length, as if it were given by hand, so the longer one from the bracing does \
         not count: a joint at the member's end is not held in every direction, and its usage can \
         be too low. To make it safe with a design code that works lengths out from the bracing \
         (ASCE 10-97, SIA 263), empty the pieces' lk (Design › Member cross-sections); or place the point on a \
         joint of the bracing: {}{}",
        found.len(),
        found.iter().take(6).cloned().collect::<Vec<_>>().join("; "),
        if more > 0 {
            format!("; and {more} more")
        } else {
            String::new()
        }
    ))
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
    }
}
