// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A fixed post insulator whose top **gives way** (2026-12-28, in active
//! development): the post with the deflection of its data sheet
//! ([`crate::InsulatorString::deflection`]: moved by δ across it under a load
//! P there) is a spring at its top, k = P/δ in every direction across it, and
//! as stiff along it as its assembly says. A post without the value is rigid,
//! as before, bit for bit.
//!
//! - **Sections**: the clamp on such a post is free on three springs to the
//!   structure ([`crate::solve`], `Shape::Post`), so the wires, their
//!   stringing and the clearances take it where it gives way to.
//! - **Jumpers** ending at its top or passing through its clamp, where no
//!   section does: the top and its jumpers in one balance
//!   (`crate::jumper`, `on_springs`).
//! - **Its ratings and the loads on the structure**: the larger of the post
//!   giving way and of the post rigid ([`rigid`]), the rule of 2026-11-15
//!   for the structures' own flexibility.
//!
//! The force acts at the top where it is; the loads keep the post's lever as
//! drawn and carry the difference as a moment ([`shifted`]).
//!
//! Simplifications: the clamp keeps its direction (a cantilever's top turns
//! by 1.5 δ over its length); the bending by the post's own wind and by the
//! moment of a jumper held in its clamp is left out of δ (their share of the
//! moment is in its ratings).

use nalgebra::Vector3;

use crate::{InsulatorString, Line, Point, Structure};

/// The spring at the top of a post that gives way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// Unit, from its base to its top as given.
    pub axis: Point,
    /// Its stiffness across the axis at its top, N/m.
    pub across: f64,
    /// Its stiffness along the axis, N/m.
    pub along: f64,
}

impl Spring {
    /// How far its top moves under `force` there, m (line axes).
    pub fn moved(&self, force: Point) -> Point {
        let (f, a) = (Vector3::from(force), Vector3::from(self.axis));
        let along = a * f.dot(&a);
        ((f - along) / self.across + along / self.along).into()
    }

    /// Two unit vectors across its axis, square to each other.
    pub(crate) fn across_axes(&self) -> [Vector3<f64>; 2] {
        let a = Vector3::from(self.axis);
        let other = if a.z.abs() < 0.9 {
            Vector3::z()
        } else {
            Vector3::x()
        };
        let first = a.cross(&other).normalize();
        [first, a.cross(&first)]
    }
}

/// What fixed post `post` of `structure` is in the solves of `line`: none
/// without a deflection (rigid); its spring; or why it is held rigid though
/// it gives one ([`notes`] says it).
pub fn of_post(
    line: &Line,
    structure: &Structure,
    post: &InsulatorString,
) -> Option<Result<Spring, String>> {
    let deflection = post.deflection.filter(|_| post.post && !post.hinged)?;
    let base = Vector3::from(structure.node(&post.top)?.position());
    let wire = structure.wire(&post.wire)?;
    let r = Vector3::from(wire.position) - base;
    let axis = r.try_normalize(1e-9)?;
    if let Some(set) = wire.set {
        let there = |p: &crate::SectionPoint| p.set == set && p.structure == structure.id;
        let sections: Vec<&crate::Section> = line
            .sections
            .iter()
            .filter(|s| s.points.iter().any(there))
            .collect();
        if sections.len() > 1 {
            return Some(Err(format!(
                "sections {} both end there: each is solved with the clamp held",
                sections
                    .iter()
                    .map(|s| s.id.as_str())
                    .collect::<Vec<_>>()
                    .join(" and ")
            )));
        }
        // (It is settled with its own post: one balance of both is not made.)
        let hinged = |p: &crate::SectionPoint| {
            line.structure(&p.structure).is_some_and(|s| {
                s.wire_at_set(p.set)
                    .is_some_and(|w| s.any_post_at(&w.label).is_some_and(|x| x.hinged))
            })
        };
        if sections.is_empty()
            && let Some(j) = line
                .jumpers
                .iter()
                .find(|j| j.points().any(there) && j.points().any(hinged))
        {
            return Some(Err(format!(
                "jumper {} there also ends at a hinged post, settled on its own",
                j.id
            )));
        }
        if let Some(s) = sections
            .iter()
            .find(|s| s.calculation.method() == crate::condition::Method::Rs)
        {
            return Some(Err(format!(
                "section {} is solved by the ruling span, which holds every clamp",
                s.id
            )));
        }
        if sections.is_empty()
            && let Some(j) = line
                .jumpers
                .iter()
                .find(|j| j.tension.is_some() && j.points().any(there))
        {
            return Some(Err(format!(
                "jumper {} there is given by its tension: a taut wire between held ends",
                j.id
            )));
        }
    }
    let stiffness = post.stiffness.unwrap_or(line.defaults.insulator_stiffness);
    Some(Ok(Spring {
        axis: axis.into(),
        across: deflection.stiffness(),
        along: stiffness / r.norm(),
    }))
}

