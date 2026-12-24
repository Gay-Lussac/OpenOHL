// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Which of the ways the ground can lie under tied footings is the worst for
//! a structure. Settlement, tilt, shift and the ground under the beams can
//! each be soft or stiff under every footing, and the beams cracked or not:
//! 2 · 2¹⁶ combinations. The worst are searched load case by load case and
//! handed back to be solved in full.
//!
//! 1. **All in proportion**, the structure with its own stiffness at its feet
//!    and the ground under a footing as it gave when the structure was solved
//!    in full with all of it soft, or all of it stiff ([`Case::solved`]): what
//!    had gaped, slid or been pulled there is softer here too.
//! 2. **From there with the frame as it is** (`climbed`), only the
//!    structure in proportion: from a combination a force is worst in to those
//!    one or two changes beside it, as far as that brings more.
//! 3. **The fewest** in which every force comes within [`NEAR`] of the worst
//!    found.
//!
//! **What is looked for:** on every foot the pull, the push, the level force
//! and upright with level together; of every footing the same and its moment
//! at the underside; of the beams, which are alike, the largest axial force,
//! shear, twist and moments; in every member its pull and its push. What is
//! left is measured in `search/full.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use nalgebra::{Cholesky, SMatrix, SVector};
use ohl_foundation_model::loads::FootLoad;

use crate::frame::InBeams;
use crate::giving::{Movement, State};
use crate::tied::{Ties, all_corners, number, numbered};
use crate::uphill::Push;

#[cfg(test)]
mod full;

/// The combinations looked through per load case.
pub const COMBINATIONS: usize = 1 << 17;

/// How far a force may stay below its worst in all combinations, over the
/// largest of its kind in the load case, a member's over its resistance.
pub const NEAR: f64 = 0.02;

type M6 = SMatrix<f64, 6, 6>;
type V6 = SVector<f64, 6>;
type K = SMatrix<f64, 24, 24>;
type V = SVector<f64, 24>;

/// What a structure does when its feet are moved one by one, in proportion.
#[derive(Debug, Clone, Copy)]
pub struct Structure<'a> {
    /// Per foot moved, six each (by 1 m along x, y, z, by 1 rad about them),
    /// what every foot then puts on the ground, N and N·m.
    pub loads: &'a [Vec<[f64; 6]>],
    /// Per foot moved as `loads` the axial force in every member, N.
    pub axial: &'a [Vec<f64>],
}

/// A member in a load case.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Member {
    /// Its axial force on feet that do not move, N (pulled: above 0).
    pub force: f64,
    /// What it resists pulled and pressed, N; 0: not known, not looked at.
    pub resists: [f64; 2],
}

/// The structure solved in full on a frame with all of its ground at one end.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved {
    /// That end.
    pub state: State,
    /// The loads on the feet.
    pub loads: Vec<FootLoad>,
    /// How the feet moved.
    pub feet: Vec<Movement>,
}

/// A combination to solve a load case in, in full.
#[derive(Debug, Clone, PartialEq)]
pub struct Worst {
    /// It.
    pub state: State,
    /// About what is on the feet then; none: nothing found that holds.
    pub loads: Option<Vec<FootLoad>>,
    /// So many more of the load case without anything found, not to be solved.
    pub others: usize,
}

/// A load case.
#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    /// The loads on feet that do not move.
    pub fixed: Vec<FootLoad>,
    /// How the feet have moved already, whatever the loads.
    pub slip: Vec<Movement>,
    /// Loads under which that was measured, where what the ground gave under
    /// them is taken off it.
    pub less: Option<Vec<FootLoad>>,
    /// The members, in the order of [`Structure::axial`]; empty: none looked at.
    pub members: Vec<Member>,
    /// The ends it has been solved in.
    pub solved: Vec<Solved>,
}

/// Numbers of the forces on a foot and of those a footing hands to the ground.
const ON_FOOT: usize = 7;
const ON_GROUND: usize = 8;
/// … and of those in the beams.
const IN_BEAMS: usize = 9;
const FORCES: usize = 4 * (ON_FOOT + ON_GROUND) + IN_BEAMS;

/// The largest of every kind of force in a load case.
#[derive(Clone)]
struct Sizes {
    /// Upright and level on a foot; down, level and turning under a footing.
    foot: [f64; 2],
    ground: [f64; 3],
    /// Axial, shear, twist, moment upright and level.
    beams: [f64; 5],
}

