// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How much more a structure on tied footings can get than in the states
//! calculated ([`crate::giving::State`]) where settlement, tilt, shift and the
//! ground under the beams are not at the same end under a footing: every one of
//! the 2 · 2¹⁶ combinations, in many frames. Behind the words
//! [`crate::giving`] says of it, and the choice of [`Unlike`].
//!
//! In proportion, with nothing gaping, lifting or sliding: the structure on
//! four hinged legs that lean, stiff along them and `across` times less across.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use nalgebra::{Cholesky, SMatrix, SVector};

use super::*;
use crate::giving::{TOGETHER, Unlike};
use crate::movement::HalfSpace;

type F12 = SMatrix<f64, 12, 12>;
type Loads = SMatrix<f64, 12, 6>;

/// A frame, its ground and the structure on it.
#[derive(Debug, Clone, Copy)]
struct Of {
    /// Between the footings across and along, m.
    apart: [f64; 2],
    /// A pad's side, m.
    pad: f64,
    /// A beam's width and height, m.
    beam: [f64; 2],
    /// The soft ground's shear modulus, Pa, and how much stiffer the stiff is.
    soft: f64,
    times: f64,
    /// Per corner the share of both it has (a slope, another borehole).
    share: [f64; 4],
    /// The beams lie on the ground.
    lies: bool,
    /// The legs' flexibility along them, m/N, and so many times that across.
    leg: f64,
    across: f64,
    /// From the underside up to the foot, m, and what a leg leans by.
    up: f64,
    leans: f64,
}

const PLAIN: Of = Of {
    apart: [6.0, 6.0],
    pad: 2.4,
    beam: [0.5, 0.8],
    soft: 20e6,
    times: 3.0,
    share: [1.0; 4],
    lies: true,
    leg: 1e-9,
    across: 30.0,
    up: 2.8,
    leans: 0.12,
};

const LEFT: f64 = 0.4;
const E: f64 = 30e9;

/// What all combinations put on a structure beyond the states calculated, with
/// something to spare: with the stiff end of the ground up to 3 and up to 10
/// times the soft one, and with none given. Any one force on a foot, over the
/// largest force on one.
const EACH: [f64; 3] = [0.08, 0.12, 0.2];
/// As much on every foot, upright and level at once, covers all of them.
const ON_FEET: [f64; 3] = [0.12, 0.2, 0.3];
/// The beams' forces, over the largest of their kind.
const IN_BEAMS: [f64; 3] = [0.45, 0.6, 1.1];

/// The loads: weight; wind over a side, over the other, over a corner; the
/// corner with the weight; a wire broken at an arm's end.
const LOADS: [(&str, [f64; 6]); 6] = [
    ("weight", [0.0, 0.0, -1.0, 0.0, 0.0, 0.0]),
    ("side", [1.0, 0.0, 0.0, 0.0, 20.0, 0.0]),
    ("other side", [0.0, 1.0, 0.0, -20.0, 0.0, 0.0]),
    ("corner", [0.7, 0.7, 0.0, -14.0, 14.0, 0.0]),
    ("corner and weight", [0.7, 0.7, -2.0, -14.0, 14.0, 0.0]),
    ("twist", [0.0, 0.5, -1.0, -10.0, 0.0, 3.0]),
];

/// The least and the largest of every force on a foot.
#[derive(Clone, Copy)]
struct Reach([Loads; 2]);

impl Reach {
    fn none() -> Self {
        Self([
            Loads::repeat(f64::INFINITY),
            Loads::repeat(f64::NEG_INFINITY),
        ])
    }

    fn take(&mut self, r: &Loads) {
        self.0[0] = self.0[0].inf(r);
        self.0[1] = self.0[1].sup(r);
    }
}

impl Of {
    fn at(&self) -> [[f64; 2]; 4] {
        let [x, y] = self.apart.map(|a| a / 2.0);
        [[-x, -y], [x, -y], [x, y], [-x, y]]
    }

    fn ground(&self, k: usize, soft: bool) -> HalfSpace {
        let g = self.soft * self.share[k] * if soft { 1.0 } else { self.times };
        HalfSpace::new(g, 0.3)
    }

