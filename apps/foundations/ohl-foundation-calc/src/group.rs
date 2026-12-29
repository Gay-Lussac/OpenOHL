// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A stiff pad on piles and on the ground under it, in equilibrium: each
//! pile a spring along its own axis, the ground a bed that presses and
//! cannot pull. Pad and piles move together, so each takes its share by its
//! stiffness; their resistances are never added.
//!
//! What the piles cannot take along their axes (a horizontal force on
//! upright piles, a twist) is given back as left over: nothing holds it,
//! unless the piles bend ([`Pile::across`], filled by `bending`). Raked
//! piles push the pad sideways too, and how much of that the friction under
//! it holds is not known: the two ends ([`Base`]) are each solved.

use nalgebra::{SMatrix, SVector};

use crate::beam::{Head, HeadStiffness};
use crate::result::OnHead;
use crate::springs::{NOT_SETTLED, moments, pressed};

/// Shift right and ahead, settlement, rotations about x, y and the upright.
type V = SVector<f64, 6>;
type K = SMatrix<f64, 6, 6>;

/// Rounds of finding which part of the pad presses and which piles pull.
const ROUNDS: usize = 200;
/// Halvings on the way to the next state.
const HALVINGS: usize = 60;
/// The unbalance left, over the load.
const NEAR: f64 = 1e-6;
/// What counts as held, over the load.
const HELD: f64 = 1e-4;
/// Springs that hold nothing worth the name, over the stiffness of all
/// piles: sideways and in twist, where the piles may not hold at all (what
/// lands on them is left over), and the others only so that the arithmetic
/// always has an answer (what lands on them is not held).
const WEAK: [f64; 6] = [1e-8, 1e-8, 1e-14, 1e-14, 1e-14, 1e-8];

/// Springs nothing slides against, over the stiffness of all piles.
const HOLDS: f64 = 1e4;

/// How the ground under the pad holds it sideways.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// Not at all: the piles take what they can along their axes.
    Slides,
    /// It does not move: what the piles do not hold by going down is left to
    /// the base.
    Holds,
}

/// A pile as a spring along its axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pile {
    /// Its head from the pad's middle, right of the line and along it, m.
    pub head: [f64; 2],
    /// The way it goes: right, ahead, down; a unit vector.
    pub axis: [f64; 3],
    /// Its stiffness pulled and pushed, N/m.
    pub stiffness: [f64; 2],
    /// What its head holds across the axis, the same all round; none:
    /// nothing.
    pub across: Option<HeadStiffness>,
}

impl Pile {
    /// The movement of its head along its axis per movement of the pad.
    fn along(&self) -> V {
        let ([x, y], [a, b, c]) = (self.head, self.axis);
        V::from([a, b, c, -c * y, c * x, b * x - a * y])
    }

    /// Per one of two ways square to its axis: the shift of its head that
    /// way and the lean (the head tipping that way) per movement of the pad.
    fn ways(&self) -> [[V; 2]; 2] {
        let ([x, y], a) = (self.head, self.axis);
        let level = a[0].hypot(a[2]);
        let first = [a[2] / level, 0.0, -a[0] / level];
        let second = [
            a[1] * first[2] - a[2] * first[1],
            a[2] * first[0] - a[0] * first[2],
            a[0] * first[1] - a[1] * first[0],
        ];
        [first, second].map(|e| {
            [
                V::from([e[0], e[1], e[2], -e[2] * y, e[2] * x, e[1] * x - e[0] * y]),
                V::from([
                    0.0,
                    0.0,
                    0.0,
                    e[2] * a[1] - e[1] * a[2],
                    e[0] * a[2] - e[2] * a[0],
                    e[0] * a[1] - e[1] * a[0],
                ]),
            ]
        })
    }

    /// Shift and lean of its head in the two ways square to its axis when
    /// the pad has moved (right, ahead, down, turned about x, y and the
    /// upright).
    pub fn moved(&self, pad: &[f64; 6]) -> [[f64; 2]; 2] {
        let q = V::from(*pad);
        self.ways().map(|w| w.map(|g| g.dot(&q)))
    }

    /// What its head does to the pad with `push` along its axis and `heads`
    /// across it, in the two ways of [`Self::moved`].
    pub fn on_pad(&self, push: f64, heads: Option<&[Head; 2]>) -> OnHead {
        let mut held = self.along() * push;
        let mut turned = V::zeros();
        for ([shift, lean], head) in self.ways().iter().zip(heads.into_iter().flatten()) {
            held += shift * head.force;
            turned += lean * head.moment;
        }
        OnHead {
            at: self.head,
            up: held[2],
            aside: [-held[0], -held[1]],
            turns: [turned[4], -turned[3]],
        }
    }

