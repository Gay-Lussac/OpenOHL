// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A pile through the pad: pushed, its head goes up through it, pulled, down
//! and out of it.
//!
//! As for the chimney ([`super::Pad::around`]) the shear in a section at the
//! face: all round a head, and from its face straight to one or two of the
//! pad's free edges. Heads near each other can go through the pad together, in
//! one section round all of them: looked at for the heads within every
//! rectangle along the pad's sides or at 45° to them, as long as cracks at 45°
//! from one and the next meet within the pad.
//!
//! Further out a section is longer, but one that ends at an edge has the force
//! farther beside its middle. So the same sections are looked at half the pad's
//! height out too, where a crack at 45° is half way through.
//!
//! What goes through a section is the larger of two: what the heads within it
//! push or pull alone, and that with the ground's pressure there and less what
//! lies on it. The moments of heads held in the pad turn it, or do not where
//! they would help.

use std::collections::{BTreeMap, BTreeSet};

use nalgebra::{Matrix3, Vector3};
use ohl_foundation_model::piles::PileRow;
use ohl_foundation_model::plan::{P, area, circle, common, hull, to_the_edge};

use super::{
    Assumption, CaseResult, MethodResult, OnBase, PAD_PILES, Pad, SIDES, Up, WAYS, add, at, edges,
    second_of,
};
use crate::hold::About;
use crate::methods::{neutral, not_safe, not_safe_here, safe};
use crate::plane::second;
use crate::value;

/// So many heads of a group are named one by one.
const NAMED: usize = 4;

/// Heads this near to a line lie on it, m.
const NEAR: f64 = 1e-6;

/// The head of a pile in the pad.
struct Head {
    /// "pile 2 of outer row".
    title: String,
    /// Half its width, m.
    r: f64,
    at: P,
}

impl Head {
    /// Round it, `out` from its face, as far as the pad goes: `half` its
    /// sides.
    fn outline(&self, out: f64, half: [f64; 2]) -> Vec<P> {
        let on_it = |p: P| [0, 1].map(|i| p[i].clamp(-half[i], half[i]));
        circle(self.at, self.r + out)
            .into_iter()
            .map(on_it)
            .collect()
    }
}

/// A section round one head or several.
struct Around {
    /// So far from their faces, m.
    out: f64,
    /// At which of the pad's sides it ends ([`SIDES`]).
    ends: Vec<usize>,
    /// What of the pad lies within it, its area and first moments, and which
    /// heads.
    part: Vec<P>,
    own: [f64; 3],
    heads: Vec<usize>,
    /// The chimney stands on all of it.
    under: bool,
    /// The corners of its lines, their length, m, and middle.
    corners: Vec<P>,
    long: f64,
    middle: P,
    /// The inverse of its second moments, and how far its corners and those of
    /// `part` lie from its middle at most, m.
    inverse: Matrix3<f64>,
    far: [f64; 2],
}

impl Around {
    /// The shear per metre as a plane over the pad, by a force and its first
    /// moments.
    fn plane(&self, [f, x, y]: [f64; 3]) -> [f64; 3] {
        let q = self.inverse * Vector3::new(f, x, y);
        [q[0], q[1], q[2]]
    }

    /// The largest shear per metre along it, never less than there is: by what
    /// it is at the middle and how steep the plane.
    fn at_most(&self, plane: [f64; 3]) -> f64 {
        at(plane, self.middle).abs() + plane[1].hypot(plane[2]) * self.far[0]
    }

    fn most(&self, plane: [f64; 3]) -> f64 {
        let along = self.corners.iter().map(|p| at(plane, *p).abs());
        along.fold(0.0, f64::max)
    }

    /// No more shear per metre than this by a force of 1 anywhere in it.
    fn by_one(&self) -> f64 {
        let steep = self.inverse[(1, 1)] + self.inverse[(2, 2)];
        1.0 / self.long + self.far[0] * self.far[1] * steep
    }
}