    /// Its beams' stiffness, per state of the ground under both halves.
    fn beams(&self, left: f64) -> [[(usize, usize, K12); 4]; 4] {
        let [b, h] = self.beam;
        [
            ([0, 1], false),
            ([1, 2], true),
            ([3, 2], false),
            ([0, 3], true),
        ]
        .map(|(ends, ahead)| {
            let long = self.apart[usize::from(ahead)] - self.pad;
            std::array::from_fn(|s| {
                let bed = |i: usize| Bed {
                    from: long / 2.0 * [0.0, 1.0][i],
                    to: long / 2.0 * [1.0, 2.0][i],
                    springs: if self.lies {
                        self.ground(ends[i], s >> i & 1 == 1).upright([b, long]) / long
                    } else {
                        0.0
                    },
                    // (Heavy: it presses all along.)
                    weight: 1e9,
                };
                let beam = Beam {
                    ends,
                    ahead,
                    stiff: self.pad / 2.0,
                    height: 0.4,
                    beds: vec![bed(0), bed(1)],
                    differ: true,
                    bending: [
                        E * left * b * h.powi(3) / 12.0,
                        E * left * h * b.powi(3) / 12.0,
                    ],
                    axial: E * left * b * h,
                    twist: if left < 1.0 {
                        0.0
                    } else {
                        E / 2.4 * 0.2 * h * b.powi(3)
                    },
                };
                let k = Between::new(&beam).unwrap().hold(&Row::zeros()).unwrap().1;
                (ends[0], ends[1], k)
            })
        })
    }

    /// The least and the most every force gets on feet that do not move, in
    /// the 32 states with everything under a footing at one end, in those and
    /// the ones of [`Unlike`], and in all.
    fn reaches(&self) -> (Loads, [Reach; 2], Reach) {
        let (mut ours, mut any) = ([Reach::none(); 2], Reach::none());
        let firm = self.each(&mut |cracked, beds, flags, r| {
            any.take(r);
            for ours in &mut ours[calculated(cracked, beds, flags)..] {
                ours.take(r);
            }
        });
        (firm, ours, any)
    }

    /// The legs' loads as those at the undersides of the footings.
    fn at_undersides(&self) -> SMatrix<f64, 24, 12> {
        SMatrix::<f64, 24, 12>::from_fn(|r, c| {
            if r / 6 != c / 3 {
                return 0.0;
            }
            match (c % 3, r % 6) {
                (0, 0) | (1, 1) => 1.0,
                (0, 4) => self.up,
                (1, 3) => -self.up,
                (2, 2) => -1.0,
                _ => 0.0,
            }
        })
    }

    /// What the ground under every footing resists, its settlement, tilt and
    /// shift soft where the bit of the corner is set.
    fn springs(&self, down: usize, turned: usize, aside: usize) -> [f64; 24] {
        let plan = [self.pad; 2];
        let mut out = [0.0; 24];
        for (c, out) in out.chunks_mut(6).enumerate() {
            let of = |all: usize| self.ground(c, all >> c & 1 == 1);
            let along = of(aside).along(plan);
            let turning = of(turned).turning(plan);
            out.copy_from_slice(&[
                along[0],
                along[1],
                of(down).upright(plan),
                turning[1],
                turning[0],
                along[0] * (self.pad / 3.0).powi(2),
            ]);
        }
        out
    }