/// The structure on the frame, ready for its load cases.
pub(crate) struct Search<'t, 'a> {
    ties: &'t Ties<'a>,
    pushes: &'t [Option<Push>],
    structure: Structure<'t>,
    /// Which of the feet's 24 movements the structure answers.
    held: Vec<usize>,
    /// What the structure resists at the feet with, foot by foot.
    stiff: K,
    /// How the feet move per movement of the corners.
    feet: K,
    /// Per state of the beams and the ground under them their stiffness with
    /// the structure's, and their forces.
    kinds: Vec<(K, InBeams)>,
    /// The side of a pad, m.
    side: f64,
}

/// The loads on the feet, foot by foot; what the footings hand to the ground,
/// by corner (level, down, about x, y and the upright); per beam its axial
/// force, the shear at both ends, the twist, the upright moment at both ends
/// and the level one at both.
type Forces = (V, V, [[f64; 8]; 4]);

/// A load case in proportion, its beams uncracked or cracked.
#[derive(Clone)]
struct Line {
    /// Per corner what its ground resists with, stiff and soft.
    springs: [[[f64; 6]; 2]; 4],
    /// The loads on the feet were they held where they have slipped to.
    held: V,
    /// The same with the ground's push, at the corners.
    corners: V,
    /// What the corners hand to the ground with the beams' weight alone.
    alone: V,
}

fn flat(loads: &[FootLoad]) -> V {
    V::from_fn(|i, _| {
        let l = &loads[i / 6];
        if i % 6 < 3 {
            l.force[i % 6]
        } else {
            l.moment[i % 6 - 3]
        }
    })
}

fn loads(all: &V) -> Vec<FootLoad> {
    (0..4)
        .map(|k| FootLoad {
            force: std::array::from_fn(|i| all[6 * k + i]),
            moment: std::array::from_fn(|i| all[6 * k + 3 + i]),
        })
        .collect()
}

fn moves(all: &[Movement]) -> V {
    V::from_fn(|i, _| all[i / 6][i % 6])
}

/// What the footing `s` at every corner hands to the ground: level, down, about
/// x, y and the upright.
fn on_ground(s: &crate::frame::Solved) -> V {
    all_corners(s, |c| {
        let ([x, y], [a, b, z]) = (c.load.force, c.load.moment);
        [x, y, c.load.down, a, b, z]
    })
}

/// So many combinations without a result are solved in full at the most: each
/// that has none there either makes its load case fail.
const NONE: usize = 4;

/// So many steps [`Search::climbed`] goes at the most.
const CLIMBS: usize = 30;

/// Of `near` the one each of `forces` (which, how much it is) is the largest
/// in, where it is worth a step.
fn better<'n>(
    forces: &[(usize, f64)],
    near: impl Iterator<Item = &'n (usize, Vec<f64>)>,
) -> Vec<usize> {
    let mut most: Vec<Option<(f64, usize)>> = vec![None; forces.len()];
    for (m, of) in near {
        for (b, (i, v)) in most.iter_mut().zip(forces) {
            let more = of[*i] - v;
            if more > b.map_or(NEAR / 2.0, |b| b.0) {
                *b = Some((more, *m));
            }
        }
    }
    most.into_iter().flatten().map(|b| b.1).collect()
}

/// A combination with the frame as it is.
#[derive(Clone)]
struct Full {
    /// The forces looked at, as [`Search::over`] has them.
    over: Vec<f64>,
    /// What the ground resisted with, corner by corner.
    springs: V,
    loads: Vec<FootLoad>,
}

/// Which of the things that give under a footing goes with each of its
/// movements: 0 settlement, 1 tilt, 2 shift.
const GIVES: [usize; 6] = [2, 2, 0, 1, 1, 2];

/// Softer than this of what the ground resists with in proportion nothing of
/// it counts as.
const LEAST: f64 = 1e-4;

/// A load case ready to be searched.
#[derive(Clone)]
struct Ready<'c> {
    case: &'c Case,
    lines: Vec<Line>,
    sizes: Sizes,
    /// The ends it is solved in; none: without a result.
    solved: BTreeMap<usize, Option<Full>>,
}