/// The largest shear found.
struct Worst<'a> {
    stress: f64,
    /// Per metre of the section, N/m, and the depth it is over, m.
    per_metre: f64,
    deep: f64,
    force: f64,
    /// The moments of the heads that are in it, N·m.
    turns: f64,
    /// The ground's pressure within the section and what lies there count.
    whole: bool,
    on: &'a OnBase,
    of: &'a Around,
}

impl Pad<'_> {
    /// Its heads as they stand in `on`, in the order of the rows.
    fn heads_in(&self, rows: &[PileRow], on: &OnBase) -> Vec<Head> {
        rows.iter()
            .enumerate()
            .flat_map(|(k, row)| {
                let title = row.title(k);
                let wide = (row.casing.as_ref()).map_or(row.diameter, |c| c.diameter);
                (1..=row.at.len()).map(move |n| (format!("pile {n} of {title}"), wide.si() / 2.0))
            })
            .zip(&on.piles)
            .map(|((title, r), p)| Head { title, r, at: p.at })
            .collect()
    }

    /// What of the pad lies within a section `out` from the faces of `group`
    /// that ends at `ends`, and the group with every head whose middle comes to
    /// lie there. `round`: the shapes round the groups there have been.
    fn closed(
        &self,
        heads: &[Head],
        group: &[usize],
        (out, ends): (f64, &[usize]),
        round: &mut BTreeMap<Vec<usize>, Vec<P>>,
    ) -> (Vec<usize>, Vec<P>) {
        let mut group = group.to_vec();
        loop {
            let round = round.entry(group.clone()).or_insert_with(|| {
                let of = |k: &usize| heads[*k].outline(out, self.half);
                hull(group.iter().flat_map(of).collect())
            });
            let mut points = round.clone();
            for (axis, sign, _) in ends.iter().map(|s| SIDES[*s]) {
                for k in 0..points.len() {
                    let mut to = points[k];
                    to[axis] = sign * self.half[axis];
                    points.push(to);
                }
            }
            let part = hull(points);
            let more = |k: &usize| !group.contains(k) && to_the_edge(&[heads[*k].at], &part) >= 0.0;
            let more: Vec<usize> = (0..heads.len()).filter(more).collect();
            if more.is_empty() {
                return (group, part);
            }
            group.extend(more);
            group.sort_unstable();
        }
    }

    /// The section round `part`; none under the chimney, where what the heads
    /// push goes straight into it.
    fn section(
        &self,
        heads: &[Head],
        (group, part): (Vec<usize>, Vec<P>),
        out: f64,
        ends: &[usize],
    ) -> Option<Around> {
        let under = |p: &[P]| area(&common(p, &self.chimney));
        let own: f64 = group
            .iter()
            .map(|k| under(&heads[*k].outline(out, self.half)))
            .sum();
        if under(&part) > own + 1e-9 {
            return None;
        }
        let lines: Vec<[P; 2]> = edges(&part)
            .filter(|l| !ends.iter().any(|s| self.is_on(l, *s)))
            .collect();
        let of_lines = second_of(&lines);
        let long = of_lines[(0, 0)];
        let middle = [1, 2].map(|i| of_lines[(0, i)] / long);
        let mut corners: Vec<P> = lines.into_iter().flatten().collect();
        corners.dedup();
        let far = [&corners, &part].map(|all| {
            let away = |p: &P| (p[0] - middle[0]).hypot(p[1] - middle[1]);
            all.iter().map(away).fold(0.0, f64::max)
        });
        let own = second(&part);
        Some(Around {
            out,
            under: under(&part) > area(&part) - 1e-9,
            inverse: of_lines.try_inverse()?,
            corners,
            long,
            middle,
            far,
            ends: ends.to_vec(),
            own: [0, 1, 2].map(|i| own[(0, i)]),
            part,
            heads: group,
        })
    }

    /// All sections looked at.
    fn sections(&self, heads: &[Head]) -> Vec<Around> {
        let free: Vec<usize> = (0..4).filter(|s| !self.leaves[*s]).collect();
        let mut ends: Vec<Vec<usize>> = vec![Vec::new()];
        ends.extend(free.iter().map(|s| vec![*s]));
        for (k, a) in free.iter().enumerate() {
            ends.extend(free[k + 1..].iter().map(|b| vec![*a, *b]));
        }
        let groups = groups_of(heads);
        let mut all = Vec::new();
        for out in [0.0, self.high / 2.0] {
            let mut round = BTreeMap::new();
            for ends in &ends {
                let mut seen = BTreeSet::new();
                for group in &groups {
                    let closed = self.closed(heads, group, (out, ends), &mut round);
                    if seen.insert(closed.0.clone()) && linked(heads, &closed.0, self.high) {
                        all.extend(self.section(heads, closed, out, ends));
                    }
                }
            }
        }
        all
    }

    /// A pile pushed or pulled through the pad, of those in `rows`.
    pub(super) fn heads_through(&self, rows: &[PileRow]) -> MethodResult {
        let bases = || (self.found.methods.iter()).flat_map(|m| &m.cases);
        let on = bases().flat_map(|c| &c.base).find(|b| !b.piles.is_empty());
        let heads = on.map_or_else(Vec::new, |on| self.heads_in(rows, on));
        let sections = self.sections(&heads);
        let about = About {
            id: PAD_PILES,
            title: "Inside the concrete, pad: a pile through it",
            source: "equilibrium round the pile's face",
            assumptions: self.said_of_heads(),
        };
        self.found(about, |r, k| {
            let states: Vec<&OnBase> = (self.found.methods.iter())
                .filter_map(|m| m.cases.get(k))
                .flat_map(|c| &c.base)
                .filter(|on| on.piles.len() == heads.len() && !heads.is_empty())
                .collect();
            let mut worst: Option<Worst> = None;
            for on in &states {
                self.worst_of_heads(&sections, on, &mut worst);
            }
            match worst {
                Some(w) => told(r, &w, &heads, self.corner),
                None if !states.is_empty() => {
                    r.values
                        .push(value("shear round the pile's face", "τ", 0.0, "Pa"));
                    r.notes.push(UNDER.into());
                }
                None => {}
            }
        })
    }

    fn worst_of_heads<'a>(
        &self,
        sections: &'a [Around],
        on: &'a OnBase,
        worst: &mut Option<Worst<'a>>,
    ) {
        // (What beams bring to a corner is not split up so.)
        let up = (!self.corner).then(|| self.up(on));
        // What presses most on a square metre, and per metre of the edges.
        let presses = match &up {
            Some(Up::Ground(plane, pressed)) => {
                (pressed.iter().map(|p| at(*plane, *p).abs())).fold(0.0, f64::max)
            }
            Some(Up::Edges(q)) if *q == [0.0; 3] => 0.0,
            Some(Up::Edges(_)) => f64::INFINITY,
            None => 0.0,
        };
        let deep = [false, true].map(|above| self.deep(above, 0..4));
        let least = deep[0].min(deep[1]);
        for of in sections {
            let (mut alone, mut turns) = ([0.0; 3], [0.0; 2]);
            for p in of.heads.iter().map(|k| &on.piles[*k]) {
                add(&mut alone, p.up, p.at);
                turns = [turns[0] + p.turns[0], turns[1] + p.turns[1]];
            }
            let turned = |[f, x, y]: [f64; 3]| [[f, x + turns[0], y + turns[1]], [f, x, y]];
            let alone_only = self.corner || (of.ends.is_empty() && of.heads.len() == 1);
            let mut states = vec![(false, alone)];
            if !alone_only {
                let beside = [0, 1, 2].map(|i| alone[i] - on.over * of.own[i]);
                // (The ground is only looked at where it can make it the worst.)
                let can = (turned(beside).iter())
                    .map(|l| of.at_most(of.plane(*l)))
                    .fold(0.0, f64::max)
                    + if presses > 0.0 {
                        presses * of.own[0] * of.by_one()
                    } else {
                        0.0
                    };
                if worst.as_ref().is_none_or(|w| can / least > w.stress) {
                    let ground = up.as_ref().filter(|_| presses > 0.0);
                    let ground =
                        ground.map_or([0.0; 3], |up| self.presses_within(up, &of.part, &of.ends));
                    states.push((true, [0, 1, 2].map(|i| beside[i] + ground[i])));
                }
            }
            for (whole, forces) in states {
                let force = forces[0];
                if of.under && force > 0.0 {
                    continue;
                }
                let deep = deep[usize::from(force > 0.0)];
                for (k, load) in turned(forces).into_iter().enumerate() {
                    let plane = of.plane(load);
                    let more = |q: f64| worst.as_ref().is_none_or(|w| q / deep > w.stress);
                    if !more(of.at_most(plane)) {
                        continue;
                    }
                    let per_metre = of.most(plane);
                    if more(per_metre) {
                        *worst = Some(Worst {
                            stress: per_metre / deep,
                            per_metre,
                            deep,
                            force,
                            turns: if k == 0 {
                                turns[0].hypot(turns[1])
                            } else {
                                0.0
                            },
                            whole,
                            on,
                            of,
                        });
                    }
                }
            }
        }
    }

    /// What is said of a pile through the pad.
    fn said_of_heads(&self) -> Vec<Assumption> {
        let mut out = vec![
            safe(
                "all that a head pushes or pulls goes through the pad in one section at its face, \
                 as wide as the pile's casing or, without one, its hole: all round it, or one that \
                 ends at one or two of the pad's edges, where the force beside the section's middle \
                 turns it too; in sections round heads so near that cracks at 45° from them meet in \
                 the pad; and in the same ones half the pad's height out; the largest stress of all \
                 of them counts",
            ),
            safe(
                "the ground's pressure within a section and what lies on the pad there count where \
                 they give more, and not where they give less",
            ),
            safe(
                "the moment of a head that is held goes into the pad as shear alone, straight from \
                 side to side of the section, though a head that reaches far into the pad presses \
                 sideways against it too; it is left out where it would give less",
            ),
            neutral(
                "a section that goes under the chimney is not one: what the piles push goes into \
                 the chimney there; nor is one round a pile that stands wholly under it and pushes",
            ),
            not_safe(
                "how far a head goes into the pad is not given: a pushed one is taken at its \
                 underside, a pulled one as held at its top; with less concrete over the one or \
                 under what holds the other the stress is larger in proportion; safe with the shear \
                 per metre over the height there is",
            ),
            not_safe(
                "what a head pushes sideways, towards an edge near it, is not looked at; safe with \
                 rings round the heads that hold it",
            ),
        ];
        if !self.held() {
            return out;
        }
        let why = match self.piles_bent() {
            Some(m) if m.missing.is_empty() => return out,
            Some(m) => m.missing.join("; "),
            None => "not calculated".to_owned(),
        };
        out.push(not_safe_here(&format!(
            "the moments at the heads are not known ({why}) and not in it; they turn a section \
             and make its shear larger; safe with those values given, or with heads that turn \
             freely"
        )));
        out
    }
}