    /// Every combination: beams cracked, ground under them, the footings'.
    fn each(&self, f: &mut dyn FnMut(bool, usize, usize, &Loads)) -> Loads {
        let at = self.at();
        // The feet moved with a stiff structure, and what is square to that.
        let mut rigid = SMatrix::<f64, 12, 12>::zeros();
        for (k, [x, y]) in at.iter().enumerate() {
            let r = 3 * k;
            for i in 0..3 {
                rigid[(r + i, i)] = 1.0;
            }
            (rigid[(r + 2, 3)], rigid[(r + 2, 4)]) = (*y, -x);
            (rigid[(r, 5)], rigid[(r + 1, 5)]) = (-y, *x);
        }
        let g = rigid.fixed_columns::<6>(0).into_owned();
        let (values, all) = {
            let e = (g * g.transpose()).symmetric_eigen();
            (e.eigenvalues, e.eigenvectors)
        };
        let mut order: Vec<usize> = (0..12).collect();
        order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
        let square = SMatrix::<f64, 12, 6>::from_fn(|i, j| all[(i, order[j])]);
        let loads = SMatrix::<f64, 6, 6>::from_fn(|i, j| LOADS[j].1[i]);
        let held = g * (g.transpose() * g).try_inverse().unwrap() * loads;
        // The legs.
        let mut own = F12::zeros();
        for (k, [x, y]) in at.iter().enumerate() {
            let d = SVector::<f64, 3>::new(-x.signum() * self.leans, -y.signum() * self.leans, 1.0)
                .normalize();
            let along = d * d.transpose();
            let of = (along + (SMatrix::<f64, 3, 3>::identity() - along) * self.across) * self.leg;
            own.fixed_view_mut::<3, 3>(3 * k, 3 * k).copy_from(&of);
        }
        let shares = |moves: &F12| -> Loads {
            let a = moves + own;
            let t = square.transpose() * a;
            held - square * (t * square).cholesky().unwrap().solve(&(t * held))
        };
        let firm = shares(&F12::zeros());
        let feet = self.at_undersides();
        for left in [1.0, LEFT] {
            let beams = self.beams(left);
            for beds in 0..16_usize {
                let mut tied = K::zeros();
                for of in &beams {
                    let (a, b, _) = of[0];
                    let k = &of[(beds >> a & 1) | (beds >> b & 1) << 1].2;
                    let at: [usize; 12] = std::array::from_fn(|i| 6 * [a, b][i / 6] + i % 6);
                    for i in 0..12 {
                        for j in 0..12 {
                            tied[(at[i], at[j])] += k[(i, j)];
                        }
                    }
                }
                for flags in 0..1_usize << 12 {
                    let mut k = tied;
                    let [down, turned, aside] = [0, 4, 8].map(|s| flags >> s & 15);
                    for (i, v) in self.springs(down, turned, aside).into_iter().enumerate() {
                        k[(i, i)] += v;
                    }
                    let moves = feet.transpose() * Cholesky::new(k).unwrap().solve(&feet);
                    let r = shares(&moves);
                    f(left < 1.0, beds, flags, &r);
                }
            }
        }
        firm
    }

    /// How far beyond the forces of both sets of states those in all
    /// combinations go, over the largest force on a foot in that load: any
    /// force on a foot, and the largest.
    fn beyond(&self) -> [[f64; 2]; 2] {
        let (_, ours, any) = self.reaches();
        ours.map(|ours| {
            let mut out = [0.0_f64; 2];
            for j in 0..LOADS.len() {
                let largest = |of: &Reach| {
                    (0..4)
                        .flat_map(|k| of.0.iter().map(move |r| r[(3 * k + 2, j)].abs()))
                        .fold(0.0, f64::max)
                };
                let size = largest(&ours);
                for i in 0..12 {
                    let less = ours.0[0][(i, j)] - any.0[0][(i, j)];
                    let more = any.0[1][(i, j)] - ours.0[1][(i, j)];
                    out[0] = out[0].max(less.max(more) / size);
                }
                out[1] = out[1].max(largest(&any) / size - 1.0);
            }
            out
        })
    }
}

/// The forces at both ends of the four beams under the legs' loads.
type InBeams = SMatrix<f64, 48, 12>;

/// What a loads' margin on the feet would have to cover, and what it would not.
struct Together {
    /// So much of the largest force on a foot more upright, along and in the
    /// moment at once, and in each combination every foot has no more than in
    /// one of the states calculated.
    legs: f64,
    /// More in the beams than in those states, over the largest there is of
    /// its kind in the load: axial force, upright shear, twist, upright moment;
    /// the level moment over the largest upright one.
    beams: [f64; 5],
}

impl Of {
    /// The frame as the foundation's own calculation has it, all of its ground
    /// soft or stiff, the beams cracked or not.
    fn in_beams(&self) -> [InBeams; 4] {
        std::array::from_fn(|q| {
            let (cracked, soft) = (q / 2 == 1, q % 2 == 1);
            let all = if soft { 15 } else { 0 };
            let mut k = K::zeros();
            let mut ends = SMatrix::<f64, 48, 24>::zeros();
            for (n, of) in (self.beams(if cracked { LEFT } else { 1.0 }).iter()).enumerate() {
                let (a, b, own) = &of[all & 3];
                let at: [usize; 12] = std::array::from_fn(|i| 6 * [*a, *b][i / 6] + i % 6);
                for i in 0..12 {
                    for j in 0..12 {
                        k[(at[i], at[j])] += own[(i, j)];
                        ends[(12 * n + i, at[j])] += own[(i, j)];
                    }
                }
            }
            for (i, v) in self.springs(all, all, all).into_iter().enumerate() {
                k[(i, i)] += v;
            }
            ends * Cholesky::new(k).unwrap().solve(&self.at_undersides())
        })
    }