impl<'t, 'a> Search<'t, 'a> {
    pub fn new(
        ties: &'t Ties<'a>,
        pushes: &'t [Option<Push>],
        structure: Structure<'t>,
    ) -> Result<Self, String> {
        if structure.loads.len() != 24 || structure.loads.iter().any(|l| l.len() != 4) {
            return Err("the structure's stiffness is not that of four feet".into());
        }
        let on = K::from_fn(|i, j| 0.0 - structure.loads[j][i / 6][i % 6]);
        // (Two solves say each of them: the mean.)
        let stiff = (on + on.transpose()) * 0.5;
        let held = (0..24).filter(|i| stiff[(*i, *i)] > 0.0).collect();
        let feet = ties.feet_per_corner();
        let own = feet.transpose() * stiff * feet;
        let kinds = (ties.beams()?.into_iter())
            .map(|(k, forces)| (k + own, forces))
            .collect();
        Ok(Self {
            ties,
            pushes,
            structure,
            held,
            stiff,
            feet,
            kinds,
            side: ties.side(),
        })
    }

    fn pushed(&self, loads: &[FootLoad]) -> Vec<FootLoad> {
        (loads.iter().zip(self.pushes))
            .map(|(l, p)| p.as_ref().map_or(*l, |p| p.with(l, 1.0)))
            .collect()
    }

    /// The loads what the ground gave under is taken off.
    fn gone(&self, case: &Case) -> V {
        (case.less.as_ref()).map_or_else(V::zeros, |l| flat(&self.pushed(l)))
    }

    /// `case` in proportion.
    fn line(&self, case: &Case, cracked: bool) -> Line {
        let whole: [[[f64; 6]; 2]; 4] = std::array::from_fn(|c| self.ties.springs(c));
        let mut springs = [[[None; 6]; 2]; 4];
        let slip = moves(&case.slip);
        let (mut held, mut alone, mut n) = (V::zeros(), V::zeros(), 0.0);
        for s in case.solved.iter().filter(|s| s.state.cracked == cracked) {
            let Ok(([now, before], _)) = self.ties.solved(&s.state, &self.pushed(&s.loads)) else {
                continue;
            };
            let before_it = on_ground(&before);
            let (of, went) = (
                on_ground(&now) - before_it,
                all_corners(&now, |c| c.movement) - all_corners(&before, |c| c.movement),
            );
            let ends = self.ties.ends(&s.state);
            for (c, springs) in springs.iter_mut().enumerate() {
                for i in 0..6 {
                    let v = of[6 * c + i] / went[6 * c + i];
                    // (A direction that hardly moved says nothing.)
                    if !v.is_finite() || went[6 * c + i].abs() <= 1e-9 {
                        continue;
                    }
                    // (Never stiffer than nothing gaping.)
                    let soft = ends[GIVES[i]][c];
                    let most = whole[c][usize::from(soft)][i];
                    let v = v.clamp(LEAST * most, most);
                    // Of several solves the soft end is the softest it was,
                    // the stiff one the stiffest.
                    let k = &mut springs[usize::from(soft)][i];
                    *k = Some(k.map_or(v, |k: f64| if soft { k.min(v) } else { k.max(v) }));
                }
            }
            // (What the structure does besides answering in proportion is in
            // it so.)
            held += flat(&s.loads) + self.stiff * moves(&s.feet);
            alone += before_it;
            n += 1.0;
        }
        let springs = std::array::from_fn(|c| {
            std::array::from_fn(|e| {
                std::array::from_fn(|i| springs[c][e][i].unwrap_or(whole[c][e][i]))
            })
        });
        if n == 0.0 {
            held = flat(&case.fixed);
        } else {
            (held, alone) = (held / n, alone / n);
        }
        held -= self.stiff * slip;
        let corners = self.feet.transpose() * (flat(&self.pushed(&loads(&held))) - self.gone(case));
        Line {
            springs,
            held,
            corners,
            alone,
        }
    }