/// Said of a section with piles in it that push and others that pull.
pub(crate) const UNLIKE: &str = "some of these piles push and others pull: their forces cancel in \
     part, and all the turning that is left counts as shear; the pad's bending takes a part of it \
     in truth, so this is on the safe side, often far: the mean over the section is given beside it";

/// Said where no pile has a section of its own.
const UNDER: &str = "every pile stands under the chimney and pushes into it";

/// Whether the heads of `group` are one group: from each to the next no farther
/// than cracks at 45° from their faces meet within the pad's height. None is
/// no group.
fn linked(heads: &[Head], group: &[usize], high: f64) -> bool {
    let Some((first, rest)) = group.split_first() else {
        return false;
    };
    let (mut found, mut left) = (vec![*first], rest.to_vec());
    while let Some(a) = found.pop() {
        let a = &heads[a];
        let (meet, apart): (Vec<usize>, _) = left.into_iter().partition(|b| {
            let b = &heads[*b];
            let away = (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]);
            away <= a.r + b.r + 2.0 * high
        });
        found.extend(meet);
        left = apart;
    }
    left.is_empty()
}

/// The heads that lie within a rectangle along the pad's sides, or one turned by
/// 45°, for every such one: each head alone, neighbours, rows along an edge,
/// those in a corner. (Held against all groups of up to seven heads on 1966
/// invented pads: the worst of all was among these on 99 of 100.)
fn groups_of(heads: &[Head]) -> Vec<Vec<usize>> {
    let square: Vec<P> = heads.iter().map(|h| h.at).collect();
    let turned: Vec<P> = square.iter().map(|p| [p[0] + p[1], p[1] - p[0]]).collect();
    let mut seen = BTreeSet::new();
    for at in [square, turned] {
        let [x, y] = [0, 1].map(|axis| spans(&at, axis));
        for (x, y) in x.iter().flat_map(|x| y.iter().map(move |y| (x, y))) {
            let within = |v: f64, [a, b]: [f64; 2]| (a - NEAR..=b + NEAR).contains(&v);
            let group: Vec<usize> = (0..at.len())
                .filter(|k| within(at[*k][0], *x) && within(at[*k][1], *y))
                .collect();
            if !group.is_empty() {
                seen.insert(group);
            }
        }
    }
    seen.into_iter().collect()
}

