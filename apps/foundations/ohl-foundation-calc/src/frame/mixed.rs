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

/// What all combinations put on a structure beyond the states calculated, over
/// the largest force on a foot, with something to spare: with the stiff end of
/// the ground up to 3 and up to 10 times the soft one, and with none given.
const MIXED: [f64; 3] = [0.08, 0.12, 0.2];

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
        let mut unlike: Vec<(bool, usize, usize)> = Vec::new();
        for of in Unlike::ALL {
            let [down, turned, aside, beds] = of.soft().map(|soft| {
                (soft.iter().enumerate()).fold(0, |all, (k, s)| all | usize::from(*s) << k)
            });
            unlike.push((of.cracked(), beds, down | turned << 4 | aside << 8));
        }
        let (mut ours, mut any) = ([Reach::none(); 2], Reach::none());
        let firm = self.each(&mut |cracked, beds, flags, r| {
            any.take(r);
            let alike = flags == beds | beds << 4 | beds << 8;
            if alike {
                ours[0].take(r);
            }
            if alike || unlike.contains(&(cracked, beds, flags)) {
                ours[1].take(r);
            }
        });
        (firm, ours, any)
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
        let feet = SMatrix::<f64, 24, 12>::from_fn(|r, c| {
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
        });
        let plan = [self.pad; 2];
        let third = self.pad / 3.0;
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
                    for c in 0..4 {
                        let of = |all: usize| self.ground(c, all >> c & 1 == 1);
                        let along = of(aside).along(plan);
                        let turning = of(turned).turning(plan);
                        let own = [
                            along[0],
                            along[1],
                            of(down).upright(plan),
                            turning[1],
                            turning[0],
                            along[0] * third * third,
                        ];
                        for (i, v) in own.into_iter().enumerate() {
                            k[(6 * c + i, 6 * c + i)] += v;
                        }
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

/// Every frame: about 10 s in a release build.
#[test]
#[ignore = "takes minutes in a debug build"]
fn all_ends_in_many_frames() {
    let all = frames();
    let next = AtomicUsize::new(0);
    // Per ratio of both ends the most, of the 32 states and of ours.
    let most = Mutex::new([[[0.0_f64; 2]; 2]; 3]);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                while let Some((name, of)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let by = of.beyond();
                    println!(
                        "=== {name}, x{}: {}",
                        of.times,
                        by.map(|b| b.map(|v| format!("{:.1} %", 100.0 * v)).join(", largest "))
                            .join("; with those of Unlike ")
                    );
                    let at = [3.0, 10.0].iter().filter(|t| of.times > **t).count();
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
    for (most, said) in most.iter().zip(MIXED) {
        assert!(most[1][0] <= said, "{most:?}: {said}");
    }
}

/// The margins said are those measured, with something to spare.
#[test]
fn the_margins_are_said() {
    let [a, b, c] = MIXED.map(|m| (100.0 * m).round());
    let said = format!("safe with {a}, {b} and {c} % of that force");
    assert!(TOGETHER.contains(&said), "{said}");
}

/// One of them, with the overturning over a corner among its loads.
#[test]
fn all_ends_in_a_frame() {
    let [before, now] = Of { soft: 3e6, ..PLAIN }.beyond();
    assert!(
        now[0] <= before[0] && now[0] <= MIXED[0],
        "{before:?} {now:?}"
    );
    assert!(now[0] > 0.0);
}