/// The spring of the post at wire point `wire` of `structure`, if one gives
/// way there.
pub(crate) fn at(line: &Line, structure: &Structure, wire: &str) -> Option<Spring> {
    of_post(line, structure, structure.post_at(wire)?)?.ok()
}

/// Whether a post of `structure` gives way.
fn gives(line: &Line, structure: &Structure) -> bool {
    structure
        .strings
        .iter()
        .any(|x| matches!(of_post(line, structure, x), Some(Ok(_))))
}

/// Whether a post of `line` gives way.
pub fn any(line: &Line) -> bool {
    line.structures.iter().any(|s| gives(line, s))
}

/// The jumpers of `line` (indices) that move one another's ends: those on
/// posts that give way without a section there, by groups sharing a post. A
/// part of a line solving one of them takes its whole group.
pub fn sharing(line: &Line) -> Vec<std::collections::BTreeSet<usize>> {
    crate::jumper::sharing_tops(line)
}

/// `line` with every post rigid, where one gives way; none: none does (the
/// line itself is that line). What the ratings and the structures' loads are
/// also computed on.
pub fn rigid(line: &Line) -> Option<Line> {
    if !any(line) {
        return None;
    }
    let mut out = line.clone();
    for x in out.structures.iter_mut().flat_map(|s| &mut s.strings) {
        x.deflection = None;
    }
    Some(out)
}

/// The moment that takes `force`, acting at the top of the post at wire
/// point `wire` of `structure` where it moved to (`now`), back to its top as
/// drawn, N·m: the loads keep the lever as drawn. None where the post does
/// not give way.
pub fn shifted(
    line: &Line,
    structure: &Structure,
    wire: &str,
    now: Point,
    force: Point,
) -> Option<Point> {
    at(line, structure, wire)?;
    let u = Vector3::from(now) - Vector3::from(structure.wire(wire)?.position);
    Some(u.cross(&Vector3::from(force)).into())
}

/// The posts of `line` that give a deflection, in words: those that give way
/// (`loads`: with what the ratings and the loads take), and those held rigid
/// all the same, not on the safe side for a distance. None without one.
pub fn notes(line: &Line, loads: bool) -> Vec<String> {
    let (mut way, mut held) = (Vec::new(), Vec::new());
    for structure in &line.structures {
        for post in &structure.strings {
            match of_post(line, structure, post) {
                Some(Ok(_)) => way.push(format!("{} on {}", post.label, structure.id)),
                Some(Err(why)) => {
                    held.push(format!("{} on {} ({why})", post.label, structure.id));
                }
                None => {}
            }
        }
    }
    let mut out = Vec::new();
    if loads && !way.is_empty() {
        out.push(format!(
            "post insulators giving way at their top by their deflection (built, in active \
             development): their ratings and the loads on the structures take, value by value, \
             the larger of the posts giving way and of the posts rigid (two solves), so the \
             values of one point can come from both: {}",
            way.join(", ")
        ));
    }
    if !held.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE for distances: post insulators held rigid though they give a \
             deflection, so the wire or jumper there can be further aside or lower than computed \
             by that deflection at its load. Safe: a margin of that much on the distance: {}",
            held.join("; ")
        ));
    }
    out
}

#[cfg(test)]
#[path = "deflection_tests.rs"]
mod tests;