    /// The forces looked at over the largest of their kind (`sizes`), a
    /// member's over its resistance, into `out`: from those on the feet, under
    /// the footings and in the beams, the feet moved by `moved`.
    fn over(
        &self,
        case: &Case,
        (on, under, ends): &Forces,
        moved: &V,
        sizes: &Sizes,
        out: &mut [f64],
    ) {
        let mut at = 0;
        let mut put = |v: f64| {
            out[at] = v;
            at += 1;
        };
        for k in 0..4 {
            let [x, y, up] = [0, 1, 2].map(|i| on[6 * k + i]);
            let (up, level) = (up / sizes.foot[0], x.hypot(y) / sizes.foot[1]);
            put(up);
            put(-up);
            put(level);
            for t in [0.5, 2.0] {
                put((up + t * level) / (1.0 + t));
                put((t * level - up) / (1.0 + t));
            }
        }
        for c in 0..4 {
            let v = |i: usize| under[6 * c + i];
            let (down, level) = (v(2), v(0).hypot(v(1)));
            let edge = 6.0 * v(3).hypot(v(4)) / self.side;
            let [d, h, m] = sizes.ground;
            put(down / d);
            put(-down / d);
            put(level / h);
            put(edge / m);
            put((2.0 * level - down) / d);
            put((0.5 * edge - down) / d);
            put((down + edge) / d);
            put((down + 3.0 * level) / d);
        }
        let mut most = [0.0_f64; IN_BEAMS];
        for [axial, one, other, twist, first, last, near, far] in *ends {
            let of = |v: f64, k: usize| v / sizes.beams[k];
            for (n, v) in [
                of(axial, 0),
                of(-axial, 0),
                of(one.abs().max(other.abs()), 1),
                of(twist.abs(), 2),
                of(first.max(last), 3),
                of((-first).max(-last), 3),
                of(near.abs().max(far.abs()), 4),
                (of(first.abs().max(last.abs()), 3) + of(axial, 0)) / 2.0,
                (of(first.abs().max(last.abs()), 3) - of(axial, 0)) / 2.0,
            ]
            .into_iter()
            .enumerate()
            {
                most[n] = most[n].max(v);
            }
        }
        most.into_iter().for_each(&mut put);
        if case.members.is_empty() {
            return;
        }
        // The members: their pull, then their push.
        let (pulls, pushes) = out[FORCES..].split_at_mut(case.members.len());
        for (p, m) in pulls.iter_mut().zip(&case.members) {
            *p = m.force;
        }
        for &i in &self.held {
            let by = moved[i] + case.slip[i / 6][i % 6];
            for (p, a) in pulls.iter_mut().zip(&self.structure.axial[i]) {
                *p += by * a;
            }
        }
        for ((p, q), m) in pulls.iter_mut().zip(pushes).zip(&case.members) {
            let over = |r: f64| if r > 0.0 { 1.0 / r } else { 0.0 };
            let v = *p;
            (*p, *q) = (v * over(m.resists[0]), -v * over(m.resists[1]));
        }
    }

    /// The forces with the corners moved by `u` against `springs`, and how the
    /// feet move.
    fn raw(&self, line: &Line, (beams, springs): (&InBeams, &V), u: &V) -> (Forces, V) {
        let moved = self.feet * u;
        let mut on = line.held;
        for &j in &self.held {
            on -= self.stiff.column(j) * moved[j];
        }
        let ends = beams * u;
        let ends = std::array::from_fn(|b| std::array::from_fn(|i| ends[8 * b + i]));
        ((on, line.alone + springs.component_mul(u), ends), moved)
    }

    fn springs(line: &Line, n: usize) -> V {
        let (ends, _) = numbered(n);
        V::from_fn(|i, _| line.springs[i / 6][usize::from(ends[GIVES[i % 6]][i / 6])][i % 6])
    }

    fn kind(&self, n: usize) -> &(K, InBeams) {
        &self.kinds[(n >> 12).min(self.kinds.len() - 1)]
    }

    /// The corners' movements in the combination `n`.
    fn moved(&self, line: &Line, n: usize) -> Option<V> {
        let k = self.kind(n).0 + K::from_diagonal(&Self::springs(line, n));
        Some(Cholesky::new(k)?.solve(&line.corners))
    }

    /// The largest of every kind with all the ground of a footing at one end.
    fn sizes(&self, lines: &[Line]) -> Sizes {
        let mut s = Sizes {
            foot: [1.0; 2],
            ground: [1.0; 3],
            beams: [1.0; 5],
        };
        for (cracked, line) in lines.iter().enumerate() {
            for soft in 0..16 {
                let n = (cracked << 16) | (soft * 0x1111);
                let Some(u) = self.moved(line, n) else {
                    continue;
                };
                let springs = Self::springs(line, n);
                let ((on, under, ends), _) = self.raw(line, (&self.kind(n).1, &springs), &u);
                for k in 0..4 {
                    let of = |v: &V, i: usize| v[6 * k + i];
                    let more = |to: &mut f64, v: f64| *to = to.max(v.abs());
                    more(&mut s.foot[0], of(&on, 2));
                    more(&mut s.foot[1], of(&on, 0).hypot(of(&on, 1)));
                    more(&mut s.ground[0], of(&under, 2));
                    more(&mut s.ground[1], of(&under, 0).hypot(of(&under, 1)));
                    more(
                        &mut s.ground[2],
                        6.0 * of(&under, 3).hypot(of(&under, 4)) / self.side,
                    );
                    for (i, v) in ends[k].iter().enumerate() {
                        more(&mut s.beams[[0, 1, 1, 2, 3, 3, 4, 4][i]], *v);
                    }
                }
            }
        }
        // (A kind that hardly occurs is measured against what does: a level
        // force against a twentieth of the upright one.)
        s.foot[1] = s.foot[1].max(0.05 * s.foot[0]);
        s.ground[1] = s.ground[1].max(0.05 * s.ground[0]);
        s.ground[2] = s.ground[2].max(0.05 * s.ground[0]);
        let least = 1e-3 * s.foot[0];
        for b in &mut s.beams {
            *b = b.max(least);
        }
        s
    }