    fn together(&self) -> Together {
        let mut ours: Vec<Loads> = Vec::new();
        self.each(&mut |cracked, beds, flags, r| {
            if calculated(cracked, beds, flags) != 2 {
                ours.push(*r);
            }
        });
        // Per load and foot of every state how much along and upright.
        let foot = |r: &Loads, j: usize, k: usize| {
            let of = |i: usize| r[(3 * k + i, j)];
            [of(0).hypot(of(1)), of(2)]
        };
        let size: [f64; 6] = std::array::from_fn(|j| {
            (ours.iter())
                .flat_map(|r| (0..4).map(move |k| foot(r, j, k)[1].abs()))
                .fold(0.0, f64::max)
        });
        // Axial, shear upright, twist, moment upright, moment level; the level
        // shear goes with that.
        let kind = |i: usize| match (i % 6, i / 12 % 2 == 1) {
            (0, false) | (1, true) => Some(0),
            (2, _) => Some(1),
            (3, false) | (4, true) => Some(2),
            (4, false) | (3, true) => Some(3),
            (5, _) => Some(4),
            _ => None,
        };
        let frames = self.in_beams();
        let mut reach = vec![[SMatrix::<f64, 48, 6>::zeros(); 2]; 4];
        for (frame, [less, more]) in frames.iter().zip(&mut reach) {
            (*less, *more) = (frame * ours[0], frame * ours[0]);
            for r in &ours {
                let f = frame * r;
                (*less, *more) = (less.inf(&f), more.sup(&f));
            }
        }
        let mut most = [[0.0_f64; 6]; 5];
        for [less, more] in &reach {
            for i in 0..48 {
                for j in 0..6 {
                    if let Some(k) = kind(i) {
                        let v = less[(i, j)].abs().max(more[(i, j)].abs());
                        most[k][j] = most[k][j].max(v);
                    }
                }
            }
        }
        most[4] = most[3];
        let (mut legs, mut beams) = (0.0_f64, [0.0_f64; 5]);
        self.each(&mut |_, _, _, r| {
            for (j, size) in size.iter().enumerate() {
                for k in 0..4 {
                    let any = foot(r, j, k);
                    for sign in [1.0, -1.0] {
                        let mut least = f64::INFINITY;
                        for s in &ours {
                            let s = foot(s, j, k);
                            least = least.min((any[0] - s[0]).max(sign * (any[1] - s[1])));
                            if least <= legs * size {
                                break;
                            }
                        }
                        legs = legs.max(least / size);
                    }
                }
            }
            for (frame, [less, more]) in frames.iter().zip(&reach) {
                let f = frame * r;
                let beyond = (less - f).sup(&(f - more));
                for i in 0..48 {
                    let Some(k) = kind(i) else { continue };
                    for j in 0..6 {
                        // (A kind a load hardly has: nothing to go by.)
                        if most[k][j] > 1e-6 * size[j] {
                            beams[k] = beams[k].max(beyond[(i, j)] / most[k][j]);
                        }
                    }
                }
            }
        });
        Together { legs, beams }
    }
}

/// 0: a combination with everything under a footing at one end; 1: one of
/// [`Unlike`]; 2: not calculated.
fn calculated(cracked: bool, beds: usize, flags: usize) -> usize {
    if flags == beds | beds << 4 | beds << 8 {
        return 0;
    }
    let unlike = Unlike::ALL.iter().any(|of| {
        let [down, turned, aside, under] = of.soft().map(|soft| {
            (soft.iter().enumerate()).fold(0, |all, (k, s)| all | usize::from(*s) << k)
        });
        (of.cracked(), under, down | turned << 4 | aside << 8) == (cracked, beds, flags)
    });
    if unlike { 1 } else { 2 }
}

