// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structures' loads with **posts that give way**
//! ([`mod@ohl_line::post::deflection`], 2026-12-28, in active development):
//! per point and component the larger of the solve with the posts giving way
//! and of the one with every post rigid, as for the structures' own
//! flexibility (the rule of 2026-11-15); of the moment about the point too, the
//! force's at its lever and the load's own together: on a hanging post the
//! moment of the top's way relieves the base.

use std::collections::BTreeSet;

use ohl_line::Line;

use crate::{AttachmentLoad, ByPoint, CaseOut, Loads, envelope, post_ice};

/// The points where a component of the load has one sign with the posts
/// giving way and the other with them rigid: the smaller of the two is not
/// kept ([`Turned::note`]).
#[derive(Debug, Clone, Default)]
pub(crate) struct Turned(BTreeSet<(String, String)>);

/// A component turned counts from this share of the larger one.
const COUNTS: f64 = 0.01;

impl Turned {
    /// Those of `other` too.
    pub(crate) fn merge(&mut self, other: Turned) {
        self.0.extend(other.0);
    }

    /// Only those at the structures `keep` keeps.
    pub(crate) fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.0.retain(|(s, _)| keep(s));
    }

    /// In words; none: nowhere.
    pub(crate) fn note(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| {
            let at: Vec<String> = self.0.iter().map(|(s, p)| format!("{p} on {s}")).collect();
            format!(
                "NOT ON THE SAFE SIDE where a load acts one way with the post insulators giving \
                 way and the other way with them rigid: only the larger of the two is kept, and a \
                 member that the smaller loads more is not checked for it. Safe: also compute the \
                 case without the posts' deflections: {}",
                at.join(", ")
            )
        })
    }

    fn look(&mut self, a: &AttachmentLoad, b: &AttachmentLoad) {
        let turned = |a: [f64; 3], b: [f64; 3]| {
            a.iter()
                .zip(b)
                .any(|(a, b)| a * b < 0.0 && a.abs().min(b.abs()) > COUNTS * a.abs().max(b.abs()))
        };
        if turned(a.factored, b.factored) || turned(moments(a)[1], moments(b)[1]) {
            self.0.insert((a.structure.clone(), a.label.clone()));
        }
    }
}

/// The whole moment of `l` about its point, the force's at its lever and its
/// own, structure axes (right, ahead, up), N·m: unfactored and factored.
fn moments(l: &AttachmentLoad) -> [[f64; 3]; 2] {
    let of = |force: [f64; 3], own: [f64; 3]| {
        // (Down is positive in the loads, up in these axes.)
        let m = post_ice::cross(l.lever, [force[0], force[1], -force[2]]);
        [0, 1, 2].map(|i| m[i] + own[i])
    };
    [of(l.local, l.couple), of(l.factored, l.couple_factored)]
}

/// The larger of both, point by point; what did not solve in either.
fn loads(way: Loads, rigid: Loads, line: &Line, turned: &mut Turned) -> Loads {
    let (mut at, mut failed, mut missing, _): Loads = way;
    let theirs: ByPoint = rigid.0;
    for (key, l) in theirs {
        let Some(e) = at.get_mut(&key) else {
            at.insert(key, l);
            continue;
        };
        turned.look(e, &l);
        let span = e.broken_span;
        let (mut most, other) = (moments(e), moments(&l));
        for i in 0..3 {
            if other[1][i].abs() > most[1][i].abs() {
                (most[0][i], most[1][i]) = (other[0][i], other[1][i]);
            }
        }
        envelope(e, &l, line);
        e.broken_span = span;
        // Its own moment: what the larger one has more than the forces kept
        // give at the lever.
        let kept = moments(e);
        for i in 0..3 {
            e.couple[i] += most[0][i] - kept[0][i];
            e.couple_factored[i] += most[1][i] - kept[1][i];
        }
    }
    for x in rigid.1 {
        if !failed.contains(&x) {
            failed.push(x);
        }
    }
    for x in rigid.2 {
        if !missing.contains(&x) {
            missing.push(x);
        }
    }
    // (By what they come from, they would not add up.)
    (at, failed, missing, Vec::new())
}

/// A case's loads with the posts giving way (`way`) and with them rigid.
pub(crate) fn larger(way: CaseOut, rigid: CaseOut, line: &Line) -> CaseOut {
    let mut turned = Turned::default();
    let mut lifted = way.lifted;
    lifted.merge(&rigid.lifted);
    let mut relieved = way.relieved;
    relieved.merge(rigid.relieved);
    let mut own_pull = way.own_pull;
    own_pull.merge(&rigid.own_pull);
    let mut broken_slack = way.broken_slack;
    broken_slack.merge(&rigid.broken_slack);
    let flexible = match (way.flexible, rigid.flexible) {
        (Some(Ok((a, mut info))), Some(Ok((b, other)))) => {
            info.passes += other.passes;
            info.elapsed += other.elapsed;
            for f in other.full_failed {
                if !info.full_failed.contains(&f) {
                    info.full_failed.push(f);
                }
            }
            Some(Ok((loads(a, b, line, &mut turned), info)))
        }
        (Some(Err(why)), _) | (_, Some(Err(why))) => Some(Err(why)),
        (a, None) => a,
        (None, b) => b,
    };
    CaseOut {
        rigid: loads(way.rigid, rigid.rigid, line, &mut turned),
        flexible,
        lifted,
        relieved,
        own_pull,
        broken_slack,
        turned,
    }
}