    /// The forces in a case solved in full, and what its ground resisted with.
    fn solved(&self, case: &Case, s: &Solved, sizes: &Sizes) -> Option<Full> {
        let ([now, before], _) = self.ties.solved(&s.state, &self.pushed(&s.loads)).ok()?;
        let ends = std::array::from_fn(|b| {
            let f = &now.beams[b];
            let (a, z) = (&f.stations[0], &f.stations[f.stations.len() - 1]);
            [
                f.axial, a.shear, z.shear, f.twist, a.moment, z.moment, a.level, z.level,
            ]
        });
        let mut out = vec![0.0; FORCES + 2 * case.members.len()];
        let all = (flat(&s.loads), on_ground(&now), ends);
        // (Slipped feet: `over` puts the slip on again.)
        let moved = moves(&s.feet) - moves(&case.slip);
        self.over(case, &all, &moved, sizes, &mut out);
        let of = on_ground(&now) - on_ground(&before);
        let went = all_corners(&now, |c| c.movement) - all_corners(&before, |c| c.movement);
        let ends = self.ties.ends(&s.state);
        let springs = V::from_fn(|i, _| {
            let whole = self.ties.springs(i / 6)[usize::from(ends[GIVES[i % 6]][i / 6])][i % 6];
            let v = of[i] / went[i];
            if v.is_finite() && went[i].abs() > 1e-9 {
                v.clamp(LEAST * whole, whole)
            } else {
                whole
            }
        });
        Some(Full {
            over: out,
            springs,
            loads: s.loads.clone(),
        })
    }

    /// The combination `n` with the structure in proportion and the frame as it
    /// is: gaping, pulled and sliding.
    fn full(&self, case: &Case, lines: &[Line], sizes: &Sizes, n: usize) -> Option<Full> {
        let (ends, cracked) = numbered(n);
        let state = self.ties.state(&ends, cracked);
        let loads = self.agreed(case, &lines[n >> 16], &state, None)?;
        let feet = self.ties.rests(&state, &self.pushed(&loads)).ok()?.feet;
        self.solved(case, &Solved { state, loads, feet }, sizes)
    }

    /// From `from`, the combinations every force is worst in by proportion, to
    /// those it is worst in with the frame as it is: one thing after the other
    /// changed under one footing, two where one brings nothing, as far as that
    /// brings more.
    fn climbed(&self, x: &Ready, from: &[usize]) -> BTreeMap<usize, Option<Full>> {
        let (case, lines, sizes) = (x.case, &x.lines[..], &x.sizes);
        let mut all = x.solved.clone();
        let mut next = from.to_vec();
        let forces = FORCES + 2 * case.members.len();
        let bits = 16 + lines.len() - 1;
        // Per combination a force has been worst in what comes near it, by one
        // change; and those looked at with two.
        let mut one: BTreeMap<usize, Vec<(usize, Vec<f64>)>> = BTreeMap::new();
        let mut two = BTreeSet::new();
        for _ in 0..CLIMBS {
            next.sort_unstable();
            next.dedup();
            for n in std::mem::take(&mut next) {
                (all.entry(n)).or_insert_with(|| self.full(case, lines, sizes, n));
            }
            // Per combination the forces that are worst in it.
            let mut worst: BTreeMap<usize, Vec<(usize, f64)>> = BTreeMap::new();
            for i in 0..forces {
                let most = (all.iter())
                    .filter_map(|(n, f)| Some((f.as_ref()?.over[i], *n)))
                    .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
                if let Some((v, n)) = most {
                    worst.entry(n).or_default().push((i, v));
                }
            }
            for (n, forces) in &worst {
                let Some(Some(at)) = all.get(n) else { continue };
                let near = one.entry(*n).or_insert_with(|| {
                    (0..bits)
                        .filter_map(|a| self.beside(case, lines, sizes, (*n, at), n ^ (1 << a)))
                        .collect()
                });
                next.extend(better(
                    forces,
                    near.iter().filter(|m| !all.contains_key(&m.0)),
                ));
            }
            if !next.is_empty() {
                continue;
            }
            for (n, forces) in &worst {
                let Some(Some(at)) = all.get(n).filter(|_| two.insert(*n)) else {
                    continue;
                };
                let near: Vec<_> = (0..bits)
                    .flat_map(|a| (0..a).map(move |b| n ^ (1 << a) ^ (1 << b)))
                    .filter(|m| !all.contains_key(m))
                    .filter_map(|m| self.beside(case, lines, sizes, (*n, at), m))
                    .collect();
                next.extend(better(forces, near.iter()));
            }
            if next.is_empty() {
                break;
            }
        }
        all
    }