    fn spring(&self, movement: f64) -> f64 {
        self.stiffness[usize::from(movement > 0.0)]
    }
}

/// The ground under the pad.
#[derive(Debug, Clone, PartialEq)]
pub struct Bed {
    /// The pad's outline, counter-clockwise about its middle, m.
    pub outline: Vec<[f64; 2]>,
    /// The subgrade modulus, N/m³.
    pub modulus: f64,
}

/// The pad, its piles, the ground under it (none: it carries nothing).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The piles.
    pub piles: Vec<Pile>,
    /// The ground.
    pub bed: Option<Bed>,
}

/// What acts at the middle of the pad's underside, the weights with it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Load {
    /// Horizontal, right of the line and along it, N.
    pub force: [f64; 2],
    /// The push down, N (a pull: below 0).
    pub down: f64,
    /// The moments about x, y and the upright, N·m.
    pub moment: [f64; 3],
}

/// How the load is shared.
#[derive(Debug, Clone, PartialEq)]
pub struct Shares {
    /// The push on each pile along its axis, N (a pull: below 0).
    pub piles: Vec<f64>,
    /// The push of the pad on the ground, N.
    pub pad: f64,
    /// How far off the pad's middle it acts, m.
    pub pad_off: [f64; 2],
    /// The horizontal force the piles do not take, N; it is on the base.
    pub left: [f64; 2],
    /// How far the pad's middle settles, m (a lift: below 0); only where the
    /// base holds, the piles take the whole horizontal force, or they stand
    /// upright.
    pub settles: Option<f64>,
    /// How the pad's middle moves: right, ahead, down, turned about x, y and
    /// the upright, m (against weak springs only, where nothing holds it).
    pub movement: [f64; 6],
}

impl Group {
    /// The springs beside piles and bed: weak ones that keep the arithmetic
    /// going, stiff ones where the base holds.
    fn weak(&self, base: Base) -> V {
        let mut k: f64 = self.piles.iter().map(|p| p.stiffness[1]).sum();
        let mut lever: f64 = (self.piles.iter())
            .map(|p| p.head[0].hypot(p.head[1]))
            .fold(0.1, f64::max);
        if let Some(b) = &self.bed {
            k += b.modulus * moments(&b.outline)[0][0];
            lever = (b.outline.iter())
                .map(|p| p[0].hypot(p[1]))
                .fold(lever, f64::max);
        }
        let turn = lever * lever;
        let unit = V::from([1.0, 1.0, 1.0, turn, turn, turn]);
        let mut over = V::from(WEAK);
        if base == Base::Holds {
            for i in [0, 1, 5] {
                over[i] = HOLDS;
            }
        }
        over.component_mul(&unit) * k
    }

    /// The part of the bed pressed under `q`, and its stiffness.
    fn bed_under(&self, q: &V) -> (K, Vec<[f64; 2]>) {
        let mut k = K::zeros();
        let Some(bed) = &self.bed else {
            return (k, Vec::new());
        };
        // Settlement at (x, y): w + θ_y x − θ_x y.
        let part = pressed(&bed.outline, q[2], [q[4], -q[3]]);
        let m = moments(&part);
        let to = [(2, 1.0), (4, 1.0), (3, -1.0)];
        for (a, &(i, si)) in to.iter().enumerate() {
            for (b, &(j, sj)) in to.iter().enumerate() {
                k[(i, j)] = bed.modulus * m[a][b] * si * sj;
            }
        }
        (k, part)
    }

    /// The stiffness under `q`; times `q` it is what holds there, because
    /// every spring starts at zero.
    fn stiffness(&self, q: &V, weak: &V) -> K {
        let mut k = self.bed_under(q).0;
        for p in &self.piles {
            let g = p.along();
            k += g * g.transpose() * p.spring(g.dot(q));
            if let Some(c) = &p.across {
                for [shift, lean] in p.ways() {
                    let both = shift * lean.transpose();
                    k += shift * shift.transpose() * c.force_per_shift
                        + (both + both.transpose()) * c.force_per_lean
                        + lean * lean.transpose() * c.moment_per_lean;
                }
            }
        }
        k + K::from_diagonal(weak)
    }