/// From each of the places `at` to each not before it, along `axis`.
fn spans(at: &[P], axis: usize) -> Vec<[f64; 2]> {
    let mut all: Vec<f64> = at.iter().map(|p| p[axis]).collect();
    all.sort_by(f64::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < NEAR);
    let from = |(k, a): (usize, &f64)| all[k..].iter().map(|b| [*a, *b]).collect::<Vec<_>>();
    all.iter().enumerate().flat_map(from).collect()
}

/// The values of a load case and where they are from.
fn told(r: &mut CaseResult, w: &Worst, heads: &[Head], corner: bool) {
    let its = || w.of.heads.iter().map(|k| &w.on.piles[*k]);
    let push: f64 = its().map(|p| p.up).sum();
    // (Where the heads push and pull there is no such place.)
    let one_way = its().all(|p| p.up * push > 0.0);
    let unlike = its().any(|p| p.up > 0.0) && its().any(|p| p.up < 0.0);
    let mean = w.force.abs() / (w.of.long * w.deep);
    r.values.extend([
        value("shear round the pile's face", "τ", w.stress, "Pa"),
        value("its mean over the section", "τ_m", mean, "Pa"),
        value("the pile pushes, pulled below 0", "P", push, "N"),
        value("moment its head hands over", "M", w.turns, "N·m"),
        value("shear per metre of the section", "q", w.per_metre, "N/m"),
        value("depth to the bars", "d", w.deep, "m"),
        value("length of the section", "u", w.of.long, "m"),
    ]);
    if one_way {
        let e = [0, 1].map(|i| its().map(|p| p.up * p.at[i]).sum::<f64>() / push - w.of.middle[i]);
        let e = e[0].hypot(e[1]);
        r.values
            .push(value("the force beside its middle", "e", e, "m"));
    }
    if w.whole {
        let v = value(
            "through the section, with the ground's pressure and what lies there",
            "V",
            w.force,
            "N",
        );
        r.values.push(v);
    }
    let names: Vec<&str> = (w.of.heads.iter())
        .map(|k| heads[*k].title.as_str())
        .collect();
    let who = match names.as_slice() {
        [one] => (*one).to_owned(),
        some if some.len() <= NAMED => {
            format!("{} piles together: {}", some.len(), some.join(", "))
        }
        many => format!(
            "{} piles together: {} and {} more",
            many.len(),
            many[..NAMED - 1].join(", "),
            many.len() + 1 - NAMED
        ),
    };
    let ends: Vec<&str> = w.of.ends.iter().map(|s| WAYS[*s]).collect();
    let out = if w.of.out > 0.0 {
        ", half the pad's height out"
    } else {
        ""
    };
    r.notes.push(if ends.is_empty() {
        format!("largest all round {who}{out}")
    } else {
        let whose = if corner { "beams' free" } else { "pad's" };
        format!(
            "largest in a section that ends at the {whose} edges ({}), round {who}{out}",
            ends.join(" and ")
        )
    });
    if unlike {
        r.notes.push(UNLIKE.into());
    }
}