    /// The combination `m`, a few changes beside `n`, by what the ground
    /// resisted with there where it is the same.
    fn beside(
        &self,
        case: &Case,
        lines: &[Line],
        sizes: &Sizes,
        (n, at): (usize, &Full),
        m: usize,
    ) -> Option<(usize, Vec<f64>)> {
        let line = &lines[m >> 16];
        let other = Self::springs(line, m);
        let ((is, _), (was, _)) = (numbered(m), numbered(n));
        let springs = V::from_fn(|i, _| {
            let (of, c) = (GIVES[i % 6], i / 6);
            if is[of][c] == was[of][c] {
                at.springs[i]
            } else {
                other[i]
            }
        });
        let (k, beams) = self.kind(m);
        let u = Cholesky::new(k + K::from_diagonal(&springs))?.solve(&line.corners);
        let (f, moved) = self.raw(line, (beams, &springs), &u);
        let mut out = vec![0.0; FORCES + 2 * case.members.len()];
        self.over(case, &f, &moved, sizes, &mut out);
        Some((m, out))
    }

    /// Per load case the combinations not solved yet that a force is worst in
    /// by proportion; of the feet, the footings and the beams for each state of
    /// the beams and the ground under them by itself, as what gapes and slides
    /// can make another of them the worst.
    fn swept(&self, all: &[Ready]) -> Vec<Vec<usize>> {
        let of_each: Vec<Mutex<Vec<u32>>> = all.iter().map(|_| Mutex::default()).collect();
        let best: Vec<Mutex<Vec<(f64, u32)>>> = (all.iter())
            .map(|x| {
                Mutex::new(vec![
                    (f64::NEG_INFINITY, 0);
                    FORCES + 2 * x.case.members.len()
                ])
            })
            .collect();
        let next = AtomicUsize::new(0);
        let work = || {
            loop {
                let job = next.fetch_add(1, Ordering::Relaxed);
                let (k, kind) = (job / self.kinds.len(), job % self.kinds.len());
                let Some(x) = all.get(k) else { return };
                let line = &x.lines[kind / 16];
                let mut own = vec![(f64::NEG_INFINITY, 0_u32); FORCES + 2 * x.case.members.len()];
                let mut now = vec![0.0; own.len()];
                let (stiff, beams) = &self.kinds[kind];
                every(stiff, &line.springs, &line.corners, &mut |flags, u| {
                    let n = (kind << 12) | flags;
                    if x.solved.contains_key(&n) {
                        return;
                    }
                    let springs = Self::springs(line, n);
                    let (all, moved) = self.raw(line, (beams, &springs), u);
                    self.over(x.case, &all, &moved, &x.sizes, &mut now);
                    #[allow(clippy::cast_possible_truncation)]
                    for (b, v) in own.iter_mut().zip(&now) {
                        if *v > b.0 {
                            *b = (*v, n as u32);
                        }
                    }
                });
                (of_each[k].lock().unwrap_or_else(|e| e.into_inner()))
                    .extend(own[..FORCES].iter().map(|o| o.1));
                let mut best = best[k].lock().unwrap_or_else(|e| e.into_inner());
                for (b, o) in best.iter_mut().zip(own) {
                    // (The first of equal ones, whoever comes first.)
                    if o.0 > b.0 || (o.0 == b.0 && o.1 < b.1) {
                        *b = o;
                    }
                }
            }
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|s| {
            for _ in 0..threads.min(all.len() * self.kinds.len()) {
                s.spawn(work);
            }
        });
        (best.into_iter().zip(of_each))
            .map(|(b, more)| {
                let best = b.into_inner().unwrap_or_else(|e| e.into_inner());
                let more = more.into_inner().unwrap_or_else(|e| e.into_inner());
                (best.iter().map(|b| b.1).chain(more))
                    .map(|n| n as usize)
                    .collect()
            })
            .collect()
    }