    /// Whether the pad stands where it has `moved`: any further move is held
    /// (piles pushed hard push their heads on, others have to hold them).
    pub fn stands(&self, moved: &[f64; 6], base: Base) -> bool {
        self.stiffness(&V::from(*moved), &self.weak(base))
            .cholesky()
            .is_some()
    }

    /// Whether the pad stands on its springs, all pushed and all of the bed
    /// pressed, under a load that leans on as the pad tips: by `leans`, N·m,
    /// per tilt.
    pub(crate) fn stands_leaning(&self, leans: f64) -> bool {
        let pressed = V::from([0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        // (Without the weak springs: they would hold a pad that nothing holds. But
        // no push turns it about the upright, which one pile does not hold.)
        let turns = self.weak(Base::Slides)[5];
        let mut k = self.stiffness(&pressed, &V::from([0.0, 0.0, 0.0, 0.0, 0.0, turns]));
        k[(3, 3)] -= leans;
        k[(4, 4)] -= leans;
        k.cholesky().is_some()
    }

    /// How `load` is shared with a pad held sideways as `base` says; the
    /// error says that it is not held.
    ///
    /// The potential of the springs is convex: from any state Newton's step
    /// goes downhill, and it is taken as far as it does.
    pub fn solve(&self, load: &Load, base: Base) -> Result<Shares, String> {
        let f = V::from([
            load.force[0],
            load.force[1],
            load.down,
            load.moment[0],
            load.moment[1],
            load.moment[2],
        ]);
        let weak = self.weak(base);
        let lever = (weak[3] / weak[2]).sqrt();
        let scale = V::from([1.0, 1.0, 1.0, 1.0 / lever, 1.0 / lever, 1.0 / lever]);
        let size = |v: &V| v.component_mul(&scale).norm();
        let whole = size(&f);
        if whole == 0.0 {
            return Ok(Shares {
                piles: vec![0.0; self.piles.len()],
                pad: 0.0,
                pad_off: [0.0; 2],
                left: [0.0; 2],
                settles: Some(0.0),
                movement: [0.0; 6],
            });
        }
        // Settled to begin with.
        let mut q = V::from([0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        let mut found = false;
        for _ in 0..ROUNDS {
            let k = self.stiffness(&q, &weak);
            let r = f - k * q;
            if size(&r) <= NEAR * whole {
                found = true;
                break;
            }
            let step = (k.lu().solve(&r))
                .filter(|s| s.iter().all(|v| v.is_finite()))
                .ok_or("no equilibrium found")?;
            // Still downhill at `t` of the step?
            let down = |t: f64| {
                let at = q + step * t;
                step.dot(&(f - self.stiffness(&at, &weak) * at)) >= 0.0
            };
            let (mut from, mut to) = (0.0, 1.0);
            if !down(1.0) {
                for _ in 0..HALVINGS {
                    let mid = 0.5 * (from + to);
                    if down(mid) { from = mid } else { to = mid }
                }
            }
            q += step * to;
        }
        if !found {
            return Err(NOT_SETTLED.into());
        }
        let on_weak = weak.component_mul(&q).component_mul(&scale);
        if (2..5).any(|i| on_weak[i].abs() > HELD * whole) {
            return Err(
                "the piles and the ground under the pad cannot hold the pull and the moment along \
                 the piles' axes"
                    .into(),
            );
        }
        let left = [0, 1].map(|i| {
            if on_weak[i].abs() > HELD * whole {
                on_weak[i]
            } else {
                0.0
            }
        });
        let (bed, _) = self.bed_under(&q);
        let on_bed = bed * q;
        let pad = on_bed[2];
        Ok(Shares {
            piles: (self.piles.iter())
                .map(|p| {
                    let d = p.along().dot(&q);
                    p.spring(d) * d
                })
                .collect(),
            pad,
            pad_off: if pad > 0.0 {
                [on_bed[4] / pad, -on_bed[3] / pad]
            } else {
                [0.0; 2]
            },
            left,
            settles: (base == Base::Holds
                || left == [0.0; 2]
                || self.piles.iter().all(|p| p.axis[2] == 1.0))
            .then_some(q[2]),
            movement: q.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: [f64; 3] = [0.0, 0.0, 1.0];

    fn pile(x: f64, y: f64, axis: [f64; 3], k: f64) -> Pile {
        Pile {
            head: [x, y],
            axis,
            stiffness: [k, k],
            across: None,
        }
    }

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} is not {b}");
    }

    fn square(half: f64) -> Vec<[f64; 2]> {
        vec![[-half, -half], [half, -half], [half, half], [-half, half]]
    }

    /// The worked abutment of FHWA NHI-05-039, page D-9, for 4.5 m of it:
    /// front piles every 1.5 m, rear ones every 2.25 m, 1.85 m behind. It
    /// takes them as upright and prints 191 and 559 kN.
    #[test]
    fn the_piles_of_the_manuals_abutment() {
        let mut piles: Vec<Pile> = [-1.5, 0.0, 1.5].map(|y| pile(0.925, y, DOWN, 1e8)).into();
        piles.extend([-1.125, 1.125].map(|y| pile(-0.925, y, DOWN, 1e8)));
        let g = Group { piles, bed: None };
        let s = g
            .solve(
                &Load {
                    force: [80.3e3 * 4.5, 0.0],
                    down: 457.4e3 * 4.5,
                    moment: [0.0, 266.0e3 * 4.5, 0.0],
                },
                Base::Slides,
            )
            .unwrap();
        for k in 0..3 {
            near(s.piles[k], 559e3, 0.5e3);
        }
        for k in 3..5 {
            near(s.piles[k], 191e3, 0.5e3);
        }
        // Upright piles take nothing of the horizontal force.
        near(s.left[0], 80.3e3 * 4.5, 1.0);
        assert_eq!(s.pad, 0.0);
    }

    /// Piles raked two ways, their axes through the middle of the pad: two
    /// bars in a frame, V / (2 cos α) ± H / (2 sin α) on each pair.
    #[test]
    fn a_raked_pair_is_a_frame_of_two_bars() {
        let (sin, cos) = 20f64.to_radians().sin_cos();
        let (a, b) = ([sin, 0.0, cos], [-sin, 0.0, cos]);
        let piles = vec![
            pile(0.0, -0.6, a, 2e8),
            pile(0.0, 0.6, a, 2e8),
            pile(0.0, -0.2, b, 2e8),
            pile(0.0, 0.2, b, 2e8),
        ];
        let g = Group { piles, bed: None };
        let s = g
            .solve(
                &Load {
                    force: [60e3, 0.0],
                    down: 200e3,
                    moment: [0.0; 3],
                },
                Base::Slides,
            )
            .unwrap();
        let (v, h) = (200e3 / (2.0 * cos), 60e3 / (2.0 * sin));
        for (k, n) in [(v + h) / 2.0, (v + h) / 2.0, (v - h) / 2.0, (v - h) / 2.0]
            .into_iter()
            .enumerate()
        {
            near(s.piles[k], n, 5.0);
        }
        assert_eq!(s.left, [0.0; 2]);
    }

    /// Pad and piles sink by the same: 400 kN on 4 piles of 50 MN/m and
    /// 4 m² on 25 MN/m³ are 400 / (200 + 100) mm.
    #[test]
    fn the_push_is_shared_by_stiffness() {
        let bed = Bed {
            outline: square(1.0),
            modulus: 25e6,
        };
        let heads = [[0.7, 0.7], [-0.7, 0.7], [-0.7, -0.7], [0.7, -0.7]];
        let g = Group {
            piles: heads.map(|[x, y]| pile(x, y, DOWN, 50e6)).into(),
            bed: Some(bed),
        };
        let push = Load {
            down: 400e3,
            ..Load::default()
        };
        let s = g.solve(&push, Base::Slides).unwrap();
        near(s.settles.unwrap(), 4.0 / 3.0 * 1e-3, 1e-9);
        near(s.pad, 400e3 / 3.0, 1.0);
        s.piles.iter().for_each(|n| near(*n, 200e3 / 3.0, 1.0));
        // Pulled, the ground holds nothing.
        let s = g
            .solve(
                &Load {
                    down: -400e3,
                    ..Load::default()
                },
                Base::Slides,
            )
            .unwrap();
        near(s.pad, 0.0, 1e-6);
        s.piles.iter().for_each(|n| near(*n, -100e3, 1.0));
        // Pushed far off the middle: part of the pad lifts, one side pulls.
        // In equilibrium: the ground's pressure added up strip by strip.
        let load = Load {
            down: 100e3,
            moment: [0.0, 300e3, 0.0],
            ..Load::default()
        };
        let s = g.solve(&load, Base::Slides).unwrap();
        assert!(s.piles[1] < 0.0 && s.piles[0] > 0.0 && s.pad > 0.0, "{s:?}");
        let turn = (s.piles[0] - s.piles[1]) / 50e6 / 1.4;
        let settles = s.settles.unwrap();
        let (n, mut down, mut moment) = (20000, 0.0, 0.0);
        for k in 0..n {
            let x = (f64::from(k) + 0.5) / f64::from(n) * 2.0 - 1.0;
            let p = 25e6 * (settles + turn * x).max(0.0) * 2.0 * 2.0 / f64::from(n);
            down += p;
            moment += p * x;
        }
        near(down, s.pad, 10.0);
        near(moment, s.pad * s.pad_off[0], 10.0);
        near(down + s.piles.iter().sum::<f64>(), 100e3, 10.0);
        let of_piles = 0.7 * (s.piles[0] + s.piles[3] - s.piles[1] - s.piles[2]);
        near(moment + of_piles, 300e3, 10.0);
    }

    #[test]
    fn what_one_pile_cannot_hold_is_said() {
        let mut g = Group {
            piles: vec![pile(0.0, 0.0, DOWN, 1e8)],
            bed: None,
        };
        let pull = |moment| Load {
            down: -100e3,
            moment: [moment, 0.0, 0.0],
            ..Load::default()
        };
        near(
            g.solve(&pull(0.0), Base::Slides).unwrap().piles[0],
            -100e3,
            1.0,
        );
        let e = g.solve(&pull(50e3), Base::Slides).unwrap_err();
        assert!(e.contains("cannot hold"), "{e}");
        // On the ground the pad's edge presses, and the pile holds more:
        // 50 kN m over the lever of the pressed strip near the edge.
        g.bed = Some(Bed {
            outline: square(1.0),
            modulus: 40e6,
        });
        let s = g.solve(&pull(50e3), Base::Slides).unwrap();
        near(s.piles[0] + s.pad, -100e3, 1.0);
        near(s.pad * s.pad_off[1], -50e3, 10.0);
        assert!(s.pad_off[1] < -0.67 && s.pad_off[1] > -1.0, "{s:?}");
    }

    /// A pile softer when pulled than when pushed.
    #[test]
    fn pulled_and_pushed_piles_have_their_own_stiffness() {
        let soft = |x: f64| Pile {
            stiffness: [30e6, 90e6],
            ..pile(x, 0.0, DOWN, 0.0)
        };
        let g = Group {
            piles: vec![soft(-1.0), soft(1.0)],
            bed: None,
        };
        // By the lever alone: ± 40 kN, whatever the stiffness.
        let s = g
            .solve(
                &Load {
                    moment: [0.0, 80e3, 0.0],
                    ..Load::default()
                },
                Base::Slides,
            )
            .unwrap();
        near(s.piles[1], 40e3, 1.0);
        near(s.piles[0], -40e3, 1.0);
        // The middle goes up: (40/90 − 40/30) / 2 mm.
        near(
            s.settles.unwrap(),
            (40.0 / 90.0 - 40.0 / 30.0) / 2.0 * 1e-3,
            1e-9,
        );
    }

    /// Two piles that lean the same way. On a base that slides they shed
    /// the push, and the ground has it all; on one that holds, pad and piles
    /// go down together, and the base holds what the piles push sideways.
    #[test]
    fn piles_that_lean_one_way_need_a_base_that_holds() {
        let (sin, cos) = 20f64.to_radians().sin_cos();
        let g = Group {
            piles: vec![
                pile(0.0, -0.7, [sin, 0.0, cos], 50e6),
                pile(0.0, 0.7, [sin, 0.0, cos], 50e6),
            ],
            bed: Some(Bed {
                outline: square(1.0),
                modulus: 25e6,
            }),
        };
        let push = Load {
            down: 400e3,
            ..Load::default()
        };
        let s = g.solve(&push, Base::Slides).unwrap();
        near(s.piles[0], 0.0, 10.0);
        near(s.pad, 400e3, 10.0);
        let s = g.solve(&push, Base::Holds).unwrap();
        let w = 400e3 / (100e6 + 2.0 * 50e6 * cos * cos);
        near(s.pad, 100e6 * w, 20.0);
        near(s.piles[0], 50e6 * w * cos, 20.0);
        near(s.left[0], -2.0 * s.piles[0] * sin, 20.0);
    }
}