/// Weak to strong ground, its stiff end twice to a thousand times the soft one
/// (that is a foot without a highest stiffness), beams short, long and
/// slender; and one frame after the other changed in one thing.
fn frames() -> Vec<(String, Of)> {
    let mut all = Vec::new();
    for (ground, soft) in [("weak", 3e6), ("middling", 20e6), ("strong", 100e6)] {
        for times in [2.0, 3.0, 10.0, 1000.0] {
            for (beams, apart, beam) in [
                ("short beams", 4.5, [0.5, 0.8]),
                ("long beams", 10.0, [0.5, 0.8]),
                ("long slender beams", 10.0, [0.35, 0.45]),
            ] {
                let of = Of {
                    soft,
                    times,
                    apart: [apart; 2],
                    beam,
                    ..PLAIN
                };
                all.push((format!("{ground} ground, {beams}"), of));
            }
        }
    }
    let changed = [
        ("plain", PLAIN),
        (
            "beams on no ground",
            Of {
                lies: false,
                ..PLAIN
            },
        ),
        (
            "slope",
            Of {
                share: [0.6, 1.0, 1.0, 0.6],
                ..PLAIN
            },
        ),
        (
            "slope over a corner",
            Of {
                share: [0.4, 0.7, 1.0, 0.7],
                ..PLAIN
            },
        ),
        (
            "oblong",
            Of {
                apart: [5.0, 9.0],
                ..PLAIN
            },
        ),
        (
            "stiff structure",
            Of {
                leg: 1e-11,
                ..PLAIN
            },
        ),
        (
            "legs as stiff across",
            Of {
                leg: 1e-10,
                across: 1.0,
                ..PLAIN
            },
        ),
        ("flexible structure", Of { leg: 1e-8, ..PLAIN }),
        (
            "legs soft across",
            Of {
                across: 300.0,
                ..PLAIN
            },
        ),
        (
            "upright legs",
            Of {
                leans: 0.0,
                ..PLAIN
            },
        ),
        (
            "legs lean more",
            Of {
                leans: 0.3,
                ..PLAIN
            },
        ),
        ("deep", Of { up: 5.0, ..PLAIN }),
        ("small pads", Of { pad: 1.5, ..PLAIN }),
        ("large pads", Of { pad: 3.5, ..PLAIN }),
    ];
    all.extend(changed.map(|(name, of)| (name.to_owned(), of)));
    all
}

/// Every frame: about half a minute in a release build.
#[test]
#[ignore = "takes minutes in a debug build"]
fn all_ends_in_many_frames() {
    let all = frames();
    let next = AtomicUsize::new(0);
    // Per ratio of both ends the most, of the 32 states and of ours.
    let most = Mutex::new([[[0.0_f64; 2]; 2]; 3]);
    // The same of the margin on the feet, and of the beams.
    let feet = Mutex::new([(0.0_f64, 0.0_f64); 3]);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                while let Some((name, of)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let by = of.beyond();
                    let Together { legs, beams } = of.together();
                    println!(
                        "=== {name}, x{}: {}; on every foot at once {:.1} %, beams {}",
                        of.times,
                        by.map(|b| b.map(|v| format!("{:.1} %", 100.0 * v)).join(", largest "))
                            .join("; with those of Unlike "),
                        100.0 * legs,
                        beams.map(|v| format!("{:.0} %", 100.0 * v)).join(" ")
                    );
                    let at = [3.0, 10.0].iter().filter(|t| of.times > **t).count();
                    let feet = &mut feet.lock().unwrap()[at];
                    feet.0 = feet.0.max(legs);
                    feet.1 = beams.iter().fold(feet.1, |a, b| a.max(*b));
                    let most = &mut most.lock().unwrap()[at];
                    for (a, b) in most.iter_mut().flatten().zip(by.iter().flatten()) {
                        *a = a.max(*b);
                    }
                }
            });
        }
    });
    let most = most.into_inner().unwrap();
    println!("=== up to x3, x10, x1000: {most:.3?}");
    for (most, said) in most.iter().zip(EACH) {
        assert!(most[1][0] <= said, "{most:?}: {said}");
    }
    let feet = feet.into_inner().unwrap();
    println!("=== on every foot, in the beams: {feet:.3?}");
    for (k, (legs, beams)) in feet.iter().enumerate() {
        assert!(
            *legs <= ON_FEET[k] && *beams <= IN_BEAMS[k],
            "{legs} {beams}"
        );
    }
}

/// The margins said are those measured, with something to spare.
#[test]
fn the_margins_are_said() {
    let of = |all: [f64; 3]| {
        let [a, b, c] = all.map(|m| (100.0 * m).round());
        format!("{a}, {b} and {c} %")
    };
    for said in [
        format!("safe with {} of that force more on every foot", of(ON_FEET)),
        format!("with {} more in the beams", of(IN_BEAMS)),
    ] {
        assert!(TOGETHER.contains(&said), "{said}");
    }
}

/// One of them, with the overturning over a corner among its loads.
#[test]
fn all_ends_in_a_frame() {
    let [before, now] = Of { soft: 3e6, ..PLAIN }.beyond();
    assert!(
        now[0] <= before[0] && now[0] <= EACH[0],
        "{before:?} {now:?}"
    );
    assert!(now[0] > 0.0);
}