    /// Per load case the combinations to solve in full beside those it is
    /// solved in.
    pub fn worst(&self, cases: &[Case]) -> Vec<Vec<Worst>> {
        let number = |s: &State| number(&self.ties.ends(s), s.cracked);
        let cracks = self.kinds.len() / 16;
        let all: Vec<Ready> = in_parallel(cases, |case| {
            let lines: Vec<Line> = (0..cracks).map(|c| self.line(case, c == 1)).collect();
            let sizes = self.sizes(&lines);
            let solved = (case.solved.iter())
                .map(|s| (number(&s.state), self.solved(case, s, &sizes)))
                .collect();
            Ready {
                case,
                lines,
                sizes,
                solved,
            }
        });
        let best = self.swept(&all);
        let with: Vec<_> = all.iter().zip(best).collect();
        in_parallel(&with, |(x, best)| {
            let found = self.climbed(x, best);
            let known: Vec<usize> = x.solved.keys().copied().collect();
            let none = found.values().filter(|f| f.is_none()).count();
            (fewest(&found, &known).into_iter())
                .map(|n| {
                    let (ends, cracked) = numbered(n);
                    Worst {
                        state: self.ties.state(&ends, cracked),
                        loads: found[&n].as_ref().map(|f| f.loads.clone()),
                        others: none.saturating_sub(NONE),
                    }
                })
                .collect()
        })
    }

    /// The loads on the feet once structure and frame agree in `state`, the
    /// structure in proportion, the frame as it is, and `alone` on feet that do
    /// not move, in place of the case's own loads. None: not found.
    pub fn settled(&self, case: &Case, state: &State, alone: &[FootLoad]) -> Option<Vec<FootLoad>> {
        self.agreed(case, &self.line(case, state.cracked), state, Some(alone))
    }

    /// The same, `line` the case in proportion; no `alone`: its own loads.
    fn agreed(
        &self,
        case: &Case,
        line: &Line,
        state: &State,
        alone: Option<&[FootLoad]>,
    ) -> Option<Vec<FootLoad>> {
        let n = number(&self.ties.ends(state), state.cracked);
        let slip = moves(&case.slip);
        let held = alone.map_or(line.held, |a| flat(a) - self.stiff * slip);
        let k = self.kind(n).0 + K::from_diagonal(&Self::springs(line, n));
        let k = Cholesky::new(k)?;
        // What a load too much on the feet leads to: (1 + S G)⁻¹ of it.
        let less = |over: &V| -> V {
            over - self.stiff * (self.feet * k.solve(&(self.feet.transpose() * over)))
        };
        // (Only where the structure holds its feet does it load them.)
        let size = held.norm().max(1.0);
        let gave = match &case.less {
            Some(l) => moves(&self.ties.rests(state, &self.pushed(l)).ok()?.feet),
            None => V::zeros(),
        };
        let mut on = {
            let pushed = flat(&self.pushed(&loads(&held))) - self.gone(case);
            let u = k.solve(&(self.feet.transpose() * pushed));
            held - self.stiff * (self.feet * u)
        };
        let mut last = f64::INFINITY;
        let mut share = 1.0;
        for _ in 0..ROUNDS {
            let rests = self.ties.rests(state, &self.pushed(&loads(&on))).ok()?;
            let over = held - self.stiff * (moves(&rests.feet) - gave) - on;
            let left = less(&over);
            let size_left = left.norm();
            if size_left <= AGREE * size {
                return Some(loads(&(on + left)));
            }
            // (One that goes to and fro takes smaller steps.)
            share = if size_left > 0.7 * last {
                f64::max(0.5 * share, 0.05)
            } else {
                f64::min(1.5 * share, 1.0)
            };
            last = size_left;
            on += left * share;
        }
        None
    }
}

/// What `f` makes of each of `all`, in their order, on the cores there are.
pub fn in_parallel<'t, T: Sync, R: Send>(all: &'t [T], f: impl Fn(&'t T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Vec<Mutex<Option<R>>> = all.iter().map(|_| Mutex::new(None)).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads.min(all.len()) {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(at) = all.get(k) else { return };
                    let made = f(at);
                    *done[k].lock().unwrap_or_else(|e| e.into_inner()) = Some(made);
                }
            });
        }
    });
    (done.into_iter())
        .filter_map(|d| d.into_inner().unwrap_or_else(|e| e.into_inner()))
        .collect()
}

/// The rounds of [`Search::settled`], and what is left when it ends.
const ROUNDS: usize = 60;
const AGREE: f64 = 1e-4;

/// The fewest of `all`, one after the other that brings most forces near their
/// worst, until all are, `known` ones being there; and a few without a result.
fn fewest(all: &BTreeMap<usize, Option<Full>>, known: &[usize]) -> Vec<usize> {
    let forces = all.values().flatten().next().map_or(0, |f| f.over.len());
    let mut best = vec![f64::NEG_INFINITY; forces];
    let mut there = best.clone();
    let take = |to: &mut Vec<f64>, of: &[f64]| {
        for (t, v) in to.iter_mut().zip(of) {
            *t = t.max(*v);
        }
    };
    for (n, f) in all {
        let Some(f) = f else { continue };
        take(&mut best, &f.over);
        if known.contains(n) {
            take(&mut there, &f.over);
        }
    }
    let far = |t: f64, b: f64| b - t > NEAR;
    let mut out = Vec::new();
    loop {
        let open: Vec<usize> = (0..forces).filter(|i| far(there[*i], best[*i])).collect();
        let most = (all.iter())
            .filter_map(|(n, f)| {
                let of = &f.as_ref()?.over;
                let brings = open.iter().filter(|i| !far(of[**i], best[**i])).count();
                Some((brings, std::cmp::Reverse(*n)))
            })
            .max();
        let Some((1.., std::cmp::Reverse(n))) = most else {
            break;
        };
        if let Some(Some(f)) = all.get(&n) {
            take(&mut there, &f.over);
        }
        out.push(n);
    }
    out.extend(
        (all.iter())
            .filter(|(_, f)| f.is_none())
            .map(|f| *f.0)
            .take(NONE),
    );
    out
}

/// Every one of the 2¹² ways the ground under the four corners can be with
/// one state of the beams: the corners' movements under `load`. A corner is
/// taken out after the other, so that what the combinations share is done once.
fn every(stiff: &K, springs: &[[[f64; 6]; 2]; 4], load: &V, f: &mut impl FnMut(usize, &V)) {
    let k: [[M6; 4]; 4] = std::array::from_fn(|i| {
        std::array::from_fn(|j| stiff.fixed_view::<6, 6>(6 * i, 6 * j).into_owned())
    });
    let load: [V6; 4] = std::array::from_fn(|i| load.fixed_rows::<6>(6 * i).into_owned());
    let mut u = V::zeros();
    corner(
        0,
        0,
        (&k, &load),
        springs,
        &mut Vec::with_capacity(4),
        &mut u,
        f,
    );
}

/// What taking out a corner leaves: its own part, and per later corner what
/// that takes off it.
type Out = (V6, [M6; 4]);

fn corner(
    c: usize,
    flags: usize,
    (k, load): (&[[M6; 4]; 4], &[V6; 4]),
    springs: &[[[f64; 6]; 2]; 4],
    out: &mut Vec<Out>,
    u: &mut V,
    f: &mut impl FnMut(usize, &V),
) {
    for ends in 0..8_usize {
        let soft = |i: usize| springs[c][(ends >> i) & 1];
        let mut own = k[c][c];
        for i in 0..6 {
            own[(i, i)] += soft(GIVES[i])[i];
        }
        let Some(own) = Cholesky::new(own) else {
            continue;
        };
        let flags = flags | (0..3).fold(0, |n, i| n | (((ends >> i) & 1) << (4 * i + c)));
        let mine = own.solve(&load[c]);
        if c == 3 {
            u.fixed_rows_mut::<6>(18).copy_from(&mine);
            for (b, (mine, takes)) in out.iter().enumerate().rev() {
                let mut v = *mine;
                for (j, t) in takes.iter().enumerate().skip(b + 1) {
                    v -= t * u.fixed_rows::<6>(6 * j);
                }
                u.fixed_rows_mut::<6>(6 * b).copy_from(&v);
            }
            f(flags, u);
            continue;
        }
        let mut takes = [M6::zeros(); 4];
        for j in c + 1..4 {
            takes[j] = own.solve(&k[c][j]);
        }
        let (mut left, mut less) = (*k, *load);
        for i in c + 1..4 {
            for j in c + 1..4 {
                left[i][j] -= k[i][c] * takes[j];
            }
            less[i] -= k[i][c] * mine;
        }
        out.push((mine, takes));
        corner(c + 1, flags, (&left, &less), springs, out, u, f);
        out.pop();
    }
}
